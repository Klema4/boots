"""Connect a trusted Linux server over SSH or a local Lima guest to Boots."""
import asyncio
import json
import os
from pathlib import Path
import re
import shlex
import ssl
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit

LIMA = "/opt/homebrew/bin/limactl"
NAME = "boots-lab"
PORT = 18443
LOCAL = "http://127.0.0.1:8080"


def lima(*args, timeout=30):
    return subprocess.check_output([LIMA, *args], timeout=timeout, stdin=subprocess.DEVNULL)


def status():
    if not Path(LIMA).is_file():
        return "missing"
    for line in lima("list", "--json").splitlines():
        vm = json.loads(line)
        if vm["name"] == NAME:
            if vm["config"].get("mounts") or vm["arch"] != "aarch64":
                return "incompatible"
            return vm["status"].lower()
    return "absent"


def prepare(template, directory):
    state = status()
    if state == "absent":
        config = directory / "boots-lab.yaml"
        config.write_text(template)
        lima("start", "--tty=false", "--name=boots-lab", str(config), timeout=1200)
    elif state == "stopped":
        lima("start", "--tty=false", NAME, timeout=300)
    if status() != "running":
        raise RuntimeError("Cannot use this Lima instance")


def certificate(directory, ssh):
    key, cert = directory / "key.pem", directory / "cert.pem"
    config = directory / "openssl.cnf"
    san = "IP:127.0.0.1" if ssh else "DNS:host.lima.internal"
    config.write_text(f"""[req]
distinguished_name=dn
x509_extensions=ext
[dn]
[ext]
subjectAltName={san}
basicConstraints=critical,CA:FALSE
extendedKeyUsage=serverAuth
""")
    subprocess.run(["/usr/bin/openssl", "req", "-newkey", "rsa:2048", "-nodes", "-x509",
                    "-days", "30", "-subj", "/CN=Boots", "-config", str(config),
                    "-keyout", str(key), "-out", str(cert)], check=True, stdin=subprocess.DEVNULL)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    key.unlink()
    return ctx, cert.read_text()


async def proxy(reader, writer):
    # Restrict the local TLS endpoint to the one installer route.
    try:
        headers = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), 5)
        if not headers.startswith(b"POST /v1/runner/installer HTTP/1.1\r\n"):
            return
        lengths = [int(h.split(b":", 1)[1]) for h in headers.splitlines()
                   if h.lower().startswith(b"content-length:")]
        if len(lengths) != 1 or not 0 <= lengths[0] <= 65536 or b"transfer-encoding" in headers.lower():
            return
        auth = [h for h in headers.splitlines() if re.fullmatch(
            rb"Authorization: Bearer [a-f0-9]{48,128}", h)]
        if len(auth) != 1:
            return
        body = await asyncio.wait_for(reader.readexactly(lengths[0]), 5)
        src, dst = await asyncio.open_connection("127.0.0.1", 8080)
        try:
            dst.write(b"POST /v1/runner/installer HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n"
                      b"Connection: close\r\nContent-Type: application/json\r\n" + auth[0] +
                      b"\r\nContent-Length: " + str(len(body)).encode() + b"\r\n\r\n" + body)
            await dst.drain()
            while chunk := await asyncio.wait_for(src.read(65536), 8):
                writer.write(chunk)
                await writer.drain()
        finally:
            dst.close()
    except (OSError, ValueError, asyncio.IncompleteReadError, asyncio.TimeoutError):
        pass
    finally:
        writer.close()


def ssh_command(host, port, guest):
    # Accept a single trusted destination, never shell text or extra ssh options.
    if len(host) > 255 or not re.fullmatch(r"(?:[\w][\w.-]*@)?[\w][\w.-]*", host, re.ASCII):
        raise ValueError("Invalid SSH destination")
    cmd = ["/usr/bin/ssh", "-T", "-a", "-x", "-oBatchMode=yes", "-oStrictHostKeyChecking=yes",
           "-oControlPath=none", "-oConnectTimeout=12", "-oExitOnForwardFailure=yes",
           "-oServerAliveInterval=15", "-oServerAliveCountMax=3"]
    if port:
        cmd.extend(["-R", f"127.0.0.1:{PORT}:127.0.0.1:{port}"])
    else:
        cmd.append("-oClearAllForwardings=yes")
    return [*cmd, "--", host, "python3 -I -c " + shlex.quote(guest)]


async def run_host(config, port, cert):
    host, guest = config["ssh"], config["guest"]
    origin = config["origin"]
    if origin == LOCAL:
        origin = "https://127.0.0.1:18443" if host else "https://host.lima.internal:18443"
    cmd = (ssh_command(host, port, guest) if host else
           [LIMA, "shell", "--workdir", "/", NAME, "python3", "-I", "-c", guest])
    proc = await asyncio.create_subprocess_exec(*cmd, stdin=asyncio.subprocess.PIPE,
                                                stdout=asyncio.subprocess.PIPE)
    try:
        # Don't consume a server pairing slot until the host is reachable.
        if await asyncio.wait_for(proc.stdout.readline(), 25) != b"boots-host-ready\n":
            raise RuntimeError("Host unavailable")
        print("ready", flush=True)
        data = json.loads(sys.stdin.readline())
        data.update(cert=cert, origin=origin)
        # Leave stdin open for the session. If the launcher dies, EOF tells
        # the remote wrapper to terminate the helper, including over HTTPS.
        proc.stdin.write(json.dumps(data).encode() + b"\n")
        await proc.stdin.drain()
        # Companion holds its end of stdin open. Also clean up on a desktop crash.
        loop = asyncio.get_running_loop()
        closed = loop.create_future()
        loop.add_reader(sys.stdin.fileno(), closed.cancel)
        done = asyncio.create_task(proc.wait())
        try:
            await asyncio.wait((closed, done), return_when=asyncio.FIRST_COMPLETED)
        finally:
            loop.remove_reader(sys.stdin.fileno())
        if closed.done() and proc.returncode is None:
            proc.stdin.close()
            return await asyncio.wait_for(done, 20)
        return await done
    finally:
        if proc.returncode is None:
            proc.kill()
            await proc.wait()


async def launch(directory):
    config = json.loads(sys.stdin.readline())
    ssh = config["ssh"] is not None
    if ssh and not config["ssh"]:
        raise ValueError("Missing SSH host")
    if not ssh:
        prepare(config["template"], directory)
    if config["origin"] != LOCAL:
        if urlsplit(config["origin"]).scheme != "https":
            raise ValueError("Use HTTPS")
        return await run_host(config, None, None)
    # A guest's loopback is not the desktop. Expose only the installer, with a
    # fresh certificate pinned by the helper. SSH carries the remote leg.
    ctx, cert = certificate(directory, ssh)
    async with await asyncio.start_server(proxy, "127.0.0.1", 0 if ssh else PORT, ssl=ctx) as server:
        return await run_host(config, server.sockets[0].getsockname()[1], cert)


if __name__ == "__main__":
    os.umask(0o077)
    if sys.argv[1:] == ["status"]:
        print(status())
    else:
        with tempfile.TemporaryDirectory() as folder:
            sys.exit(asyncio.run(launch(Path(folder))))
