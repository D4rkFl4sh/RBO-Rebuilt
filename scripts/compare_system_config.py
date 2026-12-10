"""Synthetic configuration inputs in the composed AOT prefix vs isolated x86.

Uses recorded native API replies and our bounded allocation/release contracts;
does not establish equivalence with the original CRT allocator or OS internals.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
from compare_window_initialization import reference, SOURCE_HASH


DEFAULTS = [1, 1, 0, 0, 16, 16, 16, 16, 16, 16, 2, 2, 1, 0, 60, 0, 0, 0]


def snapshot(root):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob('*') if p.is_file()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('source', 'build', 'output'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if project / 'out' not in output.parents or output.exists():
        parser.error('A new directory under project/out is required')
    raw = args.source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != SOURCE_HASH:
        parser.error('Unknown original executable')
    build = json.loads((args.build / 'build-manifest.json').read_text(encoding='utf-8-sig'))
    if build['profile'] != 'engine-config' or build['stop_before'] not in (0x439b9d, 0x439bce, 0x439bee, 0x439bf8, 0x439c18, 0x439c36, 0x439c4a):
        parser.error('Requires engine-config through configuration read')
    manifest = json.loads((args.build / 'image/image-manifest.json').read_text(encoding='utf-8'))
    words = [0, 0xffffffff, 0x80000000, 3, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59]
    valid = struct.pack('<19I', 2, *words)
    cases = [('missing', None, DEFAULTS), ('empty', b'', DEFAULTS),
             ('short_header', b'\x02\x00', DEFAULTS),
             ('wrong_header', struct.pack('<I', 1) + valid[4:], DEFAULTS),
             ('short_payload', valid[:-1], DEFAULTS), ('valid', valid, words),
             ('trailing_bytes', valid + b'OWN-TRAILER', words),
             ('zero_words', struct.pack('<19I', 2, *([0] * 18)), [0] * 18),
             ('minus_one_rate', struct.pack('<19I', 2, *(words[:14] + [0xffffffff] + words[15:])), words[:14] + [0xffffffff] + words[15:])]
    output.mkdir()
    results = []
    executable = (args.build / 'target/debug/rbo-bounded-init.exe').resolve()
    for index, (name, payload, expected_words) in enumerate(cases):
        root = output / f'fixture-{index:02d}-{name}'
        save = root / 'Data/SaveData'
        save.mkdir(parents=True)
        if payload is not None:
            (save / 'SystemConfig.cnf').write_bytes(payload)
        before = snapshot(root)
        for dirty in (False, True):
            run = subprocess.run([str(executable), '--backend', 'native', '--data-root', str(root)]
                                 + (['--dirty'] if dirty else []), capture_output=True,
                                 text=True, check=True, timeout=30)
            native = json.loads(run.stdout)
            expected = reference(raw, manifest, native, '', dirty, build['stop_before'])
            observed = {key: native['report'][key] if key in native['report'] else native[key]
                        for key in expected}
            differences = {key: {'expected': value, 'observed': observed[key]}
                           for key, value in expected.items() if observed[key] != value}
            if native['configuration_words'] != expected_words:
                differences['independent_configuration'] = {'expected': expected_words,
                                                          'observed': native['configuration_words']}
            if build['stop_before'] in (0x439bce, 0x439bee, 0x439bf8, 0x439c18, 0x439c36, 0x439c4a):
                wanted_rate = 60 if expected_words[14] == 0xffffffff else expected_words[14]
                if native['applied_configuration'] != [expected_words[17]] * 2:
                    differences['independent_applied'] = native['applied_configuration']
                if native['engine_parameters']['second_rate'] != wanted_rate:
                    differences['independent_rate'] = native['engine_parameters']['second_rate']
            unchanged = before == snapshot(root)
            results.append(dict(name=name, dirty=dirty, passed=not differences and unchanged,
                                differences=differences, fixture_unchanged=unchanged))
    unchanged = hashlib.sha256(args.source.read_bytes()).hexdigest() == SOURCE_HASH
    report = dict(total=len(results), passed=sum(c['passed'] for c in results), cases=results,
                  original_executable_unchanged=unchanged,
                  scope='Composed AOT configuration reader with recorded native replies and own '
                        'bounded allocator/release; not original CRT equivalence or game startup')
    (output / 'results.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f"Configuration differential: {report['passed']}/{report['total']}")
    if report['passed'] != report['total'] or not unchanged:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
