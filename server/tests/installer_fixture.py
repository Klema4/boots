"""Run the real pairing loop on loopback. Only the worker build and hardware are fake."""
import asyncio
import json
from pathlib import Path
import runpy
import shutil
import sys

base, folder = sys.argv[1:]
assert base.startswith("http://127.0.0.1:")
root = Path(folder)
src = Path("../vm-runner/worker")
for name in ("admin.py", "Dockerfile", "guest.py", "bench.py", "vm_guest.py", "vm_init.sh", "Dockerfile.kvm"):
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
asyncio.run(mod["serve"](base, sys.stdin.readline().strip()))
