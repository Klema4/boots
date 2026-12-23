"""Offline checks for the Worker v2 probe and the JSONL bridge binary."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import uuid

repo = Path(__file__).resolve().parents[2]
capabilities = runpy.run_path(repo / 'scripts/runner-probe.py')['capabilities']
probe = dict(arch='x86_64', linux=True, unprivileged=True, kvm_api=12, qemu_supported=True,
             systemd_user=True, systemd_run=True, cgroup_v2=True, assets_verified=True,
             docker='24.0', docker_image='sha256:fake', curl='curl')
info = dict(CgroupVersion='2', CgroupDriver='systemd', MemoryLimit=True, CpuCfsQuota=True,
            PidsLimit=True)
assert all(capabilities(probe, info).values())
assert not capabilities({**probe, 'kvm_api': 11}, info)['kvm']
assert not capabilities({**probe, 'arch': 'arm64'}, info)['kvm']
assert not capabilities(probe, {})['docker']
assert not capabilities(probe, {**info, 'MemoryLimit': False})['cgroups']
assert not capabilities({**probe, 'systemd_run': False}, {})['systemd_user']

binary = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as folder:
    worker = Path(folder) / 'worker.py'
    worker.write_text("""
import os, sys, json
mode = sys.argv[2]
assert sys.argv[1:] == ['--backend', mode, '--policy', mode+'.json', '--state', 'state/'+mode]
assert not any(k.startswith('BOOTS_') for k in os.environ)
pending=[]
for line in sys.stdin:
    item=json.loads(line)
    assert item['op']=='status' and len(item['agent'])==48
    pending.append(item['id'])
    if len(pending)==2:
        for i in reversed(pending):
            print(json.dumps(dict(id=i,result=dict(running=False))),flush=True)
""")
    for mode in ('docker', 'kvm', 'unknown'):
        requests = [dict(id=str(uuid.uuid4()), workspace=c*48, operation={'op':'status'}) for c in 'ab']
        result = subprocess.run([binary, worker, mode+'.json', 'state', mode], cwd=folder,
                                input=''.join(json.dumps(x)+'\n' for x in requests),
                                text=True, capture_output=True, timeout=5,
                                env={'PATH':os.defpath, 'BOOTS_RUNNER_TOKEN':'dummy'})
        if mode == 'unknown':
            assert result.returncode != 0 and not result.stdout
        else:
            assert result.returncode == 0, result.stderr
            assert [json.loads(x)['id'] for x in result.stdout.splitlines()] == [
                x['id'] for x in reversed(requests)]
print('Worker v2 probe and JSONL contract OK')
