"""Offline checks for VM contracts. No privileged steps or hypervisor required."""
import asyncio
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

import admin
import vm_guard
import vm_pool
import vm_transport

P=json.loads(Path('policy.json').read_text())


class Checks(unittest.IsolatedAsyncioTestCase):
    def test_kvm_required(self):
        with patch.object(admin,'capabilities',return_value={'arch':'x86_64','kvm_api':None}):
            with self.assertRaisesRegex(RuntimeError,'KVM unavailable'):
                admin.require_kvm()
        r=subprocess.run([sys.executable,'worker.py','--backend','kvm','--trusted-lab-no-cgroups'],
                         capture_output=True,text=True)
        self.assertNotEqual(r.returncode,0)
        self.assertIn('override forbidden',r.stderr)
        for mode in ('kvm','docker'):
            with patch.object(admin,'command') as command:
                with self.assertRaisesRegex(ValueError,'approval mismatch'):
                    admin.apply(mode,'wrong')
                command.assert_not_called()
        self.assertNotEqual(admin.plan('docker')['approval'],admin.plan('kvm')['approval'])

    def test_qemu(self):
        q=vm_transport.qemu(P)
        self.assertIn('q35,accel=kvm',q)
        self.assertNotIn('tcg',' '.join(q))
        self.assertEqual(q[q.index('-nic')+1],'none')
        self.assertEqual(q[q.index('-smp')+1],'1')
        self.assertEqual(q[q.index('-m')+1],'768')
        self.assertIn('readonly=on',q[q.index('-drive')+1])
        self.assertNotIn('-virtfs',q)
        args=vm_pool.scope(P)
        for x in ('CPUQuota=100%','MemoryMax=1024M','TasksMax=128','MemorySwapMax=0'):
            self.assertIn(x,args)

    def test_controls_and_assets(self):
        with tempfile.TemporaryDirectory(dir='.') as tmp:
            root=Path(tmp)
            files={'cpu.max':'100000 100000','memory.max':str(1024**3),'memory.swap.max':'0','pids.max':'128'}
            for k,v in files.items():
                (root/k).write_text(v)
            vm_guard.verify(root,P)
            for k,v in files.items():
                (root/k).write_text('max')
                with self.assertRaises(ValueError):
                    vm_guard.verify(root,P)
                (root/k).write_text(v)
            (root/'kernel.version').write_text('6.1.0-59-amd64')
            (root/'kernel').write_bytes(b'fixture')
            (root/'initrd').write_bytes(b'fixture')
            (root/'rootfs.ext4').write_bytes(bytes(1080)+b'\x53\xef')
            for name in admin.DISK_FILES:
                (root/name).chmod(0o600)
            (root/'SHA256SUMS').write_text(''.join(f'{admin.digest(root/f)}  {f}\n' for f in admin.DISK_FILES))
            self.assertEqual(admin.verify_assets(root),'6.1.0-59-amd64')
            (root/'kernel').write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError,'invalid asset'):
                admin.verify_assets(root)

    async def test_frames(self):
        class Pipe(io.BytesIO):
            async def drain(self):
                pass
        p=SimpleNamespace(stdin=Pipe(),stdout=asyncio.StreamReader())
        p.stdout.feed_data(b'BOOTS1\n'+struct.pack('!iI',0,2)+b'OK')
        await vm_transport.ready(p)
        self.assertEqual(await vm_transport.rpc(p,'cat',data=b'\x00raw'),(b'OK',0))
        self.assertTrue(p.stdin.getvalue().endswith(b'\x00raw'))
        p.stdout.feed_data(struct.pack('!iI',0,1000000))
        with self.assertRaisesRegex(ValueError,'output limit'):
            await vm_transport.rpc(p,'cat')

    async def test_lifecycle(self):
        with tempfile.TemporaryDirectory(dir='.') as tmp, patch.object(vm_pool,'require_kvm'), \
             patch.object(vm_pool.asyncio,'create_subprocess_exec') as spawn, \
             patch.object(vm_pool,'ready'), patch.object(vm_pool,'rpc') as rpc:
            pool=vm_pool.KvmPool(P,Path(tmp),False)
            await pool.setup()
            proc=SimpleNamespace(stdin=None,returncode=0)
            spawn.return_value=proc
            self.assertFalse((await pool.act(dict(agent='a',op='status')))['running'])
            spawn.assert_not_called()
            rpc.side_effect=[(b'hi',0),(b'opaque',0),(b'',0)]
            self.assertEqual((await pool.act(dict(agent='a',op='shell',cmd='echo hi')))['output'],'hi')
            self.assertEqual((Path(tmp)/'a.tar').read_bytes(),b'opaque')
            self.assertEqual(pool.capacity,1)
            with self.assertRaisesRegex(RuntimeError,'capacity'):
                await pool.wake('b')
            await pool.stop('a')
            await pool.wake('a')
            self.assertEqual(rpc.call_args.kwargs['data'],b'opaque')
            self.assertEqual(spawn.await_count,2)
            await pool.stop('a')
            self.assertFalse(pool.live)


if __name__=='__main__':
    unittest.main(verbosity=2)
