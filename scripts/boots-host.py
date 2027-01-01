"""Embedded Linux bootstrap. Receives the bundled Worker and a one-time code over stdin."""
import base64
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit


def unpack(files):
    # Retain this release across sessions so verified KVM assets can be reused.
    if any(Path(name).is_absolute() or ".." in Path(name).parts for name in files):
        raise ValueError("Invalid bundle path")
    digest = hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()
    files = {name: base64.b64decode(value, validate=True) if name=="vm-runner/worker/InstrumentSans.ttf"
             else value.encode() for name, value in files.items()}
    directory = Path.home() / ".local/share/boots/workers" / digest
    if not directory.exists():
        directory.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=directory.parent) as scratch:
            for name, source in files.items():
                path = Path(scratch) / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(source)
            os.rename(scratch, directory)
    if directory.is_symlink() or directory.stat().st_uid != os.getuid() or directory.stat().st_mode & 0o077:
        raise ValueError("Private bundle directory required")
    for name, source in files.items():
        path = directory / name
        if path.is_symlink() or path.read_bytes() != source:
            raise ValueError("Bundle changed")
    subprocess.run(["sha256sum", "-c", "--quiet", "SOURCES.sha256"],
                   cwd=directory / "vm-runner/worker", check=True)
    return directory


def main():
    if not sys.platform.startswith("linux"):
        sys.exit("Only Linux servers are supported.")
    if os.geteuid() == 0:
        sys.exit("Use a non-root Linux account (not root).")
    if sys.version_info < (3, 11):
        sys.exit("Python 3.11+ is required on the server.")
    os.umask(0o077)
    print("boots-host-ready", flush=True)
    data = json.loads(sys.stdin.readline())
    directory = unpack(data["files"])
    origin = data["origin"]
    with tempfile.TemporaryDirectory() as tmp:
        if data["cert"]:
            cert = Path(tmp) / "server.pem"
            cert.write_text(data["cert"])
            os.environ.update(SSL_CERT_FILE=str(cert), SSL_CERT_DIR=tmp + "/no-ca-directory",
                              no_proxy=urlsplit(origin).hostname)
        os.chdir(directory)
        with subprocess.Popen([sys.executable, "-I", "scripts/boots-setup.py", "--pair-pipe"],
                              stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as helper:
            try:
                helper.stdin.write(origin + "\n" + data["code"] + "\n")
                helper.stdin.close()
                while helper.poll() is None:
                    if select.select([sys.stdin], [], [], 1)[0]:
                        break
            finally:
                if helper.poll() is None:
                    helper.terminate()
                    try:
                        helper.wait(timeout=15)
                    except subprocess.TimeoutExpired:
                        helper.kill()
            sys.exit(helper.wait())


if __name__ == "__main__":
    main()
