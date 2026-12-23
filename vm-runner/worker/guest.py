"""Operations run inside the worker. No host paths or host credentials."""
import base64
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import time

MAX = 4 * 1024**2


def limits(milli, memory):
    root = Path('/sys/fs/cgroup')
    cpu, period = (root / 'cpu.max').read_text().split()
    if not (0 < int(cpu)*1000 <= int(period)*int(milli)
            and 0 < int((root / 'memory.max').read_text()) <= int(memory) * 1024**2
            and 0 < int((root / 'pids.max').read_text()) <= 256):
        raise ValueError('missing cgroup v2 limits')


def save(name, data):
    if len(data) > MAX:
        raise ValueError('file too large')
    with open(name, 'xb') as f:
        f.write(data)
    return dict(name=name, bytes=len(data))


def export(name):
    fd = os.open(name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
    info = os.fstat(fd)
    if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_size > MAX:
        raise ValueError('only small regular files with one link')
    with os.fdopen(fd, 'rb') as f:
        data = f.read(MAX + 1)
    if len(data) > MAX:
        raise ValueError('file grew too large')
    sys.stdout.buffer.write(data)


def check_chromium():
    """Probe a fresh, offline browser before enabling the web proxy."""
    import re
    with tempfile.TemporaryDirectory() as profile:
        page = subprocess.check_output([
            '/usr/bin/chromium', '--headless', '--no-first-run', '--disable-background-networking',
            '--disable-gpu', '--disable-dev-shm-usage', '--user-data-dir=' + profile,
            '--lang=en-US', '--allow-chrome-scheme-url', '--dump-dom', 'chrome://sandbox'
        ], stderr=subprocess.DEVNULL, timeout=12, text=True)
    rows = dict(re.findall(r'<tr><td[^>]*>([^<]+)</td><td[^>]*>([^<]+)</td></tr>', page))
    if rows.get('Layer 1 Sandbox') != 'Namespace' or not all(rows.get(k) == 'Yes' for k in (
            'PID namespaces', 'Network namespaces', 'Seccomp-BPF sandbox',
            'Seccomp-BPF sandbox supports TSYNC')):
        raise RuntimeError('Chromium namespace or seccomp sandbox unavailable')
    return 'sandboxed'


def render(html, name):
    """Render a static snapshot. CDP stays inside the offline network namespace."""
    import websocket
    with tempfile.TemporaryDirectory() as profile:
        chrome = subprocess.Popen([
            '/usr/bin/chromium', '--headless',
            '--disable-background-networking', '--disable-gpu', '--disable-dev-shm-usage',
            '--no-first-run', '--disable-extensions', '--remote-debugging-port=0',
            '--user-data-dir=' + profile, 'about:blank'
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            active = Path(profile, 'DevToolsActivePort')
            for _ in range(900 if Path("/opt/vm_guest.py").exists() else 100):
                if active.exists() or chrome.poll() is not None:
                    break
                time.sleep(.05)
            port, path = active.read_text().splitlines()
            ws = websocket.create_connection('ws://127.0.0.1:' + port + path,
                                             suppress_origin=True, timeout=30 if Path("/opt/vm_guest.py").exists() else 5)
            session = None
            def call(method, **params):
                msg = dict(id=1, method=method, params=params)
                if session:
                    msg['sessionId'] = session
                ws.send(json.dumps(msg))
                while True:
                    reply = json.loads(ws.recv())
                    if reply.get('id') == 1:
                        if 'error' in reply:
                            raise ValueError(reply['error']['message'])
                        return reply['result']

            target = next(t for t in call('Target.getTargets')['targetInfos'] if t['type'] == 'page')
            session = call('Target.attachToTarget', targetId=target['targetId'], flatten=True)['sessionId']
            call('Emulation.setDeviceMetricsOverride', width=1024, height=768, deviceScaleFactor=1, mobile=False)
            frame = call('Page.getFrameTree')['frameTree']['frame']['id']
            # No external subresources, forms, inline script or frame loads.
            prefix = """<!doctype html><meta http-equiv="Content-Security-Policy"
                content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">"""
            call('Page.setDocumentContent', frameId=frame, html=prefix + html.decode('utf-8','replace'))
            value = call('Runtime.evaluate', returnByValue=True, expression="""
                ({title:document.title.slice(0,200), text:document.body.innerText.slice(0,6000),
                  links:Array.from(document.links).slice(0,20).map(a=>a.getAttribute('href').slice(0,512))})
                """)['result']['value']
            shot = base64.b64decode(call('Page.captureScreenshot', format='png')['data'])
            value['screenshot'] = save(name, shot)
            ws.close()
            return value
        finally:
            chrome.terminate()
            try:
                chrome.wait(timeout=2)
            except subprocess.TimeoutExpired:
                chrome.kill()
                chrome.wait()


if __name__ == '__main__':
    op, *args = sys.argv[1:]
    if op == 'limits':
        limits(*args)
    elif op == 'sandbox':
        print(check_chromium())
    elif op == 'export':
        export(*args)
    elif op in ('browse', 'download'):
        data = sys.stdin.buffer.read(MAX + 1)
        if len(data) > MAX:
            raise ValueError('input too large')
        print(json.dumps(render(data, *args) if op == 'browse' else save(*args, data)))
