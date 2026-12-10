import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('seed_storage', Path(__file__).resolve().parents[2] / 'scripts/seed_storage.py')
storage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(storage)


class RankingRetentionTests(unittest.TestCase):
    def test_identical_copy_removed_changed_variant_and_seed_preserved(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td); scope = root / 'output'; scope.mkdir()
            seed = root / 'seed.sav'; seed.write_bytes(b'own seed')
            copies = []
            for i, data in enumerate([b'own seed', b'changed result']):
                folder = scope / f'configuration-{i}'; folder.mkdir()
                p = folder / 'TARanking.sav'; p.write_bytes(data); copies.append(p)
            storage.prune_identical_ranking_copies(seed, copies, scope)
            self.assertFalse(copies[0].exists())
            self.assertEqual(copies[1].read_bytes(), b'changed result')
            self.assertEqual(seed.read_bytes(), b'own seed')
            journal = json.loads((scope / 'ranking-copy-retention.json').read_text())
            self.assertEqual(journal['copies'][0]['category'], 'C')
            self.assertEqual(journal['copies'][1]['category'], 'E')

    def test_outside_scope_and_parent_traversal_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td); scope = root / 'output'; scope.mkdir()
            seed = root / 'seed.sav'; seed.write_bytes(b'own seed')
            outside = root / 'TARanking.sav'; outside.write_bytes(b'own seed')
            for p in [outside, scope / '..' / 'TARanking.sav']:
                with self.assertRaises(ValueError):
                    storage.prune_identical_ranking_copies(seed, [p], scope)
            self.assertTrue(outside.exists())

    def test_hard_link_is_preserved_and_not_created_by_retention(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td); scope = root / 'output'; scope.mkdir()
            seed = root / 'seed.sav'; seed.write_bytes(b'own seed')
            copy = scope / 'TARanking.sav'; os.link(seed, copy)
            storage.prune_identical_ranking_copies(seed, [copy], scope)
            self.assertTrue(copy.exists())

    def test_seed_inside_scope_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            scope = Path(td); seed = scope / 'TARanking.sav'; seed.write_bytes(b'own seed')
            with self.assertRaises(ValueError):
                storage.prune_identical_ranking_copies(seed, [seed], scope)

    def test_existing_journal_prevents_deletion(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td); scope = root / 'output'; scope.mkdir()
            seed = root / 'seed.sav'; seed.write_bytes(b'own seed')
            copy = scope / 'TARanking.sav'; copy.write_bytes(b'own seed')
            (scope / 'ranking-copy-retention.json').write_text('{}')
            with self.assertRaises(FileExistsError):
                storage.prune_identical_ranking_copies(seed, [copy], scope)
            self.assertTrue(copy.exists())


if __name__ == '__main__':
    unittest.main()
