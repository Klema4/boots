"""Run the real pairing loop on loopback. Only the worker build and hardware are fake."""
import asyncio
import base64
import subprocess
import json
from pathlib import Path
import runpy
import shlex
import shutil
import sys

base, folder = sys.argv[1:]
assert base.startswith("http://127.0.0.1:")
root = Path(folder)
src = Path("../vm-runner/worker")
for name in ("admin.py", "Dockerfile", "guest.py", "vault.py", "bench.py", "desktop.py", "appearance.py", "boots.svg", "InstrumentSans.ttf", "OFL.txt", "vm_guest.py", "vm_init.sh", "Dockerfile.kvm"):
    shutil.copy(src/name, root/name)
# Preserve the original plan generator. Replace every branch with host effects.
program = (root/"admin.py").read_text().split("def apply(")[0]
(root/"admin.py").write_text(program + '''
if sys.argv[1] == "plan":
    print(json.dumps(plan(sys.argv[2])))
elif sys.argv[1] == "apply":
    assert sys.argv[1:] == ["apply","docker","--approve",plan("docker")["approval"]]
    assert not (BASE/"built").exists()
    (BASE/"built").touch()
    print(json.dumps(plan("docker")))
else:
    raise AssertionError()
''')
mod = runpy.run_path("../scripts/boots-setup.py")
g = mod["serve"].__globals__
g["WORKER"] = root

async def fake_probe():
    return dict(linux=True, python=True, curl=True, unprivileged=True,
                docker=True, cgroups=(root/"fixed").exists(), image=(root/"built").exists())

g["probe"] = fake_probe
# Keep the actual control loop and API client. Never touch Docker or a real guest.
from types import SimpleNamespace
computer = runpy.run_path("../scripts/boots-computer.py")
class FakePool(computer["Pool"]):
    def __init__(self):
        pass
    browser_sandbox = False
    p = dict(cpu_milli=1000, ram_mib=768, work_mib=32)
    live = {}
    async def act(self, req):
        key = req["agent"]
        if req["op"] == "stop":
            self.live.pop(key, None)
            return dict(running=False)
        if req["cmd"] != computer["COMMAND"]:
            # Do not execute a model command on the test host.
            assert key in self.live and shlex.split(req["cmd"]) == [
                "python3", "-I", "-c", computer["TERMINAL"], "python3 -V"]
            return dict(exit=0, output=json.dumps(dict(
                exit=0, output=base64.b64encode(b"fixture-interpreter").decode(), truncated=False)))
        self.live[key] = (SimpleNamespace(returncode=None), 0)
        with (root / "wakes").open("a") as f:
            print(key, file=f)
        # Execute only the fixed inventory routine in an empty test directory.
        temp = root / "sandbox"
        temp.mkdir(exist_ok=True)
        (temp/"test.txt").touch()
        (temp/"preview.png").write_bytes(base64.b64decode(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="))
        return dict(exit=0,output=subprocess.check_output(
            [sys.executable,"-I","-c",computer["INVENTORY"]],cwd=temp,text=True))

    async def stop(self, key):
        self.live.pop(key, None)

original_terminal = computer["terminal"]

async def terminal(pool, job):
    if "vault" not in job:
        return await original_terminal(pool, job)
    credential = job["vault"]
    assert credential["name"] == "DATABASE_URL"
    assert credential["value"] == "postgresql://analyst:fixture-password@db.example.org/reports"
    assert credential["value"] not in job["command"]
    assert job["command"].startswith('boots-vault "$DATABASE_URL"')
    return dict(kind="output", generation=job["generation"], job=job["job"],
                exit=0, output="fixture-password" if "reflect" in job["command"] else "fixture-rows",
                truncated=False)

computer["serve"].__globals__["terminal"] = terminal

async def open_pool(mode, origin):
    assert mode=="docker" and origin==base
    return FakePool(), "f"*64
computer["open_pool"] = open_pool
g["runpy"] = SimpleNamespace(run_path=lambda path:computer)
asyncio.run(mod["serve"](base, sys.stdin.readline().strip()))
