import socket
import struct
import threading
import unittest

from master_server import MAGIC, Master
from query_master import parse_response, probe, query
from test_master_server import status


class QueryTests(unittest.TestCase):
    def test_captured_empty_response(self):
        self.assertEqual(parse_response(bytes.fromhex("ff ff ff ff 5f 00 00 00 00 00")),
                         (0, 0, []))

    def test_parses_inferred_populated_response(self):
        master = Master()
        master.handle(status(), ("127.0.0.1", 29199))
        cursor, next_cursor, entries = parse_response(master.list_response(0))
        self.assertEqual((cursor, next_cursor), (0, 1))
        entry = entries[0]
        self.assertEqual((entry.name, entry.map_name, entry.players, entry.maximum),
                         (b"Luxuria", b"blade", 0, 16))
        self.assertEqual((entry.ip, entry.port, entry.ignored, entry.field_e0, entry.field_e4),
                         ("127.0.0.1", 29199, 3, 2, 0))

    def test_malformed_responses(self):
        master = Master()
        master.handle(status(), ("127.0.0.1", 29199))
        packet = master.list_response(0)
        for bad in (packet[:-1], packet + b"\0", MAGIC + b"\x5f\xff\0\0\0\0",
                    MAGIC + b"\x5f\x80\0\0\0\0", b"bad"):
            with self.assertRaises(ValueError):
                parse_response(bad)

    def test_query_and_probe_udp(self):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as game, \
             socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as master_sock, \
             socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
            game.bind(("127.0.0.1", 0))
            master_sock.bind(("127.0.0.1", 0))
            game.settimeout(3)
            master_sock.settimeout(3)
            master = Master()
            master.handle(status(port=game.getsockname()[1]), ("127.0.0.1", 1))
            def serve():
                for _ in range(2):
                    data, peer = master_sock.recvfrom(1024)
                    master_sock.sendto(master.handle(data, peer), peer)
                data, peer = game.recvfrom(1024)
                game.sendto(data[:4] + b"\x61" + data[5:], peer)
            thread = threading.Thread(target=serve, daemon=True)
            thread.start()
            entries = query(client, master_sock.getsockname(), 1, 3)
            result = probe(client, entries, 1)
            thread.join(3)
            self.assertFalse(thread.is_alive())
            self.assertIn((game.getsockname(), struct.pack("<I", 0)), result)


if __name__ == "__main__":
    unittest.main()
