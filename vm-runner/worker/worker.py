"""One local JSON-lines supervisor per trusted Boots installation."""
import argparse
import asyncio
import fcntl
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import signal
import socket
import sys
import time
from urllib.parse import urlsplit, urljoin
import uuid

M = 1024**2
DOCKER = ['docker', '--host=unix:///var/run/docker.sock']
IMAGE = 'boots-worker:local'
GUEST = ['python3', '-I', '/opt/guest.py']
RULES = dict(cpu_milli=(100, 16000), ram_mib=(384, 65536), work_mib=(1, 128),
             job_s=(1, 120), idle_s=(1, 86400), max_running=(1, 16),
             budget_milli=(100, 128000), budget_mib=(384, 1048576), reserve_mib=(128, 1048576))


def validate(p):
    for k, (low, high) in RULES.items():
        if type(p.get(k)) != int or not low <= p[k] <= high:
            raise ValueError(f'{k} outside {low}..{high}')
    if set(p) != RULES.keys() | {'allowed_hosts'} or type(p['allowed_hosts']) != list:
        raise ValueError('invalid policy')
    for host in p['allowed_hosts']:
        if not re.fullmatch(r'[a-z0-9][a-z0-9.-]*\.[a-z]{2,63}', host):
            raise ValueError('expected lowercase DNS name')
    return p


def check_url(url, allowed):
    u = urlsplit(url)
    if (u.scheme != 'https' or u.netloc != u.hostname or u.hostname not in allowed
            or len(url) > 2048 or re.search(r'[\x00-\x20\x7f-\xff\\]', url) or not url.isascii()):
        raise ValueError('HTTPS host not allowed')
    return u.hostname


async def run(*cmd, data=b'', cap=65536, seconds=30, merge=False, check=True):
    proc = await asyncio.create_subprocess_exec(*cmd, stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT if merge else asyncio.subprocess.DEVNULL)
    try:
        async with asyncio.timeout(seconds):
            proc.stdin.write(data)
            proc.stdin.close()
            buf = bytearray()
            while chunk := await proc.stdout.read(65536):
                buf.extend(chunk)
                if len(buf) > cap:
                    raise ValueError('output limit exceeded')
            rc = await proc.wait()
            if check and rc:
                raise RuntimeError(f'{cmd[0]} failed ({rc})')
            return bytes(buf), rc
    finally:
        if proc.returncode is None:
            try:
                proc.kill()
            except ProcessLookupError:
                pass
            await proc.communicate()


async def docker(*cmd, **kw):
    return (await run(*DOCKER, *cmd, **kw))[0]


async def fetch(url, allowed):
    host = check_url(url, allowed)
    ips = {ipaddress.ip_address(row[4][0]) for row in
           await asyncio.get_running_loop().getaddrinfo(host, 443, family=socket.AF_INET)}
    if not ips or any(not ip.is_global or ip.is_multicast for ip in ips):
        raise ValueError('non-public IPv4')
    # No redirects or curlrc. A configured HTTPS proxy must also enforce public egress.
    out, _ = await run('curl', '-q', '-gsS', '--proto', '=https', '--max-time', '12',
                       '--resolve', f'{host}:443:{min(ips)}', '--max-filesize', str(4*M),
                       '-w', '%{response_code}', '--url', url, cap=4*M+3)
    if out[-3:] != b'200':
        raise ValueError('expected HTTP 200 without redirects')
    return out[:-3]


class Pool:
    def __init__(self, policy, state, lab):
        self.p, self.root, self.lab = policy, state, lab
        self.live, self.busy = {}, set()
        self.label = 'boots.worker=' + hashlib.sha256(str(state.resolve()).encode()).hexdigest()[:20]
        self.capacity = 0
        self.security = []
        self.image = None
        self.browser_sandbox = None

    async def setup(self):
        p = self.p
        info = json.loads(await docker('info', '--format', '{{json .}}', cap=M))
        options = info.get('SecurityOptions') or []
        # Never replace a site-specific daemon filter with a more permissive one.
        if 'name=seccomp,profile=builtin' not in options:
            raise RuntimeError('Boots requires Docker with built-in seccomp')
        profile = Path(__file__).resolve().with_name('chromium-seccomp.json')
        self.security = ['--security-opt=seccomp=' + str(profile)]
        if 'name=apparmor' in options and Path('/etc/apparmor.d/boots-worker-v1').is_file():
            self.security.append('--security-opt=apparmor=boots-worker-v1')
        # Pin the same build for the connection check and every subsequent wake.
        image = await docker('image', 'inspect', '--format',
                             '{{.Id}} {{index .Config.Labels "boots.desktop"}}', IMAGE)
        if not re.fullmatch(rb'sha256:[0-9a-f]{64} 10', image.strip()):
            raise RuntimeError('Rebuild boots-worker:local for protected Vault connections')
        self.image = image.decode().split()[0]
        # Clean up only the namespace held exclusively by this supervisor.
        for cid in (await docker('ps', '-q', '--no-trunc', '--filter', 'label='+self.label)).split():
            await docker('rm', '-f', cid.decode())
        if not self.lab and (info['CgroupVersion'] != '2' or info['CgroupDriver'] == 'none'
                             or not all(info[k] for k in ('MemoryLimit', 'CpuCfsQuota', 'PidsLimit'))):
            raise RuntimeError('cgroup v2 with memory, CPU and pids enforcement required')
        self.capacity = max(0, min(p['max_running'], p['budget_milli']//p['cpu_milli'],
            min(p['budget_mib'], info['MemTotal']//M - p['reserve_mib'])//p['ram_mib']))

    async def check_browser(self):
        # Fresh empty guest. No proxy, viewer, snapshot or model-supplied input.
        key = 'browser-check-' + uuid.uuid4().hex
        try:
            cid = await self.wake(key)
            output, rc = await self.execute(cid, *GUEST, 'sandbox', cap=256, seconds=16, check=False)
            self.browser_sandbox = rc == 0 and output.strip() == b'sandboxed'
        finally:
            await self.stop(key)
        return self.browser_sandbox

    async def stop(self, agent):
        if agent in self.live:
            cid, _ = self.live[agent]
            _, rc = await run(*DOCKER, 'stop', '-t', '1', cid, check=False)
            if rc:
                remaining = await docker('ps', '-q', '--no-trunc', '--filter', 'label='+self.label,
                                         '--filter', ('name=' if cid.startswith('boots-') else 'id=')+cid)
                if remaining.strip():
                    await docker('rm', '-f', cid)
            del self.live[agent]

    async def reap(self):
        while True:
            await asyncio.sleep(.2)
            for a in list(self.live):
                if a in self.live and a not in self.busy and time.monotonic()-self.live[a][1] >= self.p['idle_s']:
                    self.busy.add(a)
                    try:
                        await self.stop(a)
                    except Exception as e:
                        print('idle stop failed', e, file=sys.stderr)
                    finally:
                        self.busy.remove(a)

    async def wake(self, agent):
        if agent in self.live:
            return self.live[agent][0]
        if len(self.live) >= self.capacity:
            raise RuntimeError('capacity')
        p = self.p
        available = int(Path('/proc/meminfo').read_text().split('MemAvailable:')[1].split()[0]) // 1024
        if available < p['reserve_mib'] + p['ram_mib']:
            raise RuntimeError('capacity')
        name = 'boots-' + uuid.uuid4().hex
        self.live[agent] = (name, time.monotonic())  # reserve before first await
        args = ['run', '-d', '--rm', '--init', '--name', name, '--label', self.label,
                '--pull=never', '--network=none', '--read-only', '--cap-drop=ALL',
                *self.security, '--security-opt=no-new-privileges', '--log-driver=none', '--user=10001:10001',
                '--ulimit', 'nofile=1024:1024', '--ulimit', 'core=0:0', '--shm-size=64m',
                '--tmpfs', '/tmp:rw,noexec,nosuid,nodev,size=128m,nr_inodes=4096,mode=1777',
                '--tmpfs', f"/work:rw,noexec,nosuid,nodev,size={p['work_mib']}m,nr_inodes=1024,uid=10001,gid=10001,mode=700"]
        for key in ('http_proxy','https_proxy','no_proxy','all_proxy','ftp_proxy'):
            args.extend(['-e', key+'=', '-e', key.upper()+'='])
        if not self.lab:
            args.extend(['--cpus', str(p['cpu_milli']/1000), '--memory', f"{p['ram_mib']}m",
                         '--memory-swap', f"{p['ram_mib']}m", '--pids-limit', '256'])
        cid = (await docker(*args, self.image, seconds=90)).decode().strip()
        self.live[agent] = (cid, time.monotonic())
        if not self.lab:
            await docker('exec', cid, *GUEST, 'limits', str(p['cpu_milli']), str(p['ram_mib']))
        snap = self.root / (agent+'.tar')
        if snap.exists():
            if snap.stat().st_size > p['work_mib']*M:
                raise ValueError('snapshot exceeds policy')
            await docker('exec', '-i', cid, 'tar', '--no-same-owner', '-xf', '-', data=snap.read_bytes())
        return cid

    async def execute(self, cid, *args, **kw):
        return await run(*DOCKER, 'exec', '-i', cid, *args, **kw)

    async def output(self, cid, *args, **kw):
        return (await self.execute(cid, *args, **kw))[0]

    async def sizes(self, cid):
        return dict(image_bytes=int(await docker('image','inspect','--format','{{.Size}}',self.image)),
                    rw_bytes=int(await docker('inspect','--size','--format','{{.SizeRw}}',cid)))

    async def act(self, req):
        a, op = req['agent'], req['op']
        if not re.fullmatch('[a-z0-9][a-z0-9_-]{0,47}', a):
            raise ValueError('invalid agent')
        if a in self.busy:
            raise RuntimeError('busy')
        snap = self.root / (a+'.tar')
        if op == 'status':
            return dict(running=a in self.live, saved_bytes=snap.stat().st_size if snap.exists() else 0,
                        capacity=self.capacity, lab=self.lab)
        if op not in ('stop','shell','download','browse','export','benchmark'):
            raise ValueError('unknown op')
        if op in ('download','browse','export'):
            name = req['name']
            if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,79}', name):
                raise ValueError('invalid basename')
        if op in ('download','browse'):
            check_url(req['url'], self.p['allowed_hosts'])
        if op == 'benchmark' and (a in self.live or snap.exists()):
            raise ValueError('benchmark needs a fresh agent')
        self.busy.add(a)
        try:
            if op == 'stop':
                await self.stop(a)
                return dict(running=False)
            cid = await self.wake(a)
            async with asyncio.timeout(self.p['job_s']):
                if op == 'shell':
                    out, rc = await self.execute(cid, '/bin/sh', '-c', req['cmd'],
                                        merge=True, check=False, seconds=self.p['job_s'])
                    result = dict(exit=rc, output=out.decode(errors='replace'))
                elif op == 'export':
                    out = await self.output(cid, *GUEST, op, name, cap=4*M)
                    # Bounded per-agent outbox. Only the trusted host consumes these files.
                    if len(list(self.root.glob(a+'.*.bin'))) >= 16:
                        raise ValueError('outbox full')
                    path = self.root / (a+'.'+uuid.uuid4().hex+'.bin')
                    with path.open('xb') as f:
                        f.write(out)
                    return dict(path=str(path), name=name, bytes=len(out), sha256=hashlib.sha256(out).hexdigest())
                elif op == 'benchmark':
                    result = json.loads(await self.output(cid, 'python3', '-I', '/opt/bench.py'))
                    result.update(await self.sizes(cid))
                    return result
                else:
                    body = await fetch(req['url'], self.p['allowed_hosts'])
                    result = json.loads(await self.output(cid,*GUEST,op,name,data=body))
                    if op == 'browse':
                        result['links'] = [urljoin(req['url'], x) for x in result['links']]
                # Opaque, bounded archive. Never extracted on the host.
                data = await self.output(cid,'tar','-cf','-','.',cap=self.p['work_mib']*M)
                tmp = snap.with_suffix('.tmp')
                tmp.write_bytes(data)
                tmp.replace(snap)
                return result
        except BaseException:
            if a in self.live:
                await self.stop(a)
            raise
        finally:
            try:
                if op == 'benchmark' and a in self.live:
                    await self.stop(a)
            finally:
                if a in self.live:
                    self.live[a] = (self.live[a][0], time.monotonic())
                self.busy.discard(a)


async def serve(pool):
    await pool.setup()
    tasks = set()
    reaper = asyncio.create_task(pool.reap())

    async def reply(req):
        try:
            value = dict(result=await pool.act(req))
        except Exception as e:
            value = dict(error=str(e) or type(e).__name__)
        print(json.dumps(dict(id=req.get('id'), **value)), flush=True)

    loop = asyncio.get_running_loop()
    reader = asyncio.StreamReader(limit=16384)
    transport, _ = await loop.connect_read_pipe(lambda: asyncio.StreamReaderProtocol(reader), sys.stdin)
    loop.add_signal_handler(signal.SIGTERM, transport.close)
    try:
        while line := await reader.readline():
            try:
                req = json.loads(line)
                if type(req) != dict:
                    raise ValueError()
            except ValueError:
                print('{"error":"invalid JSON object"}', flush=True)
                continue
            if len(tasks) >= pool.p['max_running'] + 1:
                print(json.dumps(dict(id=req.get('id'), error='capacity')), flush=True)
                continue
            task = asyncio.create_task(reply(req))
            tasks.add(task)
            task.add_done_callback(tasks.discard)
            await asyncio.sleep(0)
    finally:
        transport.close()
        if tasks:
            await asyncio.gather(*tasks, return_exceptions=True)
        # Finish any stop already in progress before tearing down the pool.
        while pool.busy:
            await asyncio.sleep(.05)
        reaper.cancel()
        await asyncio.gather(reaper, return_exceptions=True)
        await asyncio.gather(*(pool.stop(a) for a in list(pool.live)))


if __name__ == '__main__':
    os.umask(0o077)
    parser = argparse.ArgumentParser()
    parser.add_argument('--policy', type=Path, default=Path('policy.json'))
    parser.add_argument('--state', type=Path, default=Path('state'))
    parser.add_argument('--trusted-lab-no-cgroups', action='store_true')
    parser.add_argument('--backend', choices=('docker','kvm'), default='docker')
    args = parser.parse_args()
    backend = Pool
    if args.backend == 'kvm':
        if args.trusted_lab_no_cgroups:
            parser.error('lab override forbidden for KVM')
        from vm_pool import KvmPool
        backend = KvmPool
    args.state.mkdir(mode=0o700, exist_ok=True)
    if args.state.is_symlink() or args.state.stat().st_mode & 0o077 or args.state.stat().st_uid != os.getuid():
        sys.exit('private state directory required')
    with (args.state/'.lock').open('a') as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            asyncio.run(serve(backend(validate(json.loads(args.policy.read_text())),
                                   args.state.resolve(), args.trusted_lab_no_cgroups)))
        except Exception as e:
            sys.exit(str(e) or type(e).__name__)
