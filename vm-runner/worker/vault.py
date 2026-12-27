#!/usr/bin/python3 -I
"""One-shot guest client and isolated credential process. Never execute user code here."""
import base64
import http.client
import json
import os
import re
import resource
import secrets
import select
import signal
import socket
import ssl
import sys
import threading
from urllib.parse import unquote, urlsplit

CA = "/etc/ssl/certs/ca-certificates.crt"
LIMIT = 32768
FAILED = b'{"error":"Vault call failed or result withheld. Check access and TLS. Check writes before retrying."}'


def client(handle, sql=None):
    if not re.fullmatch(r"boots:[0-9a-f]{32}:[0-9a-f]{32}", handle):
        raise ValueError()
    _, address, token = handle.split(":")
    with socket.socket(socket.AF_UNIX) as channel:
        channel.settimeout(11)
        channel.connect("\0boots-" + address)
        channel.sendall(json.dumps([token, sql]).encode() + b"\n")
        reply = channel.makefile("rb").read(LIMIT + 1)
        if not reply or len(reply) > LIMIT:
            raise ValueError()
        print(reply.decode())
        return int(reply == FAILED)


def relay(sock):
    # stdin/stdout are the only transport to the paired helper. Both clients
    # authenticate the remote service inside this process, across the relay.
    def receive():
        try:
            while chunk := os.read(0, 16384):
                sock.sendall(chunk)
        finally:
            sock.shutdown(socket.SHUT_WR)

    threading.Thread(target=receive, daemon=True).start()
    while data := sock.recv(16384):
        while data:
            data = data[os.write(1, data):]


def postgres(url, sql, sensitive):
    import psycopg2
    user, password, database = (unquote(v, errors="strict") for v in
                                (url.username, url.password, url.path[1:]))
    sensitive.update((url.password, password))
    if (not sql or not user or not password or not database or "=" in database
            or "://" in database or any("\0" in s for s in (user, password, database, sql))):
        raise ValueError()
    # libpq needs a TCP socket. Bind first and keep the listener for only one
    # connection. hostaddr is loopback, host remains the verified TLS identity.
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        port = listener.getsockname()[1]

        def accept():
            sock, _ = listener.accept()
            listener.close()
            with sock:
                relay(sock)

        threading.Thread(target=accept, daemon=True).start()
        db = psycopg2.connect(host=url.hostname, hostaddr="127.0.0.1", port=port,
                               dbname=database, user=user, password=password, connect_timeout=5,
                               sslmode="verify-full", sslrootcert=CA, gssencmode="disable",
                               options="-c statement_timeout=7000 -c lock_timeout=3000")
        try:
            db.autocommit = True
            with db.cursor() as cur:
                cur.execute(sql)
                result = {"status": cur.statusmessage}
                if cur.description:
                    result.update(columns=[col.name for col in cur.description],
                                  rows=cur.fetchmany(100), truncated=cur.rowcount > 100)
                return result
        finally:
            db.close()


def https(url, item, sensitive):
    value = item["value"]
    field = "Authorization"
    if item["auth"] == "basic":
        value = base64.b64encode((item["username"] + ":" + value).encode()).decode()
        sensitive.add(value)
        value = "Basic " + value
    elif item["auth"] == "bearer":
        value = "Bearer " + value
    elif item["auth"] == "api_key":
        field = "X-API-Key"
    else:
        raise ValueError()
    context = ssl.create_default_context(cafile=CA)
    conn = http.client.HTTPSConnection(url.hostname, context=context)
    local, remote = socket.socketpair()
    threading.Thread(target=relay, args=(remote,), daemon=True).start()
    try:
        conn.sock = context.wrap_socket(local, server_hostname=url.hostname)
        path = (url.path or "/") + ("?" + url.query if url.query else "")
        conn.request("GET", path, headers={field: value, "Accept": "application/json"})
        response = conn.getresponse()
        data = response.read(LIMIT + 1)
        if not 200 <= response.status < 300 or len(data) > LIMIT:
            raise ValueError()
        return json.loads(data)
    finally:
        conn.close()


def checked(result, sensitive):
    # Inspect decoded strings as well as serialized output, including keys
    # and escaped characters. Never send partial data on rejection.
    pending = [result]
    while pending:
        obj = pending.pop()
        if isinstance(obj, dict):
            pending.extend(obj.keys())
            pending.extend(obj.values())
        elif isinstance(obj, (tuple, list)):
            pending.extend(obj)
        elif any(s in str(obj) for s in sensitive):
            raise ValueError()
    text = json.dumps(result, default=str, ensure_ascii=False, allow_nan=False)
    if len(text.encode()) > LIMIT or any(s in text for s in sensitive):
        raise ValueError()
    return text.encode()


def serve():
    if os.getuid() != 10002:
        raise PermissionError()
    signal.alarm(16)
    resource.setrlimit(resource.RLIMIT_AS, (256 << 20, 256 << 20))
    item = json.loads(sys.stdin.buffer.readline(65536))
    address, token = secrets.token_hex(16), secrets.token_hex(16)
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind("\0boots-" + address)
        listener.listen(1)
        print(f"boots:{address}:{token}", flush=True)
        if 0 in select.select([listener, 0], [], [])[0]:
            return  # job ended without using the variable
        channel, _ = listener.accept()
    with channel:
        reply = FAILED
        try:
            supplied, sql = json.loads(channel.makefile("rb").readline(32768))
            if not secrets.compare_digest(supplied, token):
                raise ValueError()
            sensitive = {item["value"]}
            if item["endpoint"]:
                if sql is not None:
                    raise ValueError()
                result = https(urlsplit(item["endpoint"]), item, sensitive)
            else:
                result = postgres(urlsplit(item["value"]), sql, sensitive)
            reply = checked(result, sensitive)
        except Exception:
            # Driver errors, notices and server response bodies may contain credentials.
            pass
        channel.sendall(reply)


if __name__ == "__main__":
    if sys.argv[1:] == ["--serve"]:
        serve()
    else:
        try:
            sys.exit(client(*sys.argv[1:]))
        except (ValueError, TypeError, OSError):
            sys.exit("Use boots-vault with a fresh protected variable and SQL for PostgreSQL.")
