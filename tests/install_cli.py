import runpy
import tempfile
import unittest
from pathlib import Path

install = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/install-cli.py"))["install"]


class InstallTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.dest = self.root / "bin"
        self.dest.mkdir(mode=0o700)
        for name in ("bestow",):
            (self.root / name).write_text(name)

    def test_single_executable(self):
        install(self.root, self.dest)
        for name in ("bestow",):
            self.assertEqual((self.dest / name).read_text(), name)
            self.assertEqual((self.dest / name).stat().st_mode & 0o777, 0o700)

    def test_existing(self):
        path = self.dest / "bestow"
        path.write_text("prior")
        with self.assertRaises(SystemExit):
            install(self.root, self.dest)
        self.assertEqual(list(self.dest.iterdir()), [path])
        self.assertEqual(path.read_text(), "prior")

    def test_dangling_link(self):
        (self.dest / "bestow").symlink_to(self.root / "missing")
        with self.assertRaises(SystemExit):
            install(self.root, self.dest)
        self.assertFalse((self.root / "missing").exists())

    def test_incomplete(self):
        (self.root / "bestow").unlink()
        with self.assertRaises(SystemExit):
            install(self.root, self.dest)
        self.assertEqual(list(self.dest.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
