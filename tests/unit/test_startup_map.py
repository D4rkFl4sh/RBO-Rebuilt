"""Synthetic CFG checks: avoid inventing fallthrough or resolving indirect targets."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts'))
import capstone
import pefile
from evaluate_translators import make_pe, ENTRY
from map_base_startup import walk_function, switch_targets
import struct


class StartupMapTests(unittest.TestCase):
    def analyze(self, code, limit=100):
        pe = pefile.PE(data=make_pe([('synthetic', bytes.fromhex(code), [])]))
        decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
        decoder.detail = True
        return walk_function(pe, ENTRY, {}, decoder, limit)[0]

    def test_conditional_branches_stop_at_returns(self):
        record = self.analyze('85c0 7401 c3 c3')
        self.assertEqual(record['instruction_count'], 4)
        self.assertFalse(record['truncated'])

    def test_indirect_jump_has_no_fabricated_fallthrough(self):
        record = self.analyze('ffe0 b801000000 c3')
        self.assertEqual(record['instruction_count'], 1)
        self.assertEqual(record['unresolved'][0]['kind'], 'indirect_jump')

    def test_instruction_budget_is_reported(self):
        record = self.analyze('90 90 90 c3', limit=2)
        self.assertTrue(record['truncated'])
        self.assertEqual(record['instruction_count'], 2)

    def test_switch_rejects_out_of_range_remap_index(self):
        raw = bytearray(make_pe([('synthetic', bytes.fromhex('c3'), [])]))
        raw[0x300] = 1
        struct.pack_into('<I', raw, 0x310, ENTRY)
        pe = pefile.PE(data=bytes(raw))
        with self.assertRaisesRegex(ValueError, 'exceeds'):
            switch_targets(pe, dict(remap=ENTRY+0x100, table=ENTRY+0x110, count=1, slots=1, first_case=0))

    def test_switch_maps_cases_without_assuming_unique_targets(self):
        raw = bytearray(make_pe([('synthetic', bytes.fromhex('c3'), [])]))
        raw[0x300:0x302] = bytes([0, 0])
        struct.pack_into('<I', raw, 0x310, ENTRY)
        pe = pefile.PE(data=bytes(raw))
        got = switch_targets(pe, dict(remap=ENTRY+0x100, table=ENTRY+0x110, count=2, slots=1, first_case=7))
        self.assertEqual(got, [{'case':7,'target':hex(ENTRY)}, {'case':8,'target':hex(ENTRY)}])

    def test_direct_switch_with_normalized_negative_first_case(self):
        raw = bytearray(make_pe([('synthetic', bytes.fromhex('c3'), [])]))
        struct.pack_into('<II',raw,0x310,ENTRY,ENTRY+4)
        pe=pefile.PE(data=bytes(raw))
        got=switch_targets(pe,dict(table=ENTRY+0x110,count=2,slots=2,first_case=-1))
        self.assertEqual(got,[{'case':-1,'target':hex(ENTRY)},{'case':0,'target':hex(ENTRY+4)}])


if __name__ == '__main__':
    unittest.main()
