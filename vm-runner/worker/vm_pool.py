"""QEMU/KVM adapter. The Docker supervisor owns the common policy and JSONL loop."""
import asyncio
import json
import os
from pathlib import Path
import signal
import sys
import time

from admin import ASSETS, require_kvm
from vm_transport import ready, rpc
from worker import Pool, M


def scope(p):
    return ['/usr/bin/systemd-run', '--user', '--scope', '--quiet',
            '-p', f"CPUQuota={p['cpu_milli']/10:g}%",
            '-p', f"MemoryMax={p['ram_mib']+256}M", '-p', 'MemorySwapMax=0',
            '-p', 'TasksMax=128', sys.executable, '-I', str(Path(__file__).resolve().with_name('vm_guard.py')),
            json.dumps({key:p[key] for key in ('work_mib','cpu_milli','ram_mib')})]


class KvmPool(Pool):
    async def setup(self):
        if self.lab:
            raise RuntimeError('lab override forbidden for KVM')
        require_kvm()
        p = self.p
        self.cost = p['ram_mib']+256
        physical = int(Path('/proc/meminfo').read_text().split('MemTotal:')[1].split()[0]) // 1024
        self.capacity = max(0,min(p['max_running'], p['budget_milli']//p['cpu_milli'],
                          min(p['budget_mib'], physical-p['reserve_mib'])//self.cost))

    async def wake(self, agent):
        if agent in self.live:
            return self.live[agent][0]
        avail = int(Path('/proc/meminfo').read_text().split('MemAvailable:')[1].split()[0]) // 1024
        if len(self.live) >= self.capacity or avail < self.cost + self.p['reserve_mib']:
            raise RuntimeError('capacity')
        self.live[agent] = (None,time.monotonic())
        env = {k:os.environ[k] for k in ('XDG_RUNTIME_DIR','DBUS_SESSION_BUS_ADDRESS','HOME','PATH','LANG')
               if k in os.environ}
        proc = await asyncio.create_subprocess_exec(*scope(self.p), cwd=ASSETS, env=env,
                start_new_session=True, stdin=asyncio.subprocess.PIPE,stdout=asyncio.subprocess.PIPE)
        self.live[agent] = (proc,time.monotonic())
        try:
            await ready(proc)
        except asyncio.IncompleteReadError:
            raise RuntimeError('KVM boot failed, check systemd scope, cgroups and guest image') from None
        snap = self.root / (agent+'.tar')
        if snap.exists():
            if snap.stat().st_size > self.p['work_mib']*M:
                raise ValueError('snapshot exceeds policy')
            await self.output(proc, 'tar','--no-same-owner','-xf','-',data=snap.read_bytes())
        return proc

    async def execute(self, proc, *args, **kw):
        kw.setdefault('seconds',max(30,self.p['job_s']))
        return await rpc(proc,*args,**kw)

    async def sizes(self, proc):
        return dict(image_bytes=sum((ASSETS/n).stat().st_size for n in ('kernel','initrd','rootfs.ext4')),
                    rw_bytes=0)

    async def stop(self,agent):
        if agent not in self.live:
            return
        proc = self.live[agent][0]
        if proc is not None:
            if proc.returncode is None:
                # Never accumulate untrusted guest output while shutting down.
                async def drain():
                    while await proc.stdout.read(65536):
                        pass
                    await proc.wait()
                for sig in (signal.SIGTERM, signal.SIGKILL):
                    try:
                        os.killpg(proc.pid, sig)
                    except ProcessLookupError:
                        pass
                    try:
                        await asyncio.wait_for(drain(), 3)
                        break
                    except asyncio.TimeoutError:
                        if sig == signal.SIGKILL:
                            raise
            if proc.stdin:
                proc.stdin.close()
        del self.live[agent]
