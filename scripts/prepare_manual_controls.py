"""Write an isolated three-player KeyConfig, using the reviewed source layout.

438A50 reads three player records: nine types, device codes, modifiers each;
4373D0 establishes action order. Keyboard codes are SDK DirectInput scan codes.
No original/configuration input files are edited. Unassigned P2/P3 are disabled
in this test profile so their source keyboard presets do not conflict with Player 1.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct

DEFAULTS = json.loads(Path(__file__).with_name('default_player1_controls.json').read_text(encoding='utf-8'))
ACTIONS = ('up', 'down', 'left', 'right', 'weak', 'strong', 'guard', 'special')
P1_SCANS = [DEFAULTS[action]['scan'] for action in ACTIONS] + [0x10]


def encode(scans=None, extra_players=({}, {})):
    # Ninth slot was not requested: retain source keyboard0 default Q.
    values = list(P1_SCANS if scans is None else scans)
    if len(values) != 9 or any(type(v) is not int or not 0 < v < 256 for v in values):
        raise ValueError("Nine valid DirectInput scan codes required")
    words = [0, *([1] * 9), *([0] * 9), *values]
    for bindings in extra_players:
        player = [bindings[action]['scan'] if action in bindings else 0 for action in ACTIONS] + [0]
        if any(type(v) is not int or not 0 <= v < 256 for v in player):
            raise ValueError("Invalid secondary player's DirectInput scan code")
        words.extend([*(int(scan != 0) for scan in player), *([0] * 9), *player])
    return struct.pack('<82I', *words)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--config-root', type=Path, required=True)
    p.add_argument('--bindings', type=Path)
    a = p.parse_args(argv)
    root = Path(__file__).resolve().parents[1]
    dest = a.config_root.resolve(strict=True)
    if not dest.is_relative_to(root / 'out'):
        p.error('Configuration must be an existing directory under project/out')
    labels = {key: DEFAULTS[key]["key"] for key in ACTIONS}
    scans = list(P1_SCANS)
    profile = {}
    if a.bindings:
        profile = json.loads(a.bindings.read_text(encoding='utf-8-sig'))
        controls = profile.get('controls')
        if controls is not None:
            labels = {key: controls[key]['key'] for key in ACTIONS}
            scans[:8] = [controls[key]['scan'] for key in ACTIONS]
    extra_players = tuple(profile.get(f'controls_p{i}') or {} for i in (2, 3))
    data = encode(scans, extra_players)
    with (dest / 'KeyConfig.cdt').open('xb') as f:
        f.write(data)
    record = dict(version=0, player=1, layout='3 players x 27 u32 + version',
                  ninth_slot='source keyboard0 default Q, role not reassigned',
                  secondary_players=extra_players,
                  bytes=len(data), sha256=hashlib.sha256(data).hexdigest(),
                  physical_validation='pending user', gameplay_started=False)
    if labels:
        record.update(labels)
    record['scan_codes'] = scans
    (dest / 'manual-controls.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
