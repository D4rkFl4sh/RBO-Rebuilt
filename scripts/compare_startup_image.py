"""Compare the source IMG payload with native reader metadata, without extraction.

Research harness for the identified base startup resource, not a general image
decoder or a visual fidelity test. All source accesses are read-only.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct

from audit_resource_layers import pac_directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-root', type=Path, required=True)
    parser.add_argument('--verification', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    root = args.source_root.resolve(strict=True)
    output = args.output.resolve()
    project = Path(__file__).resolve().parents[1]
    if project / 'out' not in output.parents or output.exists() or root in output.parents:
        parser.error('Use a new report under project/out outside the source')
    native = json.loads(args.verification.read_text(encoding='utf-8-sig'))['startup_image']
    archive = root / 'DATA' / 'CG.PAC'
    candidates = [entry for entry in pac_directory(archive)
                  if entry['name'].upper() == 'UV_TEST.IMG']
    if len(candidates) != 1:
        raise ValueError('Expected one source UV test image')
    entry = candidates[0]
    if entry['size'] > 8 * 1024 * 1024 + 20:
        raise ValueError('Image exceeds checked research bound')
    with archive.open('rb') as stream:
        stream.seek(entry['offset'])
        data = stream.read(entry['size'])
    if len(data) < 20:
        raise ValueError('Incomplete IMG header')
    signature, version, kind, width, height = struct.unpack('<5I', data[:20])
    if signature != 0 or version not in (6, 7) or kind not in (0, 1, 2):
        raise ValueError('Unexpected IMG format')
    size = width * height * (4 if kind == 2 else 2)
    if not width or not height or size != len(data) - 20:
        raise ValueError('Unexpected IMG payload length')
    expected = dict(result=1, format=kind, width=width, height=height, bytes=size,
                    sha256=hashlib.sha256(data[20:]).hexdigest())
    observed = {key: native[key] for key in expected}
    report = dict(passed=expected == observed, expected=expected, observed=observed,
                  source_archive=archive.name, source_entry=entry['name'], version=version,
                  scope='Independent packed payload versus native source reader; no upload, drawing, title or perceptual comparison')
    with output.open('x', encoding='utf-8') as stream:
        json.dump(report, stream, indent=2)
        stream.write('\n')
    print('Startup IMG payload: ' + ('matched' if report['passed'] else 'DIFFERS'))
    if not report['passed']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
