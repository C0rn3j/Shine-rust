#!/usr/bin/env python3
"""Advertise a test game to an HTT master until interrupted."""

import argparse
import ipaddress
import socket
import struct
import sys
import time

MAGIC = b"\xff" * 4


def build_packets(address, port, name, map_name, players, maximum, version, field_e0, field_e4):
    ip = ipaddress.IPv4Address(address).packed
    if not 1 <= port <= 65535:
        raise ValueError("game port must be between 1 and 65535")
    for label, value in (("name", name), ("map", map_name)):
        if not value or len(value) > 63 or b"\0" in value:
            raise ValueError(f"{label} must contain 1–63 bytes and no NUL")
    if any(not 0 <= value <= 255 for value in (players, maximum, version, field_e0, field_e4)):
        raise ValueError("status fields must be between 0 and 255")
    endpoint = ip + struct.pack("<H", port)
    status = (MAGIC + b"\x5c" + endpoint + name + b"\0" + map_name + b"\0"
              + bytes((players, maximum, version, field_e0, field_e4)))
    return status, MAGIC + b"\x5d" + endpoint


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("master", nargs="?", default="htt.rys.rs")
    parser.add_argument("--master-port", type=int, default=29660)
    parser.add_argument("--game-port", type=int, default=29199)
    parser.add_argument("--bind", default="0.0.0.0")
    parser.add_argument("--source-port", type=int, default=0,
                        help="local UDP source port (default: OS assigned)")
    parser.add_argument("--advertised-ip", help="IPv4 payload value (default: local route address)")
    parser.add_argument("--name", default="Python test server")
    parser.add_argument("--map", default="blade", dest="map_name")
    parser.add_argument("--players", type=int, default=0)
    parser.add_argument("--max-players", type=int, default=16)
    parser.add_argument("--version", type=int, default=3)
    parser.add_argument("--field-e0", type=int, default=2)
    parser.add_argument("--field-e4", type=int, default=0)
    parser.add_argument("--interval", type=float, default=20,
                        help="refresh interval in seconds (default: 20)")
    args = parser.parse_args()
    if not 0 < args.interval < float("inf"):
        parser.error("interval must be positive and finite")
    master = (socket.gethostbyname(args.master), args.master_port)
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.bind((args.bind, args.source_port))
        sock.connect(master)
        address = args.advertised_ip or sock.getsockname()[0]
        status, shutdown = build_packets(address, args.game_port, args.name.encode("utf-8"),
                                         args.map_name.encode("utf-8"), args.players,
                                         args.max_players, args.version, args.field_e0, args.field_e4)
        print(f"master={args.master} ({master[0]}:{master[1]}) source={sock.getsockname()} "
              f"advertised={address}:{args.game_port}", flush=True)
        print("Test listing only; no playable game server is running. Ctrl-C to delist.", flush=True)
        sent = False
        try:
            while True:
                sock.send(status)
                sent = True
                print(f"sent status: {status.hex(' ')}", flush=True)
                time.sleep(args.interval)
        finally:
            if sent:
                try:
                    sock.send(shutdown)
                    print(f"sent shutdown: {shutdown.hex(' ')}", flush=True)
                except OSError as error:
                    print(f"could not send shutdown: {error}", file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
    except (OSError, ValueError, UnicodeError) as error:
        print(f"registration failed: {error}", file=sys.stderr)
        sys.exit(1)
