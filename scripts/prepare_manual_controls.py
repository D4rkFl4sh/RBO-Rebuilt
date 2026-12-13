"""Write only an isolated manual P1 KeyConfig, using reviewed source layout.

438A50 reads three player records: nine types, device codes, modifiers each;
4373D0 establishes action order. Keyboard codes are SDK DirectInput scan codes.
No original/configuration input files are edited. Unassigned P2/P3 are disabled
in this test profile so their source keyboard presets do not conflict with WASD.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct

P1_SCANS = [0x11, 0x1F, 0x1E, 0x20, 0x4B, 0x4C, 0x4D, 0x4F, 0x10]


def encode(scans=None):
    # Ninth slot was not requested: retain source keyboard0 default Q.
    values = list(P1_SCANS if scans is None else scans)
    if len(values) != 9 or any(type(v) is not int or not 0 < v < 256 for v in values):
        raise ValueError("Nine valid DirectInput scan codes required")
    return struct.pack('<82I', 0, *([1] * 9), *([0] * 9), *values, *([0] * 54))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--config-root', type=Path, required=True)
    p.add_argument('--bindings', type=Path)
    a = p.parse_args()
    root = Path(__file__).resolve().parents[1]
    dest = a.config_root.resolve(strict=True)
    if not dest.is_relative_to(root / 'out'):
        p.error('Configuration must be an existing directory under project/out')
    labels = None
    scans = list(P1_SCANS)
    if a.bindings:
        profile = json.loads(a.bindings.read_text(encoding='utf-8-sig'))
        keys = ['up','down','left','right','weak','strong','guard','special']
        labels = {k: profile['controls'][k]['key'] for k in keys}
        scans[:8] = [profile['controls'][k]['scan'] for k in keys]
    data = encode(scans)
    with (dest / 'KeyConfig.cdt').open('xb') as f:
        f.write(data)
    record = dict(version=0, player=1, layout='3 players x 27 u32 + version',
                  up='W', down='S', left='A', right='D', weak='Numpad4',
                  strong='Numpad5', guard='Numpad6', special='Numpad1',
                  ninth_slot='source keyboard0 default Q, role not reassigned',
                  unassigned_players='P2/P3 disabled in isolated manual profile',
                  bytes=len(data), sha256=hashlib.sha256(data).hexdigest(),
                  physical_validation='pending user', gameplay_started=False)
    if labels:
        record.update(labels)
    record['scan_codes'] = scans
    (dest / 'manual-controls.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
