import hashlib
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "compact_evidence", Path(__file__).resolve().parents[2] / "scripts/compact_evidence.py")
compact = importlib.util.module_from_spec(spec)
spec.loader.exec_module(compact)


class EvidenceCompressionTests(unittest.TestCase):
    def test_rejects_protected_paths_and_parent_traversal(self):
        root = Path(tempfile.gettempdir()).resolve()
        for relative in ["../out/file", "docs/checkpoint.md", str(root / "external.bin")]:
            with self.assertRaises(ValueError):
                compact.checked_path(root, relative)

    @unittest.skipUnless(os.name == "nt", "Windows NTFS compression")
    def test_compression_retains_hash_paths_and_independent_mutability(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            folder = root / "out" / "maintenance" / "fixture"
            folder.mkdir(parents=True)
            target = folder / "sample.bin"
            original = (b"own test evidence\0" * 32768)
            target.write_bytes(original)
            expected = hashlib.sha256(original).hexdigest()
            plan = folder / "plan.json"
            plan.write_text(json.dumps(dict(root=str(root), items=[dict(
                path=target.relative_to(root).as_posix(), bytes=len(original),
                sha256=expected, action="ntfs_compress", category="A")],
                inherit_directories=[folder.relative_to(root).as_posix()])))
            compact.apply_plan(root, plan)
            self.assertEqual(compact.digest(target), expected)
            self.assertEqual(target.stat().st_nlink, 1)
            self.assertLess(compact.Ntfs().disk_bytes(target), len(original))
            copy = folder / "independent.bin"
            copy.write_bytes(target.read_bytes())
            self.assertTrue(copy.stat().st_file_attributes & 0x800)
            copy.write_bytes(b"changed independent test")
            self.assertEqual(compact.digest(target), expected)
            self.assertTrue(plan.with_suffix(".compression.jsonl").is_file())
            with self.assertRaises(FileExistsError):
                compact.apply_plan(root, plan)

    @unittest.skipUnless(os.name == "nt", "Windows NTFS compression")
    def test_changed_content_is_not_compressed(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            folder = root / "out" / "maintenance"
            folder.mkdir(parents=True)
            target = folder / "sample.bin"
            target.write_bytes(b"new evidence")
            plan = folder / "plan.json"
            plan.write_text(json.dumps(dict(root=str(root), items=[dict(
                path=target.relative_to(root).as_posix(), bytes=target.stat().st_size,
                sha256="0" * 64, action="ntfs_compress", category="A")])))
            with self.assertRaises(ValueError):
                compact.apply_plan(root, plan)
            self.assertEqual(target.read_bytes(), b"new evidence")

    @unittest.skipUnless(os.name == "nt", "Windows NTFS compression")
    def test_linked_saves_and_unlisted_immutable_aliases_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            folder = root / "out" / "maintenance"
            folder.mkdir(parents=True)
            for suffix in (".sav", ".pdb"):
                target = folder / ("source" + suffix)
                alias = folder / ("alias" + suffix)
                target.write_bytes(b"own evidence\0" * 16384)
                os.link(target, alias)
                row = dict(path=target.relative_to(root).as_posix(), bytes=target.stat().st_size,
                           sha256=compact.digest(target), action="ntfs_compress", category="A")
                plan = folder / ("plan" + suffix + ".json")
                plan.write_text(json.dumps(dict(root=str(root), items=[row])))
                with self.assertRaises(ValueError):
                    compact.apply_plan(root, plan)
                if suffix == ".pdb":
                    accepted = folder / "reviewed-alias-plan.json"
                    row["existing_immutable_aliases"] = [p.relative_to(root).as_posix() for p in (target, alias)]
                    accepted.write_text(json.dumps(dict(root=str(root), items=[row])))
                    compact.apply_plan(root, accepted)
                    self.assertEqual(compact.digest(alias), row["sha256"])
                    self.assertTrue(target.samefile(alias))


if __name__ == "__main__":
    unittest.main()
