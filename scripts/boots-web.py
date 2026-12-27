"""One loopback CONNECT proxy per Docker Computer, over docker exec stdio.

The guest has no network interface except lo. Treat every frame from it as
untrusted. Only the Linux helper resolves and connects to public TCP/443.
"""
import asyncio
import errno
import ipaddress
from pathlib import Path
import re
import socket
import struct
import sys

HEADER = struct.Struct("!IBH")
OPEN, DATA, END = 1, 2, 3
CHUNK, MAX = 16384, 32
DENIED = b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n"
READY = b"HTTP/1.1 200 Connection Established\r\n\r\n"
LABEL = r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?"
HOST = re.compile(rf"(?:{LABEL}\.)+[a-z][a-z0-9-]{{0,61}}[a-z0-9]")


def public(address):
    ip = ipaddress.IPv4Address(address)
    if (not ip.is_global or ip.is_multicast or ip.is_reserved
            or ip in ipaddress.ip_network("192.0.0.0/24")
            or address == "168.63.129.16"):
        return False
    # Publicly addressed interfaces on the Linux host are also off-limits.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        try:
            probe.bind((address, 0))
        except OSError as exc:
            return exc.errno == errno.EADDRNOTAVAIL
        return False


async def connect(request):
    line = request.split(b"\r\n", 1)[0].decode("ascii")
    match = re.fullmatch(r"CONNECT ([a-zA-Z0-9.-]{1,253}):443 HTTP/1\.[01]", line)
    name = match[1].lower() if match else ""
    address = await resolve_public(name, 443)
    return await asyncio.open_connection(address, 443, family=socket.AF_INET)


async def resolve_public(name, port):
    if not name or len(name) > 253 or not HOST.fullmatch(name) or name.endswith((".internal", ".local", ".localhost", ".lan", ".home.arpa")):
        raise ValueError("Invalid public destination")
    answers = await asyncio.get_running_loop().getaddrinfo(
        name + ".", port, family=socket.AF_INET, type=socket.SOCK_STREAM)
    ips = list(dict.fromkeys(row[4][0] for row in answers))
    if not ips or not all(map(public, ips)):
        raise ValueError("Non-public address")
    # Pin the exact checked address. No second hostname lookup, proxy environment
    # variables, redirects, cookies or host trust store in this connection.
    return ips[0]


class Bridge:
    def __init__(self, reader, writer, host):
        self.reader, self.writer, self.host = reader, writer, host
        self.streams = {}
        self.serial = 0

    async def send(self, key, kind, payload=b""):
        if self.writer.is_closing():
            raise ConnectionError("Proxy closed")
        self.writer.write(HEADER.pack(key, kind, len(payload)) + payload)
        await asyncio.wait_for(self.writer.drain(), 10)

    async def outgoing(self, key, reader):
        while data := await asyncio.wait_for(reader.read(CHUNK), 60):
            await self.send(key, DATA, data)

    async def incoming(self, queue, writer):
        if self.host:
            # Only start forwarding with a TLS handshake record.
            first = b""
            while len(first) < 3:
                chunk = await asyncio.wait_for(queue.get(), 10)
                if not chunk:
                    return
                first += chunk
            if first[:3] not in (b"\x16\x03\x01", b"\x16\x03\x03"):
                return
            writer.write(first)
        while data := await asyncio.wait_for(queue.get(), 60):
            writer.write(data)
            await asyncio.wait_for(writer.drain(), 10)

    async def tunnel(self, key, queue, request=None, reader=None, writer=None):
        try:
            if self.host:
                try:
                    reader, writer = await asyncio.wait_for(connect(request), 8)
                except (ValueError, OSError):
                    await self.send(key, DATA, DENIED)
                    return
                await self.send(key, DATA, READY)
            else:
                request = await asyncio.wait_for(reader.readuntil(b"\r\n\r\n"), 8)
                if len(request) > CHUNK:
                    return
                await self.send(key, OPEN, request)
            pair = [asyncio.create_task(self.incoming(queue, writer)),
                    asyncio.create_task(self.outgoing(key, reader))]
            try:
                await asyncio.wait(pair, return_when=asyncio.FIRST_COMPLETED)
            finally:
                for t in pair:
                    t.cancel()
                await asyncio.gather(*pair, return_exceptions=True)
        except (OSError, EOFError, ValueError, asyncio.LimitOverrunError):
            pass
        finally:
            self.streams.pop(key, None)
            if writer:
                writer.close()
            try:
                await self.send(key, END)
            except (OSError, RuntimeError):
                pass

    def start(self, key, **kwargs):
        queue = asyncio.Queue(32)
        task = asyncio.create_task(self.tunnel(key, queue, **kwargs))
        self.streams[key] = queue, task

    def accepted(self, reader, writer):
        if len(self.streams) >= MAX:
            writer.close()
            return
        self.serial += 1
        self.start(self.serial, reader=reader, writer=writer)

    async def run(self):
        try:
            while True:
                key, kind, size = HEADER.unpack(await self.reader.readexactly(HEADER.size))
                if not key or size > CHUNK or kind not in (OPEN, DATA, END) or (kind == END) != (size == 0):
                    raise ValueError("Invalid web frame")
                payload = await self.reader.readexactly(size)
                if kind == OPEN:
                    if not self.host or key in self.streams:
                        raise ValueError("Invalid connection")
                    if len(self.streams) >= MAX:
                        await self.send(key, END)
                    else:
                        self.start(key, request=payload)
                elif key in self.streams:
                    queue, task = self.streams[key]
                    try:
                        queue.put_nowait(payload)
                    except asyncio.QueueFull:
                        task.cancel()
        except (EOFError, OSError, ValueError):
            pass
        finally:
            self.writer.close()
            tasks = [task for _, task in self.streams.values()]
            for task in tasks:
                task.cancel()
            await asyncio.gather(*tasks, return_exceptions=True)


async def guest():
    loop = asyncio.get_running_loop()
    reader = asyncio.StreamReader()
    await loop.connect_read_pipe(lambda: asyncio.StreamReaderProtocol(reader), sys.stdin.buffer)
    transport, proto = await loop.connect_write_pipe(asyncio.streams.FlowControlMixin, sys.stdout.buffer)
    writer = asyncio.StreamWriter(transport, proto, None, loop)
    bridge = Bridge(reader, writer, False)
    async with await asyncio.start_server(bridge.accepted, "127.0.0.1", 18080, limit=CHUNK):
        Path("/tmp/.boots-web").touch()
        writer.write(b"ready\n")
        await bridge.run()


class Web:
    def __init__(self):
        self.proc = self.task = None

    async def open(self, docker, cid):
        self.proc = proc = await asyncio.create_subprocess_exec(
            *docker, "exec", "-i", cid, "python3", "-I", "-u", "-c", Path(__file__).read_text(),
            stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.DEVNULL)
        if await asyncio.wait_for(proc.stdout.readline(), 5) != b"ready\n":
            raise RuntimeError("Proxy did not start")
        self.task = asyncio.create_task(Bridge(proc.stdout, proc.stdin, True).run())

    async def close(self):
        if self.task:
            self.task.cancel()
            await asyncio.gather(self.task, return_exceptions=True)
        if self.proc:
            self.proc.stdin.close()
            try:
                await asyncio.wait_for(self.proc.wait(), 2)
            except TimeoutError:
                self.proc.kill()
                await self.proc.communicate()


if __name__ == "__main__":
    asyncio.run(guest())
