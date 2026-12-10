import hashlib
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("restore", Path(__file__).resolve().parents[2] / "scripts/restore_maintenance_copy.py")
restore = importlib.util.module_from_spec(spec)
spec.loader.exec_module(restore)


class MaintenanceRestoreTests(unittest.TestCase):
    def fixture(self, root):
        folder = root / "out" / "sample"
        folder.mkdir(parents=True)
        canonical = folder / "seed.sav"
        canonical.write_bytes(b"independent own test data")
        return canonical, dict(category="C", path="out/sample/TARanking.sav", canonical="out/sample/seed.sav", bytes=canonical.stat().st_size, sha256=hashlib.sha256(canonical.read_bytes()).hexdigest())

    @unittest.skipUnless(os.name == "nt", "Windows no-replace rename contract")
    def test_restoration_is_independent_and_idempotent(self):
        with tempfile.TemporaryDirectory() as td:
            root=Path(td); canonical, entry=self.fixture(root)
            self.assertTrue(restore.restore_copy(root,entry))
            copy=root/entry["path"]
            self.assertFalse(restore.restore_copy(root,entry))
            self.assertEqual(copy.stat().st_nlink,1)
            copy.write_bytes(b"modified by independent test")
            self.assertEqual(canonical.read_bytes(),b"independent own test data")
            with self.assertRaises(FileExistsError):restore.restore_copy(root,entry)
            self.assertEqual(copy.read_bytes(),b"modified by independent test")

    def test_corruption_and_protected_paths_are_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            root=Path(td); canonical, entry=self.fixture(root)
            for path in ["out/../Cargo.toml", "Cargo.toml", str(root/"external.sav")]:
                bad=dict(entry,path=path)
                with self.assertRaises(ValueError):restore.restore_copy(root,bad)
            canonical.write_bytes(b"changed seed")
            with self.assertRaises(ValueError):restore.restore_copy(root,entry)
            self.assertFalse((root/entry["path"]).exists())

    def test_symlink_ancestor_is_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            root=Path(td); canonical, entry=self.fixture(root)
            link=root/"out"/"linked"
            try:link.symlink_to(canonical.parent,target_is_directory=True)
            except OSError:self.skipTest("Symlinks unavailable")
            with self.assertRaises(ValueError):restore.restore_copy(root,dict(entry,path="out/linked/TARanking.sav"))


if __name__ == "__main__":unittest.main()
