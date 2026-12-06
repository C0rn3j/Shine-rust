import signal
import socket
import subprocess
import sys
import unittest

from register_test_game import build_packets


class RegisterTests(unittest.TestCase):
    def test_capture_packet(self):
        status, shutdown = build_packets("192.168.100.5", 29199, b"Legion", b"halls",
                                         1, 16, 3, 2, 0)
        self.assertEqual(status, bytes.fromhex(
            "ff ff ff ff 5c c0 a8 64 05 0f 72 4c 65 67 69 6f 6e 00 "
            "68 61 6c 6c 73 00 01 10 03 02 00"))
        self.assertEqual(shutdown, bytes.fromhex("ff ff ff ff 5d c0 a8 64 05 0f 72"))

    def test_invalid_inputs(self):
        for port, name in ((0, b"test"), (65536, b"test"), (29199, b"x" * 64),
                           (29199, b"bad\0name")):
            with self.assertRaises(ValueError):
                build_packets("127.0.0.1", port, name, b"map", 0, 16, 3, 2, 0)

    def test_process_sends_status_and_shutdown(self):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as receiver:
            receiver.bind(("127.0.0.1", 0))
            receiver.settimeout(3)
            process = subprocess.Popen(
                [sys.executable, "-u", "register_test_game.py", "127.0.0.1",
                 "--master-port", str(receiver.getsockname()[1]), "--interval", "60"],
                stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
            )
            try:
                status, peer = receiver.recvfrom(1024)
                self.assertEqual(status[:5], b"\xff\xff\xff\xff\x5c")
                process.send_signal(signal.SIGINT)
                shutdown, shutdown_peer = receiver.recvfrom(1024)
                self.assertEqual(shutdown_peer, peer)
                self.assertEqual(shutdown, status[:4] + b"\x5d" + status[5:11])
                self.assertEqual(process.wait(timeout=3), 0)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
                process.stderr.close()


if __name__ == "__main__":
    unittest.main()
