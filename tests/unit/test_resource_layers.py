"""PAC boundary checks use only original synthetic bytes, no game required."""
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'scripts'))
from audit_resource_layers import pac_directory


class ResourceLayerTests(unittest.TestCase):
    def fixture(self, offset=76):
        record = bytearray(68)
        name = b'SYNTHETIC.FOB\0'.ljust(59,b'\0')
        for j in range(59):
            record[j] = name[j]^0x3D
        struct.pack_into('<II',record,60,offset,3^0xE3DF59AC)
        return struct.pack('<II',1,1^0xE3DF59AC)+record+b'abc'

    def test_valid_payload_bounds_and_name(self):
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'synthetic.pac';path.write_bytes(self.fixture())
            self.assertEqual(pac_directory(path),[dict(name='SYNTHETIC.FOB',offset=76,size=3)])

    def test_rejects_payload_overrun(self):
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'synthetic.pac';path.write_bytes(self.fixture(offset=77))
            with self.assertRaisesRegex(ValueError,'out-of-bounds'):
                pac_directory(path)


if __name__=='__main__':
    unittest.main()
