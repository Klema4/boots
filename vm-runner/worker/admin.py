"""Local Boots setup only. No root, sudo, HTTP, passwords, or free-form commands."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile

BASE = Path(__file__).resolve().parent
ASSETS = BASE/'vm-assets'
DISK_FILES = ('kernel','kernel.version','initrd','rootfs.ext4')
DOCKER = ['docker','--host=unix:///var/run/docker.sock']
DEBIAN = 'debian@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c'
PREBUILT_REPO = 'ghcr.io/klema4/boots-worker'
DESKTOP_VERSION = '10'
PREBUILT_TAG = f'desktop-{DESKTOP_VERSION}'
DOCKER_FILES = ('Dockerfile','guest.py','vault.py','bench.py','desktop.py','appearance.py','boots.svg','InstrumentSans.ttf','OFL.txt')
SOURCES = ('Dockerfile','Dockerfile.kvm','guest.py','vault.py','bench.py','desktop.py','appearance.py','boots.svg','InstrumentSans.ttf','OFL.txt','vm_guest.py','vm_init.sh')


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f,'sha256').hexdigest()


def command(*args):
    try:
        return subprocess.check_output(args, stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                       text=True, timeout=8).strip().splitlines()[0]
    except (OSError,subprocess.SubprocessError,IndexError):
        return ''


def kvm_api():
    try:
        with open('/dev/kvm','rb+',buffering=0) as f:
            return fcntl.ioctl(f,0xAE00,0)
    except OSError:
        return None


def verify_assets(folder):
    if folder.is_symlink() or folder.stat().st_mode & 0o022:
        raise ValueError('unsafe assets directory')
    manifest = (folder/'SHA256SUMS').read_text()
    expected = {}
    for row in manifest.splitlines():
        sha, name = row.split()
        if name not in DISK_FILES or name in expected or not re.fullmatch('[a-f0-9]{64}',sha):
            raise ValueError('invalid manifest')
        expected[name]=sha
    if set(expected)!=set(DISK_FILES):
        raise ValueError('incomplete assets')
    for name in DISK_FILES:
        f=folder/name
        if f.is_symlink() or not f.is_file() or f.stat().st_mode & 0o022 or digest(f)!=expected[name]:
            raise ValueError('invalid asset '+name)
    version=(folder/'kernel.version').read_text().strip()
    if not re.fullmatch(r'[6-9][0-9]*\.[0-9.]+-[0-9]+-amd64',version):
        raise ValueError('unexpected kernel version')
    with (folder/'rootfs.ext4').open('rb') as f:
        f.seek(1080)
        if f.read(2)!=b'\x53\xef':
            raise ValueError('expected ext4 filesystem')
    return version


def capabilities():
    qemu=command('/usr/bin/qemu-system-x86_64','--version')
    version=re.search(r'version (\d+)\.(\d+)',qemu)
    return dict(arch=platform.machine(), linux=platform.system()=='Linux', unprivileged=os.getuid()!=0,
                kvm_device=Path('/dev/kvm').is_char_device(), kvm_api=kvm_api(),
                qemu=qemu, qemu_supported=bool(version and tuple(map(int,version.groups()))>=(7,2)),
                systemd_user=bool(command('/usr/bin/systemctl','--user','show','--property=Version','--value')),
                systemd_run=Path('/usr/bin/systemd-run').is_file(),
                cgroup_v2=Path('/sys/fs/cgroup/cgroup.controllers').exists(),
                available_mib=int(Path('/proc/meminfo').read_text().split('MemAvailable:')[1].split()[0])//1024)


def require_kvm():
    c=capabilities()
    if c['arch']!='x86_64' or c['kvm_api']!=12:
        raise RuntimeError('KVM unavailable: x86_64 and accessible /dev/kvm API 12 required')
    for key in ('linux','unprivileged','qemu_supported','systemd_user','systemd_run','cgroup_v2'):
        if not c[key]:
            raise RuntimeError('KVM prerequisite failed: '+key)
    verify_assets(ASSETS)


def probe():
    result = capabilities()
    result.update(docker=command(*DOCKER,'info','--format','{{.ServerVersion}}'),
                  docker_cgroup=command(*DOCKER,'info','--format','{{.CgroupDriver}}'),
                  docker_image=command(*DOCKER,'image','inspect','--format','{{.Id}}','boots-worker:local'),
                  curl=command('curl','--version'), assets={f:(ASSETS/f).is_file() for f in DISK_FILES})
    if command(*DOCKER,'image','inspect','--format','{{index .Config.Labels "boots.desktop"}}','boots-worker:local') != DESKTOP_VERSION:
        result['docker_image']=''
    try:
        result['kernel_version']=verify_assets(ASSETS)
        result['assets_verified']=True
    except (OSError,ValueError):
        result['assets_verified']=False
    return result


def plan(mode):
    files = SOURCES if mode=='kvm' else DOCKER_FILES
    doc = dict(backend=mode, base=DEBIAN, action='build and tag boots-worker:local',
               installer_sha256=digest(BASE/'admin.py'),
               files={name:digest(BASE/name) for name in files}, arch=platform.machine(),
               host_packages_manual=['python3','curl','docker.io']+
                          (['qemu-system-x86','systemd'] if mode=='kvm' else []))
    if mode=='kvm':
        doc['extra']='create new vm-assets with Linux, initrd and ext4'
    doc['approval']=hashlib.sha256(json.dumps(doc,sort_keys=True).encode()).hexdigest()
    return doc


def worker_inputs_hash(files=None):
    mapping = files if files is not None else {name:digest(BASE/name) for name in DOCKER_FILES}
    subset = {name:mapping[name] for name in DOCKER_FILES}
    payload = dict(base=DEBIAN, desktop=DESKTOP_VERSION, files=subset)
    return hashlib.sha256(json.dumps(payload,sort_keys=True).encode()).hexdigest()


def worker_meta():
    return dict(repo=PREBUILT_REPO, desktop=DESKTOP_VERSION, tag=PREBUILT_TAG,
                base=DEBIAN, worker_sha256=worker_inputs_hash())


def allowed_prebuilt(ref):
    return bool(re.fullmatch(
        rf'{re.escape(PREBUILT_REPO)}(?::(?:latest|desktop-[0-9]+|[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.]+)?)|@sha256:[0-9a-f]{{64}})',
        ref))


def has_buildx():
    try:
        subprocess.run([*DOCKER,'buildx','version'], stdin=subprocess.DEVNULL,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                       check=True, timeout=8)
        return True
    except (OSError, subprocess.SubprocessError):
        return False


def pull_prebuilt(expected_hash):
    if os.environ.get('BOOTS_WORKER_NO_PULL') == '1':
        return None
    ref = os.environ.get('BOOTS_WORKER_IMAGE', f'{PREBUILT_REPO}:{PREBUILT_TAG}').strip()
    if not allowed_prebuilt(ref):
        print('skipping prebuilt worker: disallowed image reference', file=sys.stderr)
        return None
    print(f'pulling prebuilt worker image {ref}', file=sys.stderr)
    try:
        subprocess.run([*DOCKER,'pull',ref], stdin=subprocess.DEVNULL,
                       stdout=sys.stderr, stderr=sys.stderr, check=True, timeout=600)
        raw = subprocess.check_output(
            [*DOCKER,'image','inspect',ref],
            stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL, text=True, timeout=15)
        info = json.loads(raw)[0]
        image = info.get('Id','')
        config = info.get('Config') or {}
        labels = config.get('Labels') or {}
        if not re.fullmatch('sha256:[0-9a-f]{64}', image):
            raise ValueError('invalid image id')
        if labels.get('boots.desktop') != DESKTOP_VERSION:
            raise ValueError('desktop label mismatch')
        if labels.get('boots.worker.sha256') != expected_hash:
            raise ValueError('worker input digest mismatch')
        if config.get('User') != '10001:10001':
            raise ValueError('unexpected image user')
        subprocess.run([*DOCKER,'tag',ref,'boots-worker:local'],
                       stdin=subprocess.DEVNULL, stdout=sys.stderr, stderr=sys.stderr,
                       check=True, timeout=30)
        return image
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, IndexError) as e:
        print(f'prebuilt worker unavailable ({e}); falling back to local build', file=sys.stderr)
        return None


def apply(mode, approval):
    doc=plan(mode)
    if approval!=doc['approval']:
        raise ValueError('approval mismatch')
    if os.getuid()==0 or (mode=='kvm' and (ASSETS.exists() or platform.machine()!='x86_64')):
        raise ValueError('use a non-root account and fresh x86_64 VM destination')
    version=command(*DOCKER,'info','--format','{{.ServerVersion}}')
    if not version or int(version.split('.')[0])<24:
        raise ValueError('Docker Engine >=24 required for setup')
    expected_hash=worker_inputs_hash(doc['files'])
    image=pull_prebuilt(expected_hash)
    if image is None or mode=='kvm':
        if not has_buildx():
            raise RuntimeError('Docker BuildKit (docker-buildx-plugin) is required to build boots-worker:local')
    with tempfile.TemporaryDirectory(dir=BASE) as tmp:
        stage=Path(tmp)
        for name,sha in doc['files'].items():
            data=(BASE/name).read_bytes()
            if hashlib.sha256(data).hexdigest()!=sha:
                raise ValueError('build inputs changed')
            if name.startswith('Dockerfile'):
                data=data.replace(b'FROM debian:bookworm-slim',b'FROM '+DEBIAN.encode())
            (stage/name).write_bytes(data)
        def build(*flags):
            subprocess.run([*DOCKER,'build',*flags,'.'], cwd=stage,check=True,
                           stdin=subprocess.DEVNULL,stdout=sys.stderr)
        if image is None:
            build('--build-arg',f'WORKER_SHA256={expected_hash}','-t','boots-worker:local')
            image=command(*DOCKER,'image','inspect','--format','{{.Id}}','boots-worker:local')
            if not re.fullmatch('sha256:[0-9a-f]{64}',image):
                raise ValueError('failed to resolve built image')
        if mode=='kvm':
            build('-f','Dockerfile.kvm','--output','type=local,dest=out')
            (stage/'out').chmod(0o700)
            verify_assets(stage/'out')
            (stage/'out').rename(ASSETS)
        return dict(image=image, backend=mode, approval=approval)


if __name__=='__main__':
    os.umask(0o077)
    cli=argparse.ArgumentParser(allow_abbrev=False)
    actions=cli.add_subparsers(dest='action',required=True)
    actions.add_parser('probe')
    actions.add_parser('worker-meta')
    for action in ('plan','apply'):
        parser=actions.add_parser(action,allow_abbrev=False)
        parser.add_argument('mode',choices=('docker','kvm'))
        if action=='apply':
            parser.add_argument('--approve',required=True)
    args=cli.parse_args()
    try:
        if args.action=='probe':
            result=probe()
        elif args.action=='worker-meta':
            result=worker_meta()
        elif args.action=='plan':
            result=plan(args.mode)
        else:
            result=apply(args.mode,args.approve)
        print(json.dumps(result))
    except Exception as e:
        sys.exit(str(e))
