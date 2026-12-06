import socket
import struct
import subprocess
import sys
import unittest

from master_server import MAGIC, MAX_PACKET, Master


def status(ip=b"\xc0\xa8\x01\x0a", port=29199, host=b"Luxuria", map_name=b"blade"):
    return (MAGIC + b"\x5c" + ip + struct.pack("<H", port) + host + b"\0"
            + map_name + b"\0" + bytes((0, 16, 3, 2, 0)))


def query(cursor=0):
    return MAGIC + b"\x5e" + struct.pack("<h", cursor)


class MasterTests(unittest.TestCase):
    def setUp(self):
        self.now = 10
        self.master = Master(timeout=30, clock=lambda: self.now)
        self.sender = ("203.0.113.7", 12345)

    def test_observed_status_and_list_layout(self):
        self.master.handle(status(), self.sender)
        expected = (MAGIC + b"\x5f\x01\x00\x00Luxuria\0blade\0"
                    + bytes((3, 0, 16)) + socket.inet_aton(self.sender[0])
                    + struct.pack("<H", 29199) + b"\x02\x00\x01\x00")
        self.assertEqual(self.master.handle(query(), self.sender), expected)

    def test_refresh_removal_and_expiry(self):
        self.master.handle(status(), self.sender)
        self.now += 20
        self.master.handle(status(host=b"updated"), self.sender)
        self.now += 20
        self.assertIn(b"updated", self.master.handle(query(), self.sender))
        removal = MAGIC + b"\x5d" + b"\xc0\xa8\x01\x0a" + struct.pack("<H", 29199)
        self.master.handle(removal, ("203.0.113.8", 12345))
        self.assertEqual(len(self.master.entries), 1)
        self.master.handle(removal, self.sender)
        self.assertEqual(len(self.master.entries), 0)
        self.master.handle(status(), self.sender)
        self.now += 30
        self.assertEqual(self.master.handle(query(), self.sender), MAGIC + b"\x5f\0\0\0\0\0")

    def test_bad_packets_do_not_mutate(self):
        for packet in (b"", status()[:-1], status(host=b"x" * 64), status(port=0),
                       MAGIC + b"\x5d" + b"\0" * 7, query(-1)):
            self.assertIsNone(self.master.handle(packet, self.sender))
        self.assertFalse(self.master.entries)

    def test_pages_are_bounded(self):
        for port in range(1000, 1100):
            self.master.handle(status(port=port, host=b"x" * 63, map_name=b"y" * 63), self.sender)
        cursor = 0
        total = 0
        while True:
            response = self.master.handle(query(cursor), self.sender)
            self.assertLessEqual(len(response), MAX_PACKET)
            count = response[5]
            self.assertEqual(struct.unpack_from("<h", response, 6)[0], cursor)
            new_cursor = struct.unpack_from("<h", response, len(response) - 2)[0]
            self.assertEqual(new_cursor, cursor + count)
            total += count
            if not count:
                break
            cursor = new_cursor
        self.assertEqual(total, 100)

    def test_udp_process(self):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        process = subprocess.Popen(
            [sys.executable, "-u", "master_server.py", "--bind", "127.0.0.1",
             "--port", str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
        )
        try:
            self.assertIn(b"listening on", process.stderr.readline())
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
                client.settimeout(2)
                target = ("127.0.0.1", port)
                client.sendto(status(), target)
                client.sendto(query(), target)
                response, peer = client.recvfrom(2048)
                self.assertEqual(peer, target)
                self.assertEqual(response[5], 1)
                self.assertIn(b"Luxuria\0blade\0", response)
                client.sendto(MAGIC + b"\x5d" + b"\0" * 4
                              + struct.pack("<H", 29199), target)
                client.sendto(query(), target)
                response, _ = client.recvfrom(2048)
                self.assertEqual(response[5], 0)
        finally:
            process.terminate()
            process.wait(timeout=5)
            process.stderr.close()


if __name__ == "__main__":
    unittest.main()
