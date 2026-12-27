"""Model Docker responses for strict policy wiring only. No enforcement claims."""
import asyncio
import json
from pathlib import Path
import tempfile
from unittest.mock import patch

import guest
import worker


async def test(root):
    policy = worker.validate(json.loads(Path('policy.json').read_text()))
    info = dict(SecurityOptions=['name=seccomp,profile=builtin'], CgroupVersion='2', CgroupDriver='systemd', CpuCfsQuota=True,
                MemoryLimit=True, PidsLimit=True, MemTotal=2048*worker.M)
    calls = []
    async def fake(*args, **kw):
        calls.append(args)
        return {'info':json.dumps(info).encode(), 'run':b'fakeid','image':b'sha256:'+b'9'*64+b' 10'}.get(args[0], b'')

    with patch.object(worker,'docker', fake):
        for setting in ('CpuCfsQuota','MemoryLimit','PidsLimit'):
            info[setting] = False
            try:
                await worker.Pool(policy,root,False).setup()
            except RuntimeError:
                pass
            else:
                raise AssertionError(setting)
            info[setting] = True
        for changes, expected in [({},2),({'budget_milli':999},0),({'budget_mib':767},0),
                                   ({'reserve_mib':1281},0),({'max_running':1},1)]:
            p = worker.Pool(policy|changes, root, False)
            await p.setup()
            assert p.capacity == expected
        await p.wake('test')
        flags,verify = calls[-2:]
        for k,v in [('--cpus','1.0'),('--memory','768m'),('--memory-swap','768m'),
                    ('--pids-limit','256'),('--cap-drop=ALL',None),('--network=none',None)]:
            assert k in flags and (v is None or flags[flags.index(k)+1]==v)
        assert flags[-1] == 'sha256:'+'9'*64
        assert '--security-opt=no-new-privileges' in flags
        assert '--security-opt=seccomp=' + str(Path(worker.__file__).resolve().with_name('chromium-seccomp.json')) in flags
        assert not any('unconfined' in flag or '--cap-add' in flag or '--privileged' in flag for flag in flags)
        assert verify[-3:] == ('limits','1000','768')
    with patch.object(guest,'Path', return_value=root):
        (root/'cpu.max').write_text('100000 100000')
        (root/'memory.max').write_text(str(768*worker.M))
        (root/'pids.max').write_text('128')
        guest.limits(1000,768)
        for name,value in [('cpu.max','max 100000'),('cpu.max','100001 100000'),
                           ('memory.max','max'),('pids.max','257')]:
            path = root/name
            old = path.read_text()
            path.write_text(value)
            try:
                guest.limits(1000,768)
            except ValueError:
                pass
            else:
                raise AssertionError(name)
            path.write_text(old)
    print('PASS simulated cgroup controls and admission boundaries')


with tempfile.TemporaryDirectory(dir='.') as tmp:
    asyncio.run(test(Path(tmp)))
