"""Pair a dedicated Linux host to Boots. No inbound ports, shell or sudo."""
import asyncio
import contextlib
import fcntl
import getpass
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import signal
import socket
import ssl
import sys
import time
from urllib.error import HTTPError, URLError

HERE = Path(__file__).resolve().parent
WORKER = HERE.parent / "vm-runner" / "worker"
Api = runpy.run_path(str(HERE / "boots-runner.py"))["Api"]
checks = runpy.run_path(str(HERE / "runner-probe.py"))


async def admin(*argv, progress=None):
    # Only internal callers construct argv. Never pass response text to a shell.
    env = {k: os.environ[k] for k in ("HOME", "LANG", "XDG_RUNTIME_DIR",
           "DBUS_SESSION_BUS_ADDRESS") if k in os.environ}
    env.update(PATH="/usr/local/bin:/usr/bin:/bin", DOCKER_BUILDKIT="1", BUILDKIT_PROGRESS="plain")
    proc = await asyncio.create_subprocess_exec(
        sys.executable, "-I", str(WORKER / "admin.py"), *argv, cwd=WORKER, env=env,
        stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE, start_new_session=True)

    tail = bytearray()

    async def drain():
        # Convert build output to a finite vocabulary. Keep URLs, paths and
        # build secrets out of Boots. Keep a small local tail for operator logs.
        while block := await proc.stderr.read(8192):
            tail.extend(block)
            if len(tail) > 1024:
                del tail[:-1024]
            if progress is not None:
                for key, value in ((b"pulling prebuilt", "building"),
                                   (b"load build", "building"), (b"RUN ", "layers"),
                                   (b"exporting", "exporting"), (b"writing image", "verifying")):
                    if key in block:
                        progress[0] = value

    async def result():
        out, _, code = await asyncio.gather(proc.stdout.read(), drain(), proc.wait())
        if code or len(out) > 32768:
            summary = tail.decode(errors="replace").strip()
            if summary:
                print("Worker error:", summary, file=sys.stderr, flush=True)
            raise ValueError("Worker operation failed")
        return json.loads(out)

    task = asyncio.create_task(result())
    try:
        async with asyncio.timeout(1800 if progress is not None else 100):
            if progress is None:
                return await task
            _, publish = progress
            while not (await asyncio.wait([task], timeout=2))[0]:
                await publish(progress[0])
            return task.result()
    finally:
        if proc.returncode is None:
            with contextlib.suppress(ProcessLookupError):
                os.killpg(proc.pid, signal.SIGKILL)
        await asyncio.gather(task, return_exceptions=True)


async def probe():
    info = await admin("probe")
    docker = await asyncio.to_thread(checks["docker_info"])
    return checks["capabilities"](info, docker)


def buildable(mode, flags):
    required = ["linux", "python", "curl", "unprivileged", "docker", "cgroups"]
    if mode == "kvm":
        required.extend(("kvm", "qemu", "systemd_user", "cgroup_v2"))
        if os.path.lexists(WORKER / "vm-assets"):
            return False
    elif flags["image"]:
        return False
    return all(flags.get(k) is True for k in required)


def verified(plan, mode):
    data = dict(plan)
    reported = data.pop("approval")
    computed = hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()
    if reported != computed or data["backend"] != mode:
        raise ValueError("Invalid local plan")
    return computed


async def serve(origin, code):
    hostname = re.sub(r"[^a-zA-Z0-9_.-]", "-", socket.gethostname())[:128] or "unknown"
    print("Host:", hostname, flush=True)
    pair = await Api(origin, code).post("installer", dict(event="pair", hostname=hostname))
    api, mode = Api(origin, pair["token"]), pair["runtime"]
    if mode not in ("docker", "kvm"):
        raise ValueError("Unsupported runtime")
    print("Paired for", mode, "· review the plan in Boots", flush=True)
    reviewed = None
    while True:
        job = await api.post("installer", dict(event="poll"))
        action, key = job["action"], job["id"]

        async def send(event, **fields):
            return await api.post("installer", dict(event=event, id=key, **fields))

        async def progress(stage):
            await send("progress", stage=stage)

        try:
            if action == "inspect":
                flags = await probe()
                plan = await admin("plan", mode)
                reviewed = (key, verified(plan, mode), time.monotonic())
                await send("plan", probe=flags, plan=plan,
                           assets_present=os.path.lexists(WORKER / "vm-assets"))
            elif action == "apply":
                old, reviewed = reviewed, None
                await progress("validating")
                flags = await probe()
                current = verified(await admin("plan", mode), mode)
                if (not old or old[:2] != (key, current) or current != job["approval"]
                        or time.monotonic() - old[2] >= 300 or not buildable(mode, flags)):
                    raise ValueError("Plan, permissions or prerequisites changed")
                await progress("building")
                ok = False
                try:
                    result = await admin("apply", mode, "--approve", current,
                                         progress=["building", progress])
                    ok = result.get("backend") == mode and result.get("approval") == current
                except (ValueError, TimeoutError, OSError):
                    pass
                await progress("rechecking")
                await send("finished", success=ok, probe=await probe())
            elif action == "connect":
                service = runpy.run_path(str(HERE / "boots-computer.py"))
                try:
                    pool, identity = await service["open_pool"](mode, origin)
                except (ValueError, OSError, RuntimeError, TimeoutError):
                    await send("failed")
                    continue
                await service["serve"](api, pool, identity)
                return
            elif action != "wait":
                raise ValueError("Unexpected instruction")
        except HTTPError:
            raise
        except (ValueError, OSError, KeyError, TimeoutError):
            print("Setup failed. Check permissions, build inputs and dependencies.", flush=True)
            await send("failed")
        await asyncio.sleep(2)


def main():
    if os.geteuid() == 0 or not sys.platform.startswith("linux") or sys.version_info < (3, 11):
        sys.exit("Use a dedicated non-root Linux account with Python 3.11+.")
    os.umask(0o077)
    if sys.argv[1:] == ["--pair-pipe"] and not sys.stdin.isatty():
        origin, code = sys.stdin.readline().strip(), sys.stdin.readline().strip()
        if not origin.startswith("https://"):
            sys.exit("Use an HTTPS origin.")
    else:
        origin = input("Boots HTTPS origin (check the server name first): ").strip()
        code = getpass.getpass("One-time Boots pairing code: ").strip()
    if not re.fullmatch("[0-9a-f]{48}", code):
        sys.exit("Invalid pairing code.")
    state = Path.home() / ".local/state/boots-computer"
    state.mkdir(mode=0o700, parents=True, exist_ok=True)
    if state.is_symlink() or state.stat().st_uid != os.getuid() or state.stat().st_mode & 0o077:
        sys.exit("Private state directory required.")
    with (state / ".lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        signal.signal(signal.SIGTERM, signal.default_int_handler)
        asyncio.run(serve(origin, code))


def describe_error(err):
    if isinstance(err, HTTPError):
        code = err.code
        if code in (401, 403):
            return (
                f"Server rejected the request (HTTP {code}). "
                "The pairing code may have expired (5 min limit) or been used, "
                "or a proxy/WAF blocked the helper."
            )
        if code == 404:
            return "Server does not support host setup (HTTP 404). Update Boots Server and retry."
        if code == 409:
            return "Setup session changed or is busy (HTTP 409). Restart pairing in Boots."
        if 300 <= code < 400:
            return f"Server redirected the request (HTTP {code}). Check your HTTPS origin."
        return f"Server returned HTTP {code}. Check the server logs and pairing status in Boots."
    if isinstance(err, ssl.SSLError):
        return "TLS verification failed. Check the server's HTTPS certificate."
    if isinstance(err, URLError):
        reason = err.reason
        if isinstance(reason, ssl.SSLError):
            return "TLS verification failed. Check the server's HTTPS certificate."
        if isinstance(reason, socket.timeout | TimeoutError):
            return "Connection to the Boots server timed out."
        return "Could not connect to the Boots server. Check the HTTPS origin and network."
    if isinstance(err, TimeoutError):
        return "Connection to the Boots server timed out."
    if isinstance(err, ValueError):
        return "Received an unexpected response from the Boots server."
    return "Setup helper stopped. Check the server and pairing status in Boots."


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass  # The user or the attached host launcher ended this session.
    except (OSError, ValueError, TimeoutError) as err:
        sys.exit(describe_error(err))
