"""Read-only resource provenance/layer map; never executes an unpatch script."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
from audit_installation import inventory


def pac_directory(path):
    """Decode checked index metadata; keep payload bytes in their source files."""
    size = path.stat().st_size
    with path.open('rb') as stream:
        flag, encoded_count = struct.unpack('<II', stream.read(8))
        count = encoded_count ^ 0xE3DF59AC
        if flag != 1 or count > (size-8)//68:
            raise ValueError('Unexpected PAC directory')
        entries = []
        previous = 8+68*count
        for index in range(count):
            record = stream.read(68)
            name = bytes(record[j] ^ ((index*j*3+0x3D)&255) for j in range(59)).split(b'\0')[0].decode('cp932')
            offset, encoded_length = struct.unpack_from('<II', record, 60)
            length = encoded_length ^ 0xE3DF59AC
            if offset != previous or offset+length > size:
                raise ValueError('Noncontiguous or out-of-bounds PAC entry')
            entries.append(dict(name=name, offset=offset, size=length))
            previous = offset+length
        if previous != size:
            raise ValueError('Unexpected trailing PAC bytes')
    return entries


def classify(relative):
    """Provenance categories describe evidence, not commercial authenticity."""
    path = relative.lower()
    if path.startswith(('data/cg/', 'data/chara/', 'data/script/')):
        return 'loose_patch_removal_target'
    if path in ('rbo_ex3.exe', 'rboex3config.exe'):
        return 'patch_active_executable'
    if path in ('rbo_ex3j.exe', 'rboex3configj.exe'):
        return 'patch_japanese_backup_candidate'
    if path.endswith('.pac'):
        return 'packed_resource_layer_no_pristine_reference'
    if path.startswith('data/savedata/') or path.endswith(('.v4', '.rv4', '.end')):
        return 'local_state_not_canonical_reference'
    if path.startswith('manual'):
        return 'manual_reference'
    return 'other_identified_file_not_authenticity_certified'


def base_registration(root):
    """Extract observed PUSH path/PUSH id/CALL registrations from bounded CFG."""
    import capstone
    import pefile
    from map_base_startup import walk_function
    pe = pefile.PE(data=(root/'rbo.exe').read_bytes())
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    decoder.detail = True
    _, instructions = walk_function(pe, 0x438890, {}, decoder)
    ordered = sorted(instructions.values(), key=lambda i:i.address)
    result = []
    for index, instruction in enumerate(ordered):
        if instruction.mnemonic != 'call' or instruction.op_str != '0x4238b0' or index < 2:
            continue
        path_push, id_push = ordered[index-2:index]
        if path_push.mnemonic != 'push' or id_push.mnemonic != 'push':
            raise ValueError('Unexpected base registration sequence')
        path_va = int(path_push.op_str, 0)
        path = pe.get_data(path_va-pe.OPTIONAL_HEADER.ImageBase, 80).split(b'\0')[0].decode('ascii')
        result.append(dict(site=hex(instruction.address), slot=int(id_push.op_str,0), path=path))
    if len(result)!=9 or {r['slot'] for r in result} != set(range(9)):
        raise ValueError('Unexpected base archive registrations')
    return dict(function='0x438890', registration_function='0x4238b0', entries=result,
                audio_branches='BGM/SE registration conditional on flags from 0x4031E0',
                limitation='registration slots do not establish resource search precedence')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    root, output = args.source.resolve(strict=True), args.output.resolve()
    project = Path(__file__).resolve().parents[1]
    if project/'out' not in output.parents or root == output or root in output.parents:
        parser.error('Use a new destination under project/out outside source')
    baseline = json.loads((project/'docs/reverse-engineering/installation-inventory-2026-11-16.json').read_text())
    current = inventory(root)
    if current['files'] != baseline['files']:
        raise ValueError('Source installation differs from recorded inventory')
    output.mkdir(parents=True, exist_ok=False)
    archives, lookup = [], {}
    for path in sorted((root/'DATA').iterdir()):
        if path.suffix.lower() != '.pac':
            continue
        entries = pac_directory(path)
        layer = ('expansion_'+path.stem[2] if path.stem.lower().startswith('ex') else
                 'update_base_scope_pending' if path.stem.lower()=='update01' else 'base_shared_candidate')
        archives.append(dict(file=path.name, layer=layer, entries=len(entries),
                             suffixes=dict(Counter(Path(e['name']).suffix.lower() for e in entries))))
        for entry in entries:
            lookup.setdefault(entry['name'].casefold(), []).append((path, entry))
    records = []
    for record in current['files']:
        item = dict(record, category=classify(record['path']))
        if item['category']=='loose_patch_removal_target':
            matches = []
            for archive, entry in lookup.get(Path(record['path']).name.casefold(), []):
                with archive.open('rb') as stream:
                    stream.seek(entry['offset'])
                    digest = hashlib.sha256(stream.read(entry['size'])).hexdigest()
                matches.append(dict(archive=archive.name, entry=entry['name'],
                                    size=entry['size'], sha256=digest,
                                    byte_identical=digest==record['sha256']))
            item['packed_same_name_candidates']=matches
        records.append(item)
    executable_references = []
    for name in ['rbo.exe','rbo_ex1.exe','rbo_ex2.exe','RBO_Ex3J.exe','RBO_Ex3.exe']:
        raw=(root/name).read_bytes()
        found=[a['file'] for a in archives if a['file'].lower().encode() in raw.lower()]
        executable_references.append(dict(file=name, literal_pac_names=found,
                                          scope='ASCII literals only; not proof of runtime loading order'))
    report=dict(schema_version=1, full_inventory_matches_baseline=True,
                file_count=current['file_count'], total_bytes=current['total_bytes'],
                evidence=['Translation Patch Readme.txt: Extra Scenario 3 only, includes Japanese EXEs',
                          'unpatch.bat: replaces Ex3 EXEs and deletes loose CG/Chara/Script files; read only, never executed'],
                category_counts=dict(Counter(r['category'] for r in records)),
                archives=archives, base_registration=base_registration(root),
                executable_references=executable_references, files=records,
                limitations=['No independently pristine commercial copy available',
                             'Names and patch removal targets do not certify all assets authentic',
                             'PAC precedence and runtime requirement completeness still need control-flow tracing',
                             'Same-name PAC entries are candidates; no implicit layer precedence selected'])
    (output/'resource-map.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:report[k] for k in ['file_count','category_counts','executable_references']},indent=2))


if __name__=='__main__':
    main()
