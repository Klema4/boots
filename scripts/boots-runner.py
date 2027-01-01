"""Boots outbound supervisor. Python 3.11+, Linux/macOS, standard library only."""
import argparse
import asyncio
import contextlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import sys
import time
from urllib.parse import urlsplit
import urllib.request
import uuid


class Refused(Exception):
    """A safe diagnostic that can go back to the requesting chat."""


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_):
        return None


class Api:
    def __init__(self, base, token):
        u = urlsplit(base)
        if (not u.hostname or u.username is not None or u.query or u.fragment or
                u.path not in ("", "/") or not (u.scheme == "https" or
                u.scheme == "http" and u.hostname in ("127.0.0.1", "::1"))):
            raise ValueError("Use a fixed HTTPS origin or loopback HTTP for tests")
        if len(token) < 32:
            raise ValueError("Set BOOTS_RUNNER_TOKEN")
        self.base = base.rstrip("/") + "/v1/runner/"
        self.token = token

    def _post(self, path, body):
        data = json.dumps(body, ensure_ascii=False).encode()
        req = urllib.request.Request(self.base + path, data=data, headers={
            "Authorization": "Bearer " + self.token,
            "Content-Type": "application/json",
            "User-Agent": "boots-runner/1",
        })
        with urllib.request.build_opener(NoRedirect).open(req, timeout=5) as res:
            raw = res.read(65537)
            if len(raw) > 65536:
                raise ValueError("response too long")
            return json.loads(raw) if raw else None

    async def post(self, path, body=None):
        return await asyncio.wait_for(asyncio.to_thread(self._post, path, body), 8)


def invocation(agent, task):
    if agent == "codex":
        return ["codex", "exec", "--ephemeral", "--skip-git-repo-check", "--sandbox",
                "workspace-write", "--json", "-"], task.encode()
    if agent == "claude":
        return ["claude", "--print", "--output-format", "stream-json", "--verbose",
                "--permission-mode", "dontAsk", "--disable-slash-commands",
                "--no-session-persistence"], task.encode()
    if agent == "antigravity":
        return ["agy", "--input-format", "stream-json", "--output-format", "stream-json",
                "--no-server", "--disable-slash-commands", "--sandbox"], (
                    json.dumps({"event": "user", "message": {"content": task}}) + "\n").encode()
    raise Refused("Unsupported agent")


def answer(agent, data):
    text, done = None, False
    for line in data.splitlines():
        try:
            e = json.loads(line)
        except (ValueError, UnicodeError):
            continue
        if not isinstance(e, dict):
            continue
        if agent == "codex":
            if e.get("type") == "turn.failed":
                raise Refused("CLI reported failure")
            if e.get("type") == "item.completed" and e["item"]["type"] == "agent_message":
                text = e["item"].get("text")
            if e.get("type") == "turn.completed":
                done = True
        elif agent == "claude" and e.get("type") == "result":
            text, done = e.get("result"), e.get("subtype") == "success" and e.get("is_error") is False
        elif agent == "antigravity" and e.get("event") == "result":
            text, done = e["result"].get("response"), e["result"].get("status") == "SUCCESS"
    if not (done and isinstance(text, str) and text.strip()):
        raise Refused("No completed CLI answer")
    return text[:9998] + " …" if len(text) > 10000 else text


async def child(argv, data, cwd=None):
    # Credentials for the agent stay in its own account. Do not forward API keys
    # or the supervisor bearer. Resolve binaries before entering a writable workspace.
    env = {k: os.environ[k] for k in ("PATH", "HOME", "LANG", "USER") if k in os.environ}
    if cwd is None:
        for key in ("DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"):
            if key in os.environ:
                env[key] = os.environ[key]
    proc = await asyncio.create_subprocess_exec(
        *argv, cwd=cwd, env=env, start_new_session=True,
        stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE)

    async def write():
        with contextlib.suppress(BrokenPipeError, ConnectionResetError):
            proc.stdin.write(data)
            await proc.stdin.drain()
            proc.stdin.close()

    async def read(stream, limit):
        buf = bytearray()
        while block := await stream.read(65536):
            if len(buf) + len(block) > limit:
                raise Refused("CLI output limit exceeded")
            buf.extend(block)
        return bytes(buf)

    streams = [asyncio.create_task(op) for op in
               (write(), read(proc.stdout, 8 << 20), read(proc.stderr, 1 << 20), proc.wait())]
    try:
        _, out, err, code = await asyncio.gather(*streams)
        if code:
            # Never forward raw stderr, which may include credentials and local paths.
            raise Refused(f"Process exited {code} ({len(err)} stderr bytes)")
        return out
    finally:
        # The group can outlive the leader, including on cancellation or pipe errors.
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(proc.pid, sig)
            except ProcessLookupError:
                break
            if sig == signal.SIGTERM:
                await asyncio.sleep(.3)
        # A full pipe can otherwise keep wait() blocked after the child exits.
        for task in streams:
            task.cancel()
        await asyncio.gather(*streams, return_exceptions=True)
        proc.stdin.close()
        await asyncio.gather(proc.stdout.read(), proc.stderr.read(), proc.wait())


async def approve(job):
    if not sys.stdin.isatty():
        raise Refused("Local run requires an interactive terminal")
    print("Allow local", job["agent"], "in", job["workspace"], "for", ascii(job["task"]),
          "? Type yes to approve:", file=sys.stderr, flush=True)
    loop = asyncio.get_running_loop()
    ready = loop.create_future()
    loop.add_reader(sys.stdin, lambda: None if ready.done() else ready.set_result(None))
    try:
        await ready
        if sys.stdin.readline().strip() != "yes":
            raise Refused("Local run declined")
    finally:
        loop.remove_reader(sys.stdin)


async def backend(args, action, job):
    if args.target != "remote" or not args.backend:
        raise Refused("No remote backend")
    # Operator-owned adapter. Never execute a remote CLI on the supervisor host.
    raw = await child([args.backend, action], json.dumps(job).encode())
    result = json.loads(raw)
    if not isinstance(result, dict):
        raise Refused("Invalid backend response")
    return result


async def stage(api, job, state, operation):
    """Keep a lease even while waiting for local approval or guest startup."""
    task = asyncio.create_task(operation)
    try:
        while True:
            if (await asyncio.wait([task], timeout=2))[0]:
                return task.result()
            status = (await api.post(job["id"], {"status": state}))["status"]
            if status == "cancelling":
                return None
            if status != state:
                raise Refused("Lease lost")
    finally:
        if not task.done():
            task.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await task


async def prepare(args, job):
    if job["target"] != args.target or not re.fullmatch("[a-f0-9]{48}", job["workspace"]):
        raise Refused("Invalid runner scope")
    if job["agent"] not in ("codex", "claude", "antigravity"):
        raise Refused("Unsupported agent")
    if args.target == "remote":
        if job.get("runtime") not in ("docker", "kvm"):
            raise Refused("Unsupported runtime")
        if (await backend(args, "prepare", job)).get("ready") is not True:
            raise Refused("Guest not ready")
        return True
    await approve(job)
    return True


async def execute(args, job):
    if args.target == "remote":
        result = (await backend(args, "run", job)).get("result")
        if not isinstance(result, str) or not result.strip() or len(result) > 10000:
            raise Refused("Invalid guest result")
        return result
    argv, data = invocation(job["agent"], job["task"])
    binary = shutil.which(argv[0])
    if not binary or not Path(binary).is_absolute():
        raise Refused("CLI not installed on local PATH")
    argv[0] = binary
    cwd = args.root / job["workspace"]
    cwd.mkdir(mode=0o700, parents=True, exist_ok=True)
    if cwd.is_symlink() or cwd.stat().st_uid != os.getuid() or cwd.stat().st_mode & 0o077:
        raise Refused("Expected a private local workspace")
    return answer(job["agent"], await child(argv, data, cwd))


async def stop(args, job):
    fields = {k: job[k] for k in ("generation", "runtime", "workspace", "bot_id")}
    if (await asyncio.wait_for(backend(args, "stop", fields), 20)).get("stopped") is not True:
        raise Refused("Stop not confirmed")


async def handle(api, args, job):
    if job["action"] == "stop":
        await stop(args, job)
        await api.post(str(uuid.UUID(job["generation"])), {"status": "stopped"})
        return
    if job["action"] != "run":
        raise Refused("Unknown operation")
    job["id"] = str(uuid.UUID(job["id"]))
    result = None
    try:
        async with asyncio.timeout(min(900, job["deadline"] - time.time())):
            for state, operation in (("starting", prepare), ("running", execute)):
                reply = await api.post(job["id"], {"status": state})
                if reply["status"] == "cancelling":
                    result = None
                    break
                if reply["status"] != state:
                    raise Refused("Lease lost")
                result = await stage(api, job, state, operation(args, job))
                if result is None:
                    break
    except (Exception, asyncio.CancelledError) as exc:
        if args.target == "remote":
            await stop(args, job)
        if isinstance(exc, asyncio.CancelledError):
            raise
        safe = str(exc) if isinstance(exc, Refused) else "Runner interrupted"
        await api.post(job["id"], {"status": "failed", "result": safe})
        return
    if result is None:
        if args.target == "remote":
            await stop(args, job)
        await api.post(job["id"], {"status": "cancelled"})
    else:
        await api.post(job["id"], {"status": "done", "result": result})


async def serve(args):
    api = Api(args.server, os.environ.pop("BOOTS_RUNNER_TOKEN", ""))
    active = set()
    probe_at = 0
    loop = asyncio.get_running_loop()
    main = asyncio.current_task()
    loop.add_signal_handler(signal.SIGTERM, main.cancel)
    try:
        while True:
            for task in list(active):
                if task.done():
                    active.remove(task)
                    if not task.cancelled() and task.exception():
                        print("Job interrupted. Check runner status.", file=sys.stderr)
            try:
                if args.target == "remote" and loop.time() >= probe_at:
                    try:
                        report = await asyncio.wait_for(backend(args, "probe", {}), 15)
                    except Exception:
                        report = {}
                    report["hostname"] = re.sub(r"[^a-zA-Z0-9_.-]", "-", socket.gethostname())[:128] or "unknown"
                    await api.post("capabilities", report)
                    probe_at = loop.time() + 30
                # Reserve one extra control slot for retiring unrelated idle guests.
                full = len(active) >= args.slots
                if not full or (args.target == "remote" and len(active) == args.slots):
                    job = await api.post("claim?stop_only=true" if full else "claim")
                    if full and job and job["action"] != "stop":
                        raise Refused("Expected a stop command")
                    if args.once:
                        if job:
                            await handle(api, args, job)
                        return
                    if job:
                        active.add(asyncio.create_task(handle(api, args, job)))
                        continue
                await asyncio.sleep(1)
            except Exception:
                if args.once:
                    raise
                print("Runner unavailable. Retrying in 5 seconds.", file=sys.stderr)
                await asyncio.sleep(5)
    finally:
        for task in active:
            task.cancel()
        await asyncio.gather(*active, return_exceptions=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True)
    parser.add_argument("--target", required=True, choices=["local", "remote"])
    parser.add_argument("--root", type=Path, default=Path.home() / ".boots-work")
    parser.add_argument("--backend", type=Path)
    parser.add_argument("--slots", type=int, default=1)
    parser.add_argument("--once", action="store_true")
    args = parser.parse_args()
    if args.target == "remote" and not (args.backend and args.backend.is_absolute()):
        parser.error("remote requires an absolute --backend path")
    if args.target == "local" and (args.backend or args.slots != 1):
        parser.error("local requires a single interactive slot without a backend")
    if not 1 <= args.slots <= 1024:
        parser.error("invalid slot count")
    os.umask(0o077)
    try:
        asyncio.run(serve(args))
    except (KeyboardInterrupt, asyncio.CancelledError):
        pass
