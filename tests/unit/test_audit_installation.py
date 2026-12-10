"""Synthetic regression checks; no original game data required."""
import hashlib
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[2] / "tools" / "audit_installation.py"
spec = importlib.util.spec_from_file_location("audit", SCRIPT)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class AuditTests(unittest.TestCase):
    def test_inventory_is_reproducible_and_preserves_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "DATA").mkdir()
            sample = root / "DATA" / "synthetic.PAC"
            sample.write_bytes(b"synthetic test data")
            before = sample.stat().st_mtime_ns
            report = audit.inventory(root)
            self.assertEqual(report, audit.inventory(root))
            self.assertEqual(report["file_count"], 1)
            self.assertEqual(report["extensions"], {".pac": 1})
            self.assertEqual(report["files"][0]["sha256"],
                             hashlib.sha256(sample.read_bytes()).hexdigest())
            self.assertEqual(sample.stat().st_mtime_ns, before)
            self.assertEqual(report["files"][0]["path"], "DATA/synthetic.PAC")

    def test_output_inside_source_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "report.json"
            result = subprocess.run([sys.executable, str(SCRIPT), directory, str(output)],
                                    capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
