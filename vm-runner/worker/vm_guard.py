"""Executed in a transient cgroup scope. No QEMU unless the kernel confirms caps."""
import ctypes
import json
import os
from pathlib import Path
import resource
import signal
import sys


def verify(root, p):
    cpu, period = map(int, (root/'cpu.max').read_text().split())
    if not (0 < cpu*1000 <= period*p['cpu_milli']
            and 0 < int((root/'memory.max').read_text()) <= (p['ram_mib']+256)*1024**2
            and int((root/'memory.swap.max').read_text()) == 0
            and 0 < int((root/'pids.max').read_text()) <= 128):
        raise RuntimeError('KVM scope limits not enforced')


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from vm_transport import qemu
    p = json.loads(sys.argv[1])
    libc = ctypes.CDLL(None)
    if (not os.getuid() or libc.prctl(1, signal.SIGKILL, 0, 0, 0)
            or libc.prctl(38,1,0,0,0) or os.getppid() == 1):
        raise RuntimeError('unsafe QEMU process')
    cg = next(s[3:] for s in Path('/proc/self/cgroup').read_text().splitlines() if s.startswith('0::'))
    verify(Path('/sys/fs/cgroup') / cg.lstrip('/'), p)
    resource.setrlimit(resource.RLIMIT_CORE, (0,0))
    args = qemu(p)
    os.execve(args[0], args, {'PATH':'/usr/bin:/bin', 'LANG':'C.UTF-8', 'HOME':'/nonexistent'})
