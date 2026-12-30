#!/usr/bin/env python3
"""Log all traffic sent to ports 80 and 443. Answers every request with an empty 200."""

import argparse
import datetime
import os
import re
import socket
import ssl
import subprocess
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LOG_DIR = ROOT / "logs"
CERT = LOG_DIR / "cert.pem"
KEY = LOG_DIR / "key.pem"
RESPONSE = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"

lock = threading.Lock()


def log(message, data=None):
    stamp = datetime.datetime.now().isoformat(timespec="milliseconds")
    text = f"{stamp} {message}\n"
    if data is not None:
        try:
            body = data.decode()
            if any(not c.isprintable() and c not in "\r\n\t" for c in body):
                body = repr(data)
        except UnicodeDecodeError:
            body = repr(data)
        text += body.rstrip("\n") + "\n"
    with lock:
        print(text, end="", flush=True)
        with open(LOG_DIR / "traffic.log", "a") as f:
            f.write(text)


def request_complete(buf):
    head, sep, body = buf.partition(b"\r\n\r\n")
    if not sep:
        return False
    if re.search(rb"(?i)\r\ntransfer-encoding:.*chunked", head):
        return body.endswith(b"0\r\n\r\n")
    length = re.search(rb"(?i)\r\ncontent-length:\s*(\d+)", head)
    return len(body) >= (int(length[1]) if length else 0)


def handle(conn, peer, port, context):
    tag = f"[{peer[0]}:{peer[1]} -> {port}]"
    log(f"{tag} connected")
    try:
        conn.settimeout(15)
        # 0x16 is the first byte of a TLS handshake
        if conn.recv(1, socket.MSG_PEEK) == b"\x16":
            conn = context.wrap_socket(conn, server_side=True)
            log(f"{tag} TLS established ({conn.version()})")
        buf = b""
        while chunk := conn.recv(65536):
            log(f"{tag} received {len(chunk)} bytes", chunk)
            buf += chunk
            if b"\r\n\r\n" in buf and b"100-continue" in buf.lower() and buf.endswith(b"\r\n\r\n"):
                conn.sendall(b"HTTP/1.1 100 Continue\r\n\r\n")
            if request_complete(buf):
                conn.sendall(RESPONSE)
                log(f"{tag} replied 200")
                break
    except (OSError, ssl.SSLError) as e:
        log(f"{tag} error: {e}")
    finally:
        conn.close()
        log(f"{tag} closed")


def serve(server, port, context):
    while True:
        conn, peer = server.accept()
        threading.Thread(target=handle, args=(conn, peer, port, context), daemon=True).start()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ports", nargs="*", type=int, default=[80, 443])
    args = parser.parse_args()

    LOG_DIR.mkdir(exist_ok=True)
    if not (CERT.exists() and KEY.exists()):
        subprocess.run(
            ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30",
             "-keyout", KEY, "-out", CERT, "-subj", "/CN=mysmobot.com",
             "-addext", "subjectAltName=DNS:mysmobot.com,DNS:www.mysmobot.com"],
            check=True, capture_output=True,
        )
        os.chmod(KEY, 0o600)

    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(CERT, KEY)
    context.sni_callback = lambda sock, name, ctx: log(f"TLS client asked for host: {name}")

    for port in args.ports:
        server = socket.create_server(("0.0.0.0", port))
        threading.Thread(target=serve, args=(server, port, context), daemon=True).start()
        log(f"listening on 0.0.0.0:{port}")

    try:
        threading.Event().wait()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
