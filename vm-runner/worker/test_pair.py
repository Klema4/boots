"""Simultaneous A/B and post-EOF recovery via the real CLI."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

with tempfile.TemporaryDirectory(dir='.') as tmp:
    cmd = [sys.executable, 'worker.py', '--state', tmp, *sys.argv[1:]]
    def pair(script):
        start = time.monotonic()
        text = ''.join(json.dumps(dict(id=a, agent=a, op='shell', cmd=script.replace('AGENT',a)))+'\n'
                       for a in ('a','b'))
        result = subprocess.run(cmd,input=text,capture_output=True,text=True,timeout=140,check=True)
        rows = [json.loads(x) for x in result.stdout.splitlines()]
        print('two requests to EOF including startup and teardown', round(time.monotonic()-start,2),rows,flush=True)
        assert len(rows)==2
        for row in rows:
            assert row['result']==dict(exit=0,output=row['id']+'\n')
    pair('echo AGENT > token && sleep 1 && cat token')
    assert all((Path(tmp)/(a+'.tar')).exists() for a in ('a','b'))
    pair('cat token')
    print('PASS simultaneous workers with distinct workspaces and supervisor restart')
