"""Offline proxy checks. No external traffic or Docker daemon required."""
import asyncio
from pathlib import Path
import runpy
import socket
import unittest
from unittest.mock import AsyncMock, Mock, patch

web = runpy.run_path(str(Path(__file__).resolve().parents[2] / "scripts/boots-web.py"))


class PublicWeb(unittest.IsolatedAsyncioTestCase):
    async def test_only_https_domain_requests(self):
        with patch.object(asyncio.get_running_loop(), "getaddrinfo") as dns:
            for dest in ("127.0.0.1:443", "[::1]:443", "0x7f000001:443",
                         "host.lima.internal:443", "test.local:443", "router:443",
                         "site.example:8443", "site.example:80", "site.example@host:443"):
                with self.assertRaises(ValueError):
                    await web["connect"](f"CONNECT {dest} HTTP/1.1\r\n\r\n".encode())
            with self.assertRaises(ValueError):
                await web["connect"](b"GET http://example.com/ HTTP/1.1\r\n\r\n")
            dns.assert_not_called()

    async def test_reject_private_mixed_and_local_addresses(self):
        for addr in ("127.0.0.1", "10.1.2.3", "172.20.1.1", "192.168.5.2", "100.64.1.1",
                     "169.254.169.254", "168.63.129.16", "224.0.0.1", "0.0.0.0", "198.18.0.1"):
            self.assertFalse(web["public"](addr))
        with patch.object(socket, "socket"):
            self.assertFalse(web["public"]("1.1.1.1"))
        with patch.object(asyncio.get_running_loop(), "getaddrinfo") as dns, \
                patch.object(asyncio, "open_connection") as dial:
            dns.return_value = [(None, None, None, None, (addr, 443))
                                for addr in ("1.1.1.1", "10.0.0.1")]
            with self.assertRaises(ValueError):
                await web["connect"](b"CONNECT www.example.com:443 HTTP/1.1")
            dial.assert_not_called()

    async def test_dial_checked_ip_only(self):
        with patch.object(asyncio.get_running_loop(), "getaddrinfo") as dns, \
                patch.object(asyncio, "open_connection") as dial, \
                patch.dict(web["connect"].__globals__, public=lambda ip: ip == "1.1.1.1"):
            dns.return_value = [(None, None, None, None, ("1.1.1.1", 443))]
            await web["connect"](b"CONNECT www.example.com:443 HTTP/1.1")
            dns.assert_awaited_once_with("www.example.com.", 443, family=socket.AF_INET,
                                         type=socket.SOCK_STREAM)
            dial.assert_awaited_once_with("1.1.1.1", 443, family=socket.AF_INET)

    async def test_refuse_plaintext_and_oversize_frames(self):
        reader, writer = asyncio.StreamReader(), Mock(drain=AsyncMock())
        proxy = web["Bridge"](reader, writer, True)
        queue = asyncio.Queue()
        queue.put_nowait(b"GET / HTTP/1.1")
        await proxy.incoming(queue, writer)
        writer.write.assert_not_called()
        reader.feed_data(web["HEADER"].pack(1, web["OPEN"], web["CHUNK"] + 1))
        await asyncio.wait_for(proxy.run(), 1)
        self.assertFalse(proxy.streams)
        writer.close.assert_called_once()


if __name__ == "__main__":
    unittest.main()
