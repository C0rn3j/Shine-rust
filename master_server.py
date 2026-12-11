#!/usr/bin/env python
"""Experimental Hired Team: Trial Gold UDP master server; see docs/MASTER-SERVER.md."""

import argparse
import logging
import socket
import struct
import time
from dataclasses import dataclass

MAGIC = b"\xff" * 4
MAX_PACKET = 1200
MAX_ENTRIES = 1023  # Client allocates 1024 entries and checks capacity only before a packet.
MAX_STRING = 63  # Client copies strings into inferred 64-byte regions without a visible bound.


@dataclass(frozen=True)
class Entry:
    host: bytes
    map_name: bytes
    address: bytes
    port: int
    players: int
    maximum: int
    version: int
    field_e0: int
    field_e4: int
    updated: float

    def wire(self):
        return (self.host + b"\0" + self.map_name + b"\0"
                + bytes((self.version, self.players, self.maximum)) + self.address
                + struct.pack("<H", self.port) + bytes((self.field_e0, self.field_e4)))


def parse_string(data, offset):
    end = data.find(b"\0", offset, min(len(data), offset + MAX_STRING + 1))
    if end < 0:
        raise ValueError("missing or oversized string")
    return data[offset:end], end + 1


class Master:
    def __init__(self, timeout=300, max_entries=MAX_ENTRIES, clock=time.monotonic):
        if timeout <= 0 or not 1 <= max_entries <= MAX_ENTRIES:
            raise ValueError("invalid timeout or entry limit")
        self.timeout = timeout
        self.max_entries = max_entries
        self.clock = clock
        self.entries = {}

    def expire(self, now):
        for key, entry in list(self.entries.items()):
            if now - entry.updated >= self.timeout:
                del self.entries[key]
                logging.info("expired %s:%d", *key)

    def handle(self, packet, sender):
        now = self.clock()
        self.expire(now)
        if len(packet) < 5 or packet[:4] != MAGIC:
            return None
        kind = packet[4]
        ip = sender[0]
        if kind in (0x5c, 0x5d):
            if len(packet) < 11:
                return None
            port = struct.unpack_from("<H", packet, 9)[0]
            if not port:
                return None
            # The announced IPv4 may be private behind NAT. Trust the packet's
            # source IP, but retain the advertised game port, not the UDP source port.
            key = (ip, port)
            if kind == 0x5d:
                if len(packet) == 11 and self.entries.pop(key, None) is not None:
                    logging.info("removed %s:%d", *key)
                return None
            try:
                host, offset = parse_string(packet, 11)
                map_name, offset = parse_string(packet, offset)
                if len(packet) != offset + 5:
                    return None
                players, maximum, version, field_e0, field_e4 = packet[offset:]
                address = socket.inet_aton(ip)
            except (ValueError, OSError):
                return None
            if key not in self.entries and len(self.entries) >= self.max_entries:
                return None
            self.entries[key] = Entry(host, map_name, address, port, players,
                                      maximum, version, field_e0, field_e4, now)
            logging.info("registered/refreshed %s:%d name=%r map=%r", ip, port, host, map_name)
        elif kind == 0x5e and len(packet) == 7:
            cursor = struct.unpack_from("<h", packet, 5)[0]
            if cursor < 0:
                return None
            return self.list_response(cursor)
        return None

    def list_response(self, cursor):
        # Cursor-as-offset and terminal behavior are experimental: no original
        # master response has been captured. A request returns one bounded page.
        entries = sorted(self.entries.items())
        records = []
        size = 10  # sentinel, type, count, input cursor, next cursor
        for _, entry in entries[cursor:]:
            record = entry.wire()
            if len(records) == 127 or size + len(record) > MAX_PACKET:
                break
            records.append(record)
            size += len(record)
        next_cursor = cursor + len(records)
        return (MAGIC + b"\x5f" + bytes((len(records),)) + struct.pack("<h", cursor)
                + b"".join(records) + struct.pack("<h", next_cursor))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bind", default="0.0.0.0", help="IPv4 bind address")
    parser.add_argument("--port", type=int, default=29660)
    parser.add_argument("--timeout", type=float, default=300, help="registration expiry in seconds")
    parser.add_argument("--max-entries", type=int, default=MAX_ENTRIES)
    args = parser.parse_args()
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
    master = Master(args.timeout, args.max_entries)
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.bind((args.bind, args.port))
        sock.settimeout(1)
        logging.info("listening on %s:%d/udp", *sock.getsockname())
        while True:
            try:
                data, peer = sock.recvfrom(65535)
                reply = master.handle(data, peer)
                if reply is not None:
                    sock.sendto(reply, peer)
            except socket.timeout:
                master.expire(master.clock())
            except OSError:
                logging.exception("UDP socket error")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
