"""Integration tests via stdin/stdout of the shipping executable. No host paths in guest."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import os

import worker

base = json.loads(Path('policy.json').read_text())
for key, (low, high) in worker.RULES.items():
    for value in (low-1, high+1, True):
        try:
            worker.validate(base | {key:value})
        except ValueError:
            continue
        raise AssertionError((key, value))
for bad in ['http://example.com/', 'https://127.0.0.1/', 'https://example.com@127.0.0.1/',
            'https://example.com:443/', 'file:///etc/passwd','https://example.com.evil.org/']:
    try:
        worker.check_url(bad, base['allowed_hosts'])
    except ValueError:
        continue
    raise AssertionError(bad)
print('PASS policy boundaries and URL checks', flush=True)

with tempfile.TemporaryDirectory(dir='.') as tmp:
    root = Path(tmp)
    policy = root/'policy.json'
    policy.write_text(json.dumps(base | dict(idle_s=2, job_s=12, work_mib=2, max_running=1)))
    cmd = [sys.executable,'worker.py','--state',str(root),'--policy',str(policy),*sys.argv[1:]]
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                         env=dict(os.environ, BOOTS_TEST_CANARY='private'))
    def send(op, a='a', **more):
        p.stdin.write(json.dumps(dict(agent=a,op=op,**more))+'\n')
        p.stdin.flush()

    def read():
        line = p.stdout.readline()
        assert line, 'supervisor exited'
        r = json.loads(line)
        print(str(r)[:250], flush=True)
        return r

    def call(*args, **kw):
        send(*args, **kw)
        return read()['result']

    try:
        assert not call('status')['running']
        send('shell',cmd='sleep 3; echo alpha > note; touch /tmp/session; hostname')
        send('shell',cmd='true')
        send('shell','b',cmd='true')
        assert {read()['error'],read()['error']} == {'busy','capacity'}
        original = read()['result']['output'].strip()
        assert original
        out = call('shell',cmd="""test -f /tmp/session && test "$(id -u)" = 10001 &&
            test -z "$BOOTS_TEST_CANARY$http_proxy$HTTPS_PROXY" && test ! -S /var/run/docker.sock &&
            test "$(ls /sys/class/net)" = lo && ! touch /opt/x 2>/dev/null &&
            test "$(stat -f -c '%b' /work)" = 512 && cat note""")
        assert out == dict(exit=0,output='alpha\n')
        time.sleep(3)
        for _ in range(90):
            send('status')
            result = read()
            if 'result' in result and not result['result']['running']:
                break
            time.sleep(.5)
        else:
            raise AssertionError('idle shutdown')
        assert (root/'a.tar').is_file()
        assert call('shell','b',cmd='test ! -e note && echo beta > note')['exit']==0
        call('stop','b')
        restored = call('shell',cmd='test ! -f /tmp/session && cat note && hostname')['output'].splitlines()
        assert restored[0]=='alpha' and restored[1]!=original
        print('PASS lazy wake, contention, idle shutdown, workspace restore and isolation',flush=True)
        send('export',name='../note')
        assert 'error' in read()
        send('download',name='x',url='https://localhost/')
        assert 'error' in read()
        assert call('shell', cmd='python3 -I /opt/guest.py sandbox') == dict(exit=0, output='sandboxed\n')
        print('PASS Chromium namespaces and seccomp-BPF', flush=True)
        page = call('browse',url='https://example.com/',name='page.png')
        assert page['title']=='Example Domain'
        shot = call('export',name='page.png')
        assert Path(shot['path']).read_bytes().startswith(b'\x89PNG\r\n\x1a\n')
        call('download',url='https://example.com/',name='example.html')
        assert call('shell',cmd='grep -q "Example Domain" example.html && ln -s /etc/passwd unsafe')['exit']==0
        send('export',name='unsafe')
        assert 'error' in read()
        print('PASS HTTPS, CDP, PNG, download, traversal and symlink rejection',flush=True)
        send('shell',cmd='head -c 70000 /dev/zero')
        assert 'output limit' in read()['error']
        send('shell',cmd='dd if=/dev/zero of=full bs=1M count=3')
        assert 'output limit' in read()['error']
        send('shell',cmd='sleep 20')
        assert 'Timeout' in read()['error']
        assert not call('status')['running']
        assert call('shell',cmd='test ! -e full && cat note')['output']=='alpha\n'
        print('PASS output limit, disk cap, timeout and rollback',flush=True)
    finally:
        p.stdin.close()
        assert p.wait(timeout=120)==0
    policy.write_text(json.dumps(base | dict(budget_mib=384)))
    r = subprocess.run(cmd,input='{"agent":"z","op":"shell","cmd":"true"}\n',text=True,
                       capture_output=True)
    assert r.returncode==0, r.stderr
    assert json.loads(r.stdout)['error']=='capacity'
    print('PASS denied start above budget')
