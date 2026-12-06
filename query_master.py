#!/usr/bin/env python
"""Query an HTT master list and optionally probe the listed game servers."""

import argparse
import socket
import struct
import sys
import time
from dataclasses import dataclass

MAGIC = b"\xff" * 4


@dataclass(frozen=True)
class ListedServer:
    name: bytes
    map_name: bytes
    ignored: int
    players: int
    maximum: int
    ip: str
    port: int
    field_e0: int
    field_e4: int


def parse_response(packet):
    """Parse the original client's observed read order, rejecting truncation."""
    if len(packet) < 10 or packet[:5] != MAGIC + b"\x5f":
        raise ValueError("not a complete 0x5f response")
    count = packet[5]
    if count == 255:
        raise ValueError("master returned error count 0xff")
    if count >= 128:
        raise ValueError(f"invalid signed entry count 0x{count:02x}")
    cursor = struct.unpack_from("<h", packet, 6)[0]
    offset = 8
    entries = []

    def string():
        nonlocal offset
        end = packet.find(b"\0", offset)
        if end < 0 or end - offset > 63:
            raise ValueError("unterminated or oversized list string")
        value = packet[offset:end]
        offset = end + 1
        return value

    for _ in range(count):
        name, map_name = string(), string()
        if len(packet) - offset < 13:  # 11-byte record suffix plus final cursor
            raise ValueError("truncated list record")
        ignored, players, maximum = packet[offset:offset + 3]
        ip = socket.inet_ntoa(packet[offset + 3:offset + 7])
        port = struct.unpack_from("<H", packet, offset + 7)[0]
        field_e0, field_e4 = packet[offset + 9:offset + 11]
        entries.append(ListedServer(name, map_name, ignored, players, maximum,
                                    ip, port, field_e0, field_e4))
        offset += 11
    if len(packet) != offset + 2:
        raise ValueError("truncated response or unexpected trailing bytes")
    return cursor, struct.unpack_from("<h", packet, offset)[0], entries


def query(sock, master, timeout, max_pages, raw=False):
    cursor = 0
    entries = []
    for _ in range(max_pages):
        request = MAGIC + b"\x5e" + struct.pack("<h", cursor)
        if raw:
            print(f"send {master[0]}:{master[1]}: {request.hex(' ')}")
        sock.sendto(request, master)
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(f"no response for cursor {cursor}")
            sock.settimeout(remaining)
            try:
                data, peer = sock.recvfrom(65535)
            except socket.timeout as exc:
                raise TimeoutError(f"no response for cursor {cursor}") from exc
            if peer != master:
                continue
            if raw:
                print(f"recv {peer[0]}:{peer[1]}: {data.hex(' ')}")
            page_cursor, next_cursor, page = parse_response(data)
            if page_cursor != cursor:
                raise ValueError(f"response cursor {page_cursor} differs from request {cursor}")
            break
        print(f"page: cursor={page_cursor} count={len(page)} next={next_cursor}")
        entries.extend(page)
        if not page:
            return entries
        if next_cursor <= cursor or next_cursor > 32767:
            print("Stopped: cursor did not advance; pagination semantics are unverified.", file=sys.stderr)
            return entries
        cursor = next_cursor
    print("Stopped at page limit; list may be incomplete.", file=sys.stderr)
    return entries


def probe(sock, entries, timeout, raw=False):
    # 0x60 carries four opaque bytes; game server echoes them with type 0x61.
    pending = {}
    for index, entry in enumerate(entries):
        address = (entry.ip, entry.port)
        token = struct.pack("<I", index)
        packet = MAGIC + b"\x60" + token
        try:
            sock.sendto(packet, address)
        except OSError as exc:
            print(f"probe {entry.ip}:{entry.port}: send failed: {exc}")
            continue
        pending[(address, token)] = time.monotonic()
        if raw:
            print(f"send {entry.ip}:{entry.port}: {packet.hex(' ')}")
    deadline = time.monotonic() + timeout
    results = {}
    while pending:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            break
        sock.settimeout(remaining)
        try:
            data, peer = sock.recvfrom(65535)
        except socket.timeout:
            break
        if raw:
            print(f"recv {peer[0]}:{peer[1]}: {data.hex(' ')}")
        if len(data) != 9 or data[:5] != MAGIC + b"\x61":
            continue
        key = (peer, data[5:])
        if key in pending:
            results[key] = (time.monotonic() - pending.pop(key)) * 1000
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", nargs="?", default="htt.rys.rs")
    parser.add_argument("--port", type=int, default=29660)
    parser.add_argument("--bind", default="0.0.0.0")
    parser.add_argument("--source-port", type=int, default=0, help="UDP source port (default: OS assigned)")
    parser.add_argument("--timeout", type=float, default=2.0)
    parser.add_argument("--max-pages", type=int, default=16)
    parser.add_argument("--no-probe", action="store_true")
    parser.add_argument("--raw", action="store_true", help="show UDP payloads in hex")
    args = parser.parse_args()
    if args.timeout <= 0 or args.max_pages < 1:
        parser.error("timeout and max-pages must be positive")
    master = (socket.gethostbyname(args.host), args.port)
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.bind((args.bind, args.source_port))
        print(f"master={args.host} ({master[0]}:{master[1]}) local={sock.getsockname()}")
        entries = query(sock, master, args.timeout, args.max_pages, args.raw)
        results = {} if args.no_probe else probe(sock, entries, args.timeout, args.raw)
        print(f"listed servers: {len(entries)}")
        for index, entry in enumerate(entries):
            elapsed = results.get(((entry.ip, entry.port), struct.pack("<I", index)))
            ping = "not probed" if args.no_probe else ("timeout" if elapsed is None else f"{elapsed:.1f} ms")
            print(f"[{index + 1}] {entry.ip}:{entry.port} name={entry.name!r} map={entry.map_name!r}"
                  f" players={entry.players}/{entry.maximum} probe={ping}"
                  f" ignored={entry.ignored} field_e0={entry.field_e0} field_e4={entry.field_e4}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, TimeoutError) as error:
        print(f"query failed: {error}", file=sys.stderr)
        sys.exit(1)
