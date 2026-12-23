"""Paired Computer service. Only a fixed, read-only inventory runs inside each guest."""
import asyncio
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import sys

ROOT = Path(__file__).resolve().parents[1] / "vm-runner" / "worker"
# This script is loaded by the isolated helper, never from a guest workspace.
sys.path.insert(0, str(ROOT))
from worker import Pool, docker, validate
from vm_pool import KvmPool

# No command, path, URL or interpreter argument comes from the API.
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
print(json.dumps(dict(inventory=text,preview=preview)))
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
    return pool, marker.read_text()


async def handle(pool, job):
    workspace = job["workspace"]
    if not re.fullmatch("[a-f0-9]{48}", workspace):
        raise ValueError("Invalid workspace")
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
        return dict(kind="running", inventory=view["inventory"], preview=view["preview"])
    except (ValueError, RuntimeError, TimeoutError, OSError, KeyError):
        return dict(kind="failed")


async def serve(api, pool, identity):
    async def send(**data):
        return await api.post("installer", dict(event="computer", update=data))

    # One serialized control channel. Guest work and idle time are separate.
    live = {}
    try:
        await send(kind="connected", identity=identity)
        print("Computer service connected. Keep this terminal open.", flush=True)
        while True:
            for workspace, generation in list(live.items()):
                guest = pool.live[workspace][0]
                if isinstance(guest, str):
                    running = await docker("inspect", "--format", "{{.State.Running}}", guest, check=False, seconds=5)
                    healthy = running.strip() == b"true"
                else:
                    healthy = guest.returncode is None
                if not healthy:
                    await send(kind="failed", generation=generation)
                    del live[workspace]
            job = await send(kind="next")
            if not job:
                await asyncio.sleep(2)
                continue
            task = asyncio.create_task(handle(pool, job))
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
        await asyncio.gather(*(pool.stop(w) for w in list(pool.live)), return_exceptions=True)
