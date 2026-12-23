"""Fixed QEMU machine and bounded virtio frames. No KVM fallback."""
import asyncio
import json
import struct


def qemu(p):
    return ['/usr/bin/qemu-system-x86_64', '-no-user-config', '-nodefaults', '-no-reboot',
            '-machine', 'q35,accel=kvm', '-cpu', 'host', '-smp', str((p['cpu_milli']+999)//1000),
            '-m', str(p['ram_mib']), '-nic', 'none', '-display', 'none', '-monitor', 'none', '-serial', 'null',
            '-kernel', 'kernel', '-initrd', 'initrd', '-append',
            f"root=/dev/vda rootfstype=ext4 ro init=/opt/boots-init boots_work={p['work_mib']} panic=1 console=ttyS0",
            '-drive', 'if=none,id=os,file=rootfs.ext4,format=raw,readonly=on',
            '-device', 'virtio-serial-pci', '-device', 'virtio-blk-pci,drive=os',
            '-chardev', 'stdio,id=control,signal=off',
            '-device', 'virtserialport,chardev=control,name=boots',
            '-sandbox', 'on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny']


async def ready(proc):
    async with asyncio.timeout(90):
        if await proc.stdout.readexactly(7) != b'BOOTS1\n':
            raise RuntimeError('invalid guest handshake')


async def rpc(proc, *args, data=b'', cap=65536, merge=False, check=True, seconds=30):
    header = json.dumps(dict(argv=args,merge=merge)).encode()
    if len(header)>32768 or len(data)>128*1024**2:
        raise ValueError('request too large')
    async with asyncio.timeout(seconds):
        proc.stdin.write(struct.pack('!II',len(header),len(data))+header)
        for i in range(0,len(data),65536):
            proc.stdin.write(data[i:i+65536])
            await proc.stdin.drain()
        await proc.stdin.drain()
        rc, size = struct.unpack('!iI',await proc.stdout.readexactly(8))
        if size > cap:
            raise ValueError('output limit exceeded')
        out = await proc.stdout.readexactly(size)
        if check and rc:
            raise RuntimeError(f'guest command failed ({rc})')
        return out, rc
