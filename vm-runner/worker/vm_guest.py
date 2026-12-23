"""Guest-only init and bounded, binary-safe RPC over virtio-serial."""
import ctypes
import fcntl
import glob
import json
import os
import resource
import socket
import struct
import subprocess
import time

MAX = 128 * 1024**2


def read_exact(fd, n):
    data = bytearray()
    while len(data) < n:
        part = os.read(fd, min(65536, n-len(data)))
        if not part:
            raise EOFError
        data.extend(part)
    return data


def send(fd, data):
    view = memoryview(data)
    while view:
        view = view[os.write(fd, view[:65536]):]


def serve(fd):
    send(fd, b'BOOTS1\n')
    while True:
        length, size = struct.unpack('!II', read_exact(fd, 8))
        if length > 32768 or size > MAX:
            raise ValueError('oversized request')
        req = json.loads(read_exact(fd, length))
        data = read_exact(fd, size)
        # The host supplies argv, not the model. Only the shell payload is editable.
        p = subprocess.run(req['argv'], input=data, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT if req['merge'] else subprocess.DEVNULL,
                           env={'HOME':'/tmp', 'PATH':'/usr/bin:/bin', 'LANG':'C.UTF-8'})
        send(fd, struct.pack('!iI', p.returncode, len(p.stdout)))
        send(fd, p.stdout)


def init():
    if os.getpid() != 1 or os.getuid() != 0:
        raise RuntimeError('expected guest init')
    socket.sethostname('boots-' + os.urandom(6).hex())
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        fcntl.ioctl(s.fileno(), 0x8914, struct.pack('16sh22x', b'lo', 1))  # SIOCSIFFLAGS
    for _ in range(100):
        try:
            ports = glob.glob('/dev/vport*p1')
            if len(ports) != 1:
                raise FileNotFoundError('waiting for the single control port')
            fd = os.open(ports[0], os.O_RDWR | os.O_CLOEXEC)
            break
        except FileNotFoundError:
            time.sleep(.05)
    else:
        raise RuntimeError('virtio port unavailable')
    pid = os.fork()
    if pid == 0:
        os.setgroups([])
        os.setgid(10001)
        os.setuid(10001)
        if ctypes.CDLL(None).prctl(38, 1, 0, 0, 0):
            raise RuntimeError('no_new_privs failed')
        resource.setrlimit(resource.RLIMIT_NPROC, (128,128))
        resource.setrlimit(resource.RLIMIT_NOFILE, (1024,1024))
        resource.setrlimit(resource.RLIMIT_CORE, (0,0))
        os.umask(0o077)
        serve(fd)
    os.close(fd)
    while os.wait()[0] != pid:
        pass


if __name__ == '__main__':
    init()
