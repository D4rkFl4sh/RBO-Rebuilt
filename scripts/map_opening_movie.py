"""Read-only static movie dependency map; never execute the source or a player.

Derived instructions stay local under out/. Roles are descriptive observations,
not recovered symbols. Indirect COM calls remain unresolved, never success stubs.
"""
import argparse
import hashlib
import json
from pathlib import Path
import uuid

import capstone
import pefile

from evaluate_real_function import SOURCE_HASH
from map_base_startup import import_map, walk_function, SWITCHES

# Movie scene entry/update/release, and directly reviewed playback helpers.
FUNCTIONS = {
    0x438560: ('scene', 'configure_movie'),
    0x438670: ('scene', 'release_movie'),
    0x4386B0: ('scene', 'update_movie_and_skip_input'),
    0x44C0E0: ('configuration', 'store_mode'),
    0x44C890: ('configuration', 'store_window'),
    0x44C8D0: ('configuration', 'copy_filename'),
    0x44C930: ('configuration', 'store_rectangle'),
    0x44C5B0: ('playback', 'start_movie_with_failure_cleanup'),
    0x44C0F0: ('playback', 'create_graph_and_query_interfaces'),
    0x44C4A0: ('window', 'position_window'),
    0x44C4D0: ('playback', 'query_video_size'),
    0x44C530: ('playback', 'event_handling_candidate'),
    0x44C5F0: ('cleanup', 'stop_release_and_invalidate'),
    0x44C660: ('cleanup', 'release_interfaces'),
    0x44C710: ('diagnostics', 'report_hresult'),
    0x44C8B0: ('state', 'read_status'),
    0x44C8C0: ('state', 'read_completion_flag'),
    0x44C8F0: ('window', 'set_owner_candidate'),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    destination = args.output.resolve()
    if not destination.is_relative_to(root / 'out') or destination == root / 'out':
        parser.error('Use a new directory below project/out')
    if destination.exists():
        parser.error('Output already exists; preserve previous evidence')
    raw = args.source.resolve(strict=True).read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_HASH:
        parser.error('Wrong identified base executable')
    pe = pefile.PE(data=raw)
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    decoder.detail = True
    imports = import_map(pe)
    records, listings = [], []
    for address, (group, role) in FUNCTIONS.items():
        record, instructions = walk_function(
            pe, address, imports, decoder, switches=SWITCHES)
        if record['truncated'] or record['stops']:
            raise ValueError(f'Incomplete static walk at {address:08x}')
        # A tail jump can enter a separate helper: preserve exact visited ranges,
        # do not interpret max(address) as one contiguous translation interval.
        record.update(group=group, role=role, certainty='static observations only')
        records.append(record)
        listings.append(f'; {group}: {role}; entry {address:08x}')
        for pc, instruction in sorted(instructions.items()):
            listings.append(f'{pc:08x} {instruction.mnemonic} {instruction.op_str}')
    guid_addresses = [0x47B1C8, 0x47B148, 0x47B1A8, 0x47B198,
                      0x47B158, 0x47B188, 0x47B168, 0x47B178]
    guids = {hex(a): str(uuid.UUID(bytes_le=pe.get_data(
        a - pe.OPTIONAL_HEADER.ImageBase, 16))) for a in guid_addresses}
    report = dict(source_sha256=SOURCE_HASH, scope='static dependency map only',
                  executed_original=False, executed_native=False,
                  visual_test_executed=False, functions=records, guid_bytes=guids,
                  acceptance='Playback, timing, audio and transition not validated')
    destination.mkdir(parents=True)
    (destination / 'movie-map.json').write_text(
        json.dumps(report, indent=2) + '\n', encoding='utf-8')
    (destination / 'movie-local.asm.txt').write_text(
        '\n'.join(listings) + '\n', encoding='utf-8')
    print(f'Static movie map: {len(records)} entries; no game executed')


if __name__ == '__main__':
    main()
