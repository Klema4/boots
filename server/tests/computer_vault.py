"""Offline checks for destination binding, fail-closed delivery and reflected values."""
import asyncio
from pathlib import Path
import runpy
import unittest
from unittest.mock import AsyncMock, Mock, patch

ROOT = Path(__file__).resolve().parents[2]
service = runpy.run_path(str(ROOT / "scripts/boots-computer.py"))
guest = runpy.run_path(str(ROOT / "vm-runner/worker/vault.py"))


class ComputerVault(unittest.IsolatedAsyncioTestCase):
    async def test_protocol_and_port(self):
        target = service["vault_target"]
        pg = dict(name="DATABASE_URL", endpoint="", value="postgres://u:p@db.example.org:6543/db")
        self.assertEqual(target(pg), ("db.example.org", 6543))
        self.assertEqual(target(dict(pg, endpoint="https://api.example.org/report")), ("api.example.org", 443))
        for value in ("postgres://a:b@host.example:80/data", "postgres://u:p@db.example.org/db?sslmode=disable",
                      "postgres://u:p@db.example.org/db?hostaddr=127.0.0.1", "http://u:p@db.example.org/db"):
            with self.assertRaises(ValueError):
                target(dict(pg, value=value))
        for endpoint in ("https://user:pwd@api.example.org", "http://api.example.org", "https://api.example.org:5432"):
            with self.assertRaises(ValueError):
                target(dict(pg, endpoint=endpoint))

    async def test_no_fallback_to_unprotected_shell(self):
        pool = Mock(live={"guest": ("cid", 0)}, act=AsyncMock())
        job = dict(generation="abc", job="def", workspace="guest", command="true",
                   vault=dict(name="DATABASE_URL", endpoint="", value="postgres://a:b@127.0.0.1/db"))
        with patch.object(asyncio, "create_subprocess_exec") as spawn:
            reply = await service["terminal"](pool, job)
            self.assertIsNone(reply["exit"])
            pool.act.assert_not_called()
            spawn.assert_not_called()
            self.assertNotIn("postgres", str(reply))

    async def test_reject_reflection_before_serializing_or_truncating(self):
        check = guest["checked"]
        sensitive = {"example-password", 'special"chars'}
        for result in [{"example-password": 2}, {"items": [['special"chars']]},
                       "a" * 32769, "a" * 8190 + "example-password"]:
            with self.assertRaises(ValueError):
                check(result, sensitive)
        self.assertEqual(check([42], sensitive), b"[42]")


if __name__ == "__main__":
    unittest.main()
