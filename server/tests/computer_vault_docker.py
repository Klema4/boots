"""Opt-in Linux integration test. Pass a built worker image tag as argv[1].
Uses Docker, openssl and a disposable postgres:16-bookworm with no published ports.
Only this test redirects checked destinations to local fixtures.
"""
import asyncio
import json
from pathlib import Path
import runpy
import secrets
import ssl
import subprocess
import sys
import tempfile
from unittest.mock import patch
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[2]
service = runpy.run_path(str(ROOT / "scripts/boots-computer.py"))
import worker

worker.IMAGE = sys.argv[1]
password = secrets.token_hex(16) + "@/!"
dsn = "postgresql://postgres:" + quote(password, safe="") + "@db.example.org/postgres?sslmode=require"
api_key = secrets.token_hex(20)


def docker(*args):
    return subprocess.check_output([*worker.DOCKER, *args], text=True).strip()


async def test(root, pg):
    pool = worker.Pool(worker.validate(json.loads((Path(worker.__file__).parent / "policy.json").read_text())), root, False)
    await pool.setup()
    pool.security.extend(["-v", f"{root}/cert.pem:/etc/ssl/certs/ca-certificates.crt:ro"])
    workspace = "a" * 48
    address = docker("inspect", "-f", "{{.NetworkSettings.IPAddress}}", pg)
    assert address

    async def api(reader, writer):
        request = await reader.readuntil(b"\r\n\r\n")
        assert b"GET /reports HTTP/1.1" in request
        assert b"Authorization: Bearer " + api_key.encode() in request
        writer.write(b'HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{"reports":42}')
        await writer.drain()
        writer.close()

    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(root / "cert.pem", root / "key.pem")
    https = await asyncio.start_server(api, "127.0.0.1", 0, ssl=ctx)
    original = asyncio.open_connection

    async def dial(host, port, **kwargs):
        if port == 443:
            return await original("127.0.0.1", https.sockets[0].getsockname()[1])
        return await original(host, port, **kwargs)

    async def resolve(name, port):
        assert name in ("db.example.org", "wrong.example.org")
        return address

    async def shell(command, item=None):
        job = dict(workspace=workspace, command=command, job="test", generation="test")
        if item:
            job["vault"] = item
        with patch.dict(service["protected_env"].__wrapped__.__globals__, resolve_public=resolve), \
                patch.object(asyncio, "open_connection", dial):
            result = await service["terminal"](pool, job)
        for word in (password, quote(password, safe=""), api_key, "db.example.org"):
            assert word not in str(result) and word.encode() not in (root / (workspace + ".tar")).read_bytes()
        return result

    try:
        await pool.wake(workspace)
        pg_item = dict(name="DATABASE_URL", endpoint="", value=dsn)
        sql = 'boots-vault "$DATABASE_URL" '
        read = await shell(sql + "'SELECT 42 AS answer'", pg_item)
        assert read["exit"] == 0 and json.loads(read["output"])["rows"] == [[42]], read
        write = await shell(sql + "'CREATE TABLE vault_test (value int)'", pg_item)
        assert write["exit"] == 0, write
        write = await shell(sql + "'INSERT INTO vault_test VALUES (7) RETURNING value'", pg_item)
        assert json.loads(write["output"])["rows"] == [[7]], write
        denied = await shell(sql + "'SELECT 1'", dict(pg_item, value=dsn.replace("db.", "wrong.")))
        assert denied["exit"] == 1 and "failed" in denied["output"], denied
        inspect = await shell('env; cat /proc/[0-9]*/cmdline 2>/dev/null | tr "\\000" " "', pg_item)
        assert "DATABASE_URL=boots:" in inspect["output"]
        assert (await shell('test -z "$DATABASE_URL"'))["exit"] == 0
        reuse = await shell(sql + "'SELECT 1' && " + sql + "'SELECT 2'", pg_item)
        assert reuse["exit"] == 1 and "SELECT 1" in reuse["output"], reuse
        api_result = await shell('boots-vault "$REPORTS_TOKEN"', dict(name="REPORTS_TOKEN",
                                endpoint="https://db.example.org/reports", auth="bearer", value=api_key))
        assert api_result["exit"] == 0 and json.loads(api_result["output"]) == {"reports": 42}, api_result
        print("PASS Docker: PostgreSQL TLS, read, write, wrong hostname, env isolation, one-shot use and HTTPS")
    finally:
        https.close()
        await pool.stop(workspace)


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=db.example.org", "-addext", "subjectAltName=DNS:db.example.org",
                    "-keyout", "key.pem", "-out", "cert.pem"], cwd=root, check=True, stderr=subprocess.DEVNULL)
    pg = docker("run", "-d", "--rm", "--tmpfs", "/var/lib/postgresql/data",
                "-v", f"{root}:/fixture:ro", "-e", "POSTGRES_PASSWORD=" + password,
                "postgres:16-bookworm", "bash", "-ec",
                "cp /fixture/*.pem /tmp/; chmod 600 /tmp/key.pem; chown postgres /tmp/*.pem; "
                "exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/cert.pem -c ssl_key_file=/tmp/key.pem")
    try:
        docker("exec", pg, "bash", "-c", "for i in {1..50}; do pg_isready -h 127.0.0.1 && exit; sleep .2; done; exit 1")
        asyncio.run(test(root, pg))
    finally:
        docker("rm", "-f", pg)
