"""One fixed workload in a fresh container. Exclude the sampler from /proc stats."""
import json
import os
from pathlib import Path
import subprocess
import time

tick = os.sysconf('SC_CLK_TCK')


def sample():
    pss = rss = ticks = missed = 0
    for p in Path('/proc').glob('[0-9]*'):
        if p.name == str(os.getpid()):
            continue
        try:
            fields = (p / 'stat').read_text().rsplit(')', 1)[1].split()
            # utime, stime, cutime, cstime
            ticks += sum(map(int, fields[11:15]))
            if fields[0] == 'Z':
                continue
            rss += int(fields[21]) * os.sysconf('SC_PAGESIZE') // 1024
            rollup = (p / 'smaps_rollup').read_text()
            pss += int(rollup.split('\nPss:')[1].split()[0])
        except PermissionError:
            missed += 1
        except (FileNotFoundError, ProcessLookupError):
            pass
    # The sampler reaps guest.py. Orphans are reaped by the container init.
    own = os.times()
    cpu = ticks / tick + own.children_user + own.children_system
    tmpfs = 0
    for path in ['/work', '/tmp', '/dev/shm']:
        fs = os.statvfs(path)
        tmpfs += (fs.f_blocks - fs.f_bfree) * fs.f_frsize
    return cpu, pss, rss, missed, tmpfs


def measure(job=None):
    before = sample()[0]
    start = time.monotonic()
    if job:
        proc = subprocess.Popen(['python3', '-I', '/opt/guest.py', 'browse', job],
                                stdin=subprocess.PIPE, stdout=subprocess.DEVNULL)
        proc.stdin.write(b'<title>Boots</title><h1>Benchmark</h1>' + b'<p>A simple page</p>' * 100)
        proc.stdin.close()
    readings = []
    while True:
        readings.append(sample())
        if job:
            if proc.poll() is not None:
                if proc.returncode:
                    raise RuntimeError('browser task failed')
                break
        elif time.monotonic() - start >= 3:
            break
        time.sleep(.05)
    after = sample()[0]
    wall = time.monotonic() - start
    return dict(seconds=round(wall, 3), cpu_seconds=round(after-before, 3),
                core_percent=round(100*(after-before)/wall, 1),
                peak_pss_KiB=max(x[1] for x in readings),
                peak_rss_sum_KiB=max(x[2] for x in readings),
                pss_denied=max(x[3] for x in readings),
                peak_tmpfs_bytes=max(x[4] for x in readings), samples=len(readings))


print(json.dumps(dict(idle=measure(), browser=[measure(f'bench{i}.png') for i in range(3)])))
