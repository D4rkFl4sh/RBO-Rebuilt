"""Check native base archive registration against independently decoded PAC metadata."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

from audit_resource_layers import base_registration, pac_directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('build', 'data-root', 'output'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if project / 'out' not in output.parents or output.exists():
        parser.error('New output under project/out required')
    root = args.data_root.resolve(strict=True)
    output.mkdir()
    config = output / 'configuration'
    config.mkdir()
    native = json.loads(subprocess.run([
        str((args.build / 'target/debug/rbo-bounded-init.exe').resolve()),
        '--backend', 'native', '--data-root', str(root), '--config-root', str(config),
    ], capture_output=True, text=True, check=True, timeout=30).stdout)
    registrations = base_registration(root)['entries']
    observed = {item['slot']: item for item in native['registered_archives']}
    allocations = {item['address']: item for item in native['allocation_contents']}
    cases = []
    # This independent reader checks names, offsets, sizes and file boundaries.
    # It reads only index metadata, never the audio/image payloads.
    for registration in registrations:
        slot, name = registration['slot'], registration['path']
        path = root / name.replace('\\', '/')
        entries = pac_directory(path)
        with path.open('rb') as stream:
            stream.seek(8)
            decoded = bytearray(stream.read(68 * len(entries)))
        for index, entry in enumerate(entries):
            start = index * 68
            for column in range(59):
                decoded[start + column] ^= (index * column * 3 + 0x3d) & 255
            struct.pack_into('<I', decoded, start + 64, entry['size'])
        item = observed[slot]
        registry = bytes(item['registry'])
        words = struct.unpack('<9I', bytes(item['descriptor']))
        allocation = allocations.get(words[6], {})
        stored_name = registry[4:].split(b'\0')[0].decode('ascii')
        passed = (struct.unpack_from('<I', registry)[0] == 1 and
                  stored_name == name and words[0] not in (0, 0xffffffff) and
                  words[4] == len(entries) and allocation.get('size') == len(decoded) and
                  allocation.get('sha256') == hashlib.sha256(decoded).hexdigest())
        cases.append(dict(slot=slot, path=name, entries=len(entries), passed=passed))
    script_reads = []
    if 'script_loader_frame' in native or 'script_module_registry' in native:
        # The loader reopens the chosen archive. Verify every read against the
        # original file independently, including its seeks and transferred bytes.
        opens = [c for c in native['host_replies'] if isinstance(c['request'], dict)
                 and c['request'].get('OpenRead', {}).get('path', '').upper().endswith('UPDATE01.PAC')]
        selected = opens[-1]
        handle = selected['value']
        source = root / selected['request']['OpenRead']['path'].replace('\\', '/')
        entries = pac_directory(source)
        module = next(e for e in entries if e['name'].upper() == 'UPDATE01INFO.FOB')
        cursor = 0
        with source.open('rb') as stream:
            for call in native['host_replies']:
                request = call['request']
                if not isinstance(request, dict):
                    continue
                seek = request.get('SeekFile')
                read = request.get('ReadFile')
                if seek and seek['handle'] == handle:
                    cursor = stream.seek(seek['distance'], seek['method'])
                elif read and read['handle'] == handle:
                    writes = {w['address']: bytes(w['bytes']) for w in call['writes']}
                    count = struct.unpack('<I', writes[read['read_count']])[0]
                    expected = stream.read(read['count'])
                    actual = writes.get(read['destination'], b'')
                    script_reads.append(dict(bytes=count, passed=(
                        call['value'] == 1 and count == len(expected) and actual == expected and
                        module['offset'] <= cursor < cursor + count <= module['offset'] + module['size'])))
                    cursor += count
        script_matched = len(script_reads) == 5 and sum(c['bytes'] for c in script_reads) == module['size'] and all(c['passed'] for c in script_reads)
    else:
        script_matched = True
    module_matched = True
    if 'script_module_registry' in native:
        loaded = native['script_module_registry']['loaded']
        module_matched = len(loaded) == 1
        if module_matched:
            record = bytes(loaded[0]['record'])
            fields = struct.unpack_from('<8I', record, 256)
            with source.open('rb') as stream:
                stream.seek(module['offset'])
                payload = stream.read(module['size'])
            method_count = struct.unpack_from('<I', payload)[0]
            methods = payload[4:4 + method_count * 36]
            constants = struct.unpack_from('<I', payload, 4 + len(methods))[0]
            # This first startup module has no constants; other FOB layouts are
            # deliberately outside this independent acceptance case.
            code_size = struct.unpack_from('<I', payload, 8 + len(methods))[0]
            code = payload[12 + len(methods):]
            method_allocation = allocations.get(fields[4], {})
            code_allocation = allocations.get(fields[1], {})
            module_matched = (record[:256].split(b'\0')[0] == b'.\\DATA\\SCRIPT\\UPDATE01INFO.FOB' and
                              fields[2] == code_size + 2 and fields[3] == method_count and
                              fields[5] == constants == 0 and len(code) == code_size and
                              method_allocation.get('size') == len(methods) and
                              method_allocation.get('sha256') == hashlib.sha256(methods).hexdigest() and
                              code_allocation.get('size') == code_size + 2 and
                              code_allocation.get('sha256') == hashlib.sha256(code + b'\0\0').hexdigest())
    passed = len(observed) == len(cases) == 9 and all(c['passed'] for c in cases) and script_matched and module_matched
    (output / 'results.json').write_text(json.dumps(dict(
        passed=passed, cases=cases, script_reads=script_reads, module_matched=module_matched,
        scope='Nine base PAC indices; optional complete Update01Info.Fob reads before interpretation; no playback/rendering',
    ), indent=2) + '\n', encoding='utf-8')
    print('Base archive registration:', sum(c['passed'] for c in cases), '/', len(cases))
    if not passed:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
