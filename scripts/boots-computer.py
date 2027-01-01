"""Paired Computer service. Fixed inventory and an on-demand display inside each guest."""
import asyncio
import base64
from contextlib import asynccontextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import shlex
import socket
import sys
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1] / "vm-runner" / "worker"
# This script is loaded by the isolated helper, never from a guest workspace.
sys.path.insert(0, str(ROOT))
from worker import DOCKER, Pool, docker, validate
from vm_pool import KvmPool

web = runpy.run_path(str(Path(__file__).with_name("boots-web.py")))
Web, resolve_public = web["Web"], web["resolve_public"]

# Inventory always executes the same guest code.
INVENTORY = """import base64, json, os, platform, stat
from pathlib import Path
names = [ascii(name)[:80] for name in sorted(os.listdir('.'))[:20]]
text = platform.system()+' '+platform.release()+' · '+platform.machine()+'\\n/work\\n'
text += '\\n'.join(names) if names else '(empty)'
preview = None
p = Path('preview.png')
if p.exists() and stat.S_ISREG(p.lstat().st_mode) and p.stat().st_size <= 36864:
    raw=p.read_bytes()
    if raw.startswith(b'\\x89PNG\\r\\n\\x1a\\n') and raw[12:16]==b'IHDR':
        w,h=int.from_bytes(raw[16:20],'big'),int.from_bytes(raw[20:24],'big')
        if 0<w<=1024 and 0<h<=768:
            preview=base64.b64encode(raw).decode()
print(json.dumps(dict(inventory=text,preview=preview,desktop=os.path.isfile('/opt/desktop.py'))))
"""
COMMAND = "python3 -I -c " + shlex.quote(INVENTORY)


async def open_pool(mode, origin):
    if mode not in ("docker", "kvm"):
        raise ValueError("Unknown backend")
    state = Path.home() / ".local/state/boots-computer" / hashlib.sha256(origin.encode()).hexdigest() / mode
    state.mkdir(mode=0o700, parents=True, exist_ok=True)
    if state.is_symlink() or state.stat().st_uid != os.getuid() or state.stat().st_mode & 0o077:
        raise ValueError("Invalid state directory")
    marker = state / ".identity"
    if not marker.exists():
        with marker.open("x") as f:
            f.write(secrets.token_hex(32))
    config = ROOT / ("policy.kvm.json" if mode == "kvm" else "policy.json")
    policy = validate(json.loads(config.read_text()))
    pool = (KvmPool if mode == "kvm" else Pool)(policy, state, False)
    await pool.setup()
    if pool.capacity < 1:
        raise ValueError("No capacity")
    if mode == "docker":
        await pool.check_browser()
    return pool, marker.read_text()


async def handle(pool, job, proxies):
    workspace = job["workspace"]
    if not re.fullmatch("[a-f0-9]{48}", workspace):
        raise ValueError("Invalid workspace")
    if workspace in proxies:
        await proxies.pop(workspace).close()
    if job["action"] == "stop":
        result = await pool.act(dict(agent=workspace, op="stop"))
        if result["running"]:
            raise RuntimeError("Stop not confirmed")
        return dict(kind="stopped")
    if job["action"] != "wake":
        raise ValueError("Unknown operation")
    limits = job["limits"]
    try:
        if (pool.p["cpu_milli"] > limits["vcpu"] * 1000 or pool.p["ram_mib"] > limits["ram_mib"]
                or 2 * pool.p["work_mib"] > limits["disk_mib"]):
            raise ValueError("Template exceeds admission")
        result = await pool.act(dict(agent=workspace, op="shell", cmd=COMMAND))
        if result["exit"] != 0:
            raise RuntimeError("Inventory unavailable")
        view = json.loads(result["output"])
        if job.get("web") is True:
            guest = pool.live[workspace][0]
            if not isinstance(guest, str) or pool.browser_sandbox is not True:
                raise ValueError("Web requires verified Chromium isolation on Docker")
            proxies[workspace] = Web()
            await proxies[workspace].open(DOCKER, guest)
        mode = job.get("display_mode", "on_demand")
        available = view["desktop"] and mode != "headless"
        if mode == "desktop":
            if not available:
                raise RuntimeError("Rebuild the guest image to enable desktop mode")
            await pool.output(pool.live[workspace][0], "python3", "-I", "/opt/desktop.py", "capture",
                              data=b"[]", cap=46080, seconds=25)
        return dict(kind="running", inventory=view["inventory"], preview=view["preview"], desktop=available)
    except (ValueError, RuntimeError, TimeoutError, OSError, KeyError) as err:
        print("computer start failed:", type(err).__name__, str(err)[:160], flush=True)
        return dict(kind="failed")


# This wrapper runs inside the existing unprivileged guest. The host never
# runs the supplied text or passes it to a host shell. Capture at most 8 KiB
# and drain additional output so a verbose command does not kill the guest.
TERMINAL = """import base64, json, os, subprocess, sys
if len(sys.argv) == 4:
    os.environ[sys.argv[2]] = sys.argv[3]
if os.path.isfile('/tmp/.boots-web'):
    os.environ.update(HTTPS_PROXY='http://127.0.0.1:18080', https_proxy='http://127.0.0.1:18080')
if os.path.exists('/tmp/.X11-unix/X21'):
    os.environ.update(DISPLAY=':21', XDG_RUNTIME_DIR='/tmp/boots-runtime')
with subprocess.Popen(['timeout','-k','1','12','/bin/sh','-c',sys.argv[1]], cwd='/work',
                      stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as proc:
    raw = proc.stdout.read(8193)
    while proc.stdout.read(65536):
        pass
    print(json.dumps(dict(exit=proc.wait(), output=base64.b64encode(raw[:8192]).decode(),
                          truncated=len(raw)>8192)))
"""


def vault_target(item):
    if not re.fullmatch(r"[A-Z_][A-Z_0-9]{0,63}", item["name"]):
        raise ValueError("Invalid variable")
    if item["endpoint"]:
        url = urlsplit(item["endpoint"])
        if (url.scheme != "https" or url.port not in (None, 443) or url.username is not None
                or url.fragment):
            raise ValueError("Invalid HTTPS target")
        return url.hostname, 443
    url = urlsplit(item["value"])
    if (url.scheme not in ("postgres", "postgresql") or not url.username or not url.password
            or url.port not in (None, 5432, 6543) or url.fragment
            or url.query not in ("", "sslmode=require", "sslmode=verify-full")):
        raise ValueError("Invalid PostgreSQL target")
    return url.hostname, url.port or 5432


async def vault_tunnel(proc, address, port):
    # No guest-supplied host, DNS, HTTP redirects or general network interface.
    async def pump(reader, writer):
        remaining = 8 * 1024 * 1024
        while data := await reader.read(16384):
            remaining -= len(data)
            if remaining < 0:
                break
            writer.write(data)
            await writer.drain()

    writer = None
    tasks = []
    try:
        async with asyncio.timeout(15):
            start = await proc.stdout.readexactly(8)
            if port == 443:
                if start[:3] not in (b"\x16\x03\x01", b"\x16\x03\x03"):
                    return
            elif start != b"\x00\x00\x00\x08\x04\xd2\x16\x2f":  # PostgreSQL SSLRequest
                return
            reader, writer = await asyncio.open_connection(address, port, family=socket.AF_INET)
            writer.write(start)
            tasks = [asyncio.create_task(pump(proc.stdout, writer)),
                     asyncio.create_task(pump(reader, proc.stdin))]
            await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
    finally:
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)
        if writer:
            writer.close()
        proc.stdin.close()


@asynccontextmanager
async def protected_env(pool, job):
    if "vault" not in job:
        yield []
        return
    cid = pool.live[job["workspace"]][0]
    if not isinstance(cid, str):
        raise ValueError("Vault requires Docker")
    item = job.pop("vault")
    host, port = vault_target(item)
    address = await asyncio.wait_for(resolve_public(host, port), 5)
    proc = await asyncio.create_subprocess_exec(
        *DOCKER, "exec", "-i", "-u", "10002:10002", "-w", "/", "-e", "HOME=/nonexistent",
        cid, "/usr/local/bin/boots-vault", "--serve",
        stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.DEVNULL)
    tunnel = None
    try:
        # Never put credentials in the docker command line, container configuration,
        # terminal environment, snapshot or files. The shell gets one local handle.
        name = item["name"]
        proc.stdin.write(json.dumps(item, ensure_ascii=False).encode() + b"\n")
        del item
        await proc.stdin.drain()
        handle = (await asyncio.wait_for(proc.stdout.readline(), 4)).decode().strip()
        if not re.fullmatch(r"boots:[0-9a-f]{32}:[0-9a-f]{32}", handle):
            raise ValueError("Missing Vault handle")
        tunnel = asyncio.create_task(vault_tunnel(proc, address, port))
        yield [name, handle]
    finally:
        if tunnel:
            tunnel.cancel()
            await asyncio.gather(tunnel, return_exceptions=True)
        proc.stdin.close()
        try:
            await asyncio.wait_for(proc.wait(), 2)
        except TimeoutError:
            proc.kill()
            await proc.communicate()


async def terminal(pool, job):
    reply = dict(kind="output", generation=job["generation"], job=job["job"],
                 exit=None, output="Guest command failed. No confirmed result.", truncated=False)
    command = job["command"]
    if not isinstance(command, str) or not 1 <= len(command.encode()) <= 4000 or "\x00" in command:
        return reply
    try:
        # Pool.act supplies the worker's existing timeout, capacity checks and /work snapshot.
        async with protected_env(pool, job) as env:
            cmd = shlex.join(["python3", "-I", "-c", TERMINAL, command, *env])
            result = await pool.act(dict(agent=job["workspace"], op="shell", cmd=cmd))
        if result["exit"] == 0:
            data = json.loads(result["output"])
            raw = base64.b64decode(data["output"], validate=True)
            if (len(raw) <= 8192 and type(data["exit"]) is int and -255 <= data["exit"] <= 255
                    and type(data["truncated"]) is bool):
                text = raw.decode(errors="replace").encode()
                reply.update(exit=data["exit"], output=text[:8192].decode(errors="ignore"),
                             truncated=data["truncated"] or len(text)>8192)
    except (OSError, EOFError, ValueError, RuntimeError, TimeoutError, TypeError, KeyError):
        pass
    return reply


class Display:
    """Keep docker exec open only while watched. KVM uses its existing virtio RPC."""
    def __init__(self):
        self.process = self.last = None
        self.used = 0

    async def close(self):
        if self.process is not None:
            self.process.stdin.close()
            try:
                await asyncio.wait_for(self.process.wait(), 1)
            except TimeoutError:
                self.process.kill()
                await self.process.communicate()
            self.process = None

    async def capture(self, pool, job):
        self.used = asyncio.get_running_loop().time()
        guest = pool.live[job["workspace"]][0]
        events = json.dumps(job["events"]).encode()
        args = ["python3", "-I", "/opt/desktop.py"]
        if isinstance(guest, str):
            cold = self.process is None
            if cold:
                self.process = await asyncio.create_subprocess_exec(
                    *DOCKER, "exec", "-i", guest, *args, "stream",
                    stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
                    stderr=asyncio.subprocess.DEVNULL, limit=46080)
            proc = self.process
            async with asyncio.timeout(25 if cold else 8):
                proc.stdin.write(events + b"\n")
                await proc.stdin.drain()
                size = int.from_bytes(await proc.stdout.readexactly(4), "big")
                if not 0 < size <= 46080:
                    raise ValueError("Invalid frame")
                frame = await proc.stdout.readexactly(size)
        else:
            frame = await pool.output(guest, *args, "capture", data=events, cap=46080, seconds=25)
        if job["cached"] and frame == self.last:
            return None
        self.last = frame
        return base64.b64encode(frame).decode()


async def serve(api, pool, identity):
    async def send(**data):
        return await api.post("installer", dict(event="computer", update=data))

    # One serialized control channel. Guest work and idle time are separate.
    live, displays, commands, proxies = {}, {}, {}, {}
    check_at = 0
    try:
        await send(kind="connected", identity=identity, terminal=True, interactive=True,
                   vault_env=isinstance(pool, Pool) and not isinstance(pool, KvmPool),
                   browser_sandbox=pool.browser_sandbox)
        print("Computer service connected. Keep this terminal open.", flush=True)
        while True:
            for workspace, task in list(commands.items()):
                if task.done():
                    del commands[workspace]
                    await send(**task.result())
                    if workspace not in pool.live:
                        await send(kind="failed", generation=live.pop(workspace))
            for workspace in list(proxies):
                if workspace not in live:
                    await proxies.pop(workspace).close()
            now = asyncio.get_running_loop().time()
            for generation, display in list(displays.items()):
                if now - display.used > 3 or generation not in live.values():
                    await displays.pop(generation).close()
            check = now >= check_at
            if check:
                check_at = now + 2
            for workspace, generation in list(live.items()) if check else ():
                if workspace in commands:
                    continue
                guest = pool.live[workspace][0]
                if isinstance(guest, str):
                    running = await docker("inspect", "--format", "{{.State.Running}}", guest, check=False, seconds=5)
                    healthy = running.strip() == b"true"
                else:
                    healthy = guest.returncode is None
                if not healthy or (workspace in proxies and proxies[workspace].task.done()):
                    await send(kind="failed", generation=generation)
                    del live[workspace]
            job = await send(kind="next")
            if not job:
                await asyncio.sleep(.1 if commands else .4 if live else 2)
                continue
            workspace = job["workspace"]
            if job["action"] == "shell":
                if (live.get(workspace) != job["generation"] or workspace not in pool.live
                        or workspace in commands):
                    await send(kind="output", generation=job["generation"], job=job["job"],
                               exit=None, output="Computer changed or busy.", truncated=False)
                elif isinstance(pool.live[workspace][0], str):
                    # Docker supports independent display and shell exec sessions.
                    commands[workspace] = asyncio.create_task(terminal(pool, job))
                else:
                    # KVM has one serialized virtio RPC stream.
                    await send(**await terminal(pool, job))
                    if workspace not in pool.live:
                        await send(kind="failed", generation=live.pop(workspace))
                continue
            if job["action"] == "desktop":
                generation = job["generation"]
                context = dict(kind="frame", generation=generation)
                if "job" in job:
                    context["job"] = job["job"]
                if live.get(workspace) != generation or workspace not in pool.live:
                    await send(**context, jpeg=None)
                    continue
                display = displays.setdefault(generation, Display())
                try:
                    jpeg = await display.capture(pool, job)
                    if "job" in job and job["events"]:
                        # Wait for the UI to repaint. Never replay input.
                        await asyncio.sleep(.55)
                        jpeg = await display.capture(pool, dict(job, events=[]))
                except (OSError, EOFError, ValueError, RuntimeError, TimeoutError) as err:
                    print("desktop stream failed:", type(err).__name__, str(err)[:160], flush=True)
                    await displays.pop(generation).close()
                    await send(**context, jpeg=None)
                    continue
                if jpeg is not None:
                    await send(**context, jpeg=jpeg)
                await asyncio.sleep(.04 if jpeg is not None else .08)
                continue
            if workspace in commands:
                task = commands.pop(workspace)
                task.cancel()
                await asyncio.gather(task, return_exceptions=True)
            if job["generation"] in displays:
                await displays.pop(job["generation"]).close()
            task = asyncio.create_task(handle(pool, job, proxies))
            try:
                while not (await asyncio.wait([task], timeout=5))[0]:
                    beat = await send(kind="heartbeat", generation=job["generation"])
                    if beat["stopping"] and job["action"] == "wake":
                        task.cancel()
                        await asyncio.gather(task, return_exceptions=True)
                        live.pop(job["workspace"], None)
                        break
                else:
                    reply = task.result()
                if task.cancelled():
                    continue
            finally:
                if not task.done():
                    task.cancel()
                    await asyncio.gather(task, return_exceptions=True)
            if reply["kind"] == "running":
                live[job["workspace"]] = job["generation"]
            else:
                live.pop(job["workspace"], None)
            await send(generation=job["generation"], **reply)
    finally:
        for task in commands.values():
            task.cancel()
        await asyncio.gather(*commands.values(), return_exceptions=True)
        await asyncio.gather(*(d.close() for d in displays.values()), return_exceptions=True)
        await asyncio.gather(*(p.close() for p in proxies.values()), return_exceptions=True)
        await asyncio.gather(*(pool.stop(w) for w in list(pool.live)), return_exceptions=True)
