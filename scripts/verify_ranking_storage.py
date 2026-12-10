"""Verify the generated ranking file against every recorded write, without logging its contents."""
import argparse
import hashlib
import json
from pathlib import Path
import struct


def verify(report, path):
    opened = [item for item in report['host_replies'] if isinstance(item['request'], dict)
              and item['request'].get('OpenLocalRanking', {}).get('truncate') is True]
    if len(opened) != 1:
        raise ValueError('Exactly one complete ranking creation is required')
    handle = opened[0]['value']
    position = 0
    highwater = 0
    cases = []
    with path.open('rb') as stream:
        for item in report['host_replies']:
            request = item['request']
            if not isinstance(request, dict):
                continue
            if 'SeekFile' in request and request['SeekFile']['handle'] == handle:
                seek = request['SeekFile']
                base = [0, position, highwater][seek['method']]
                position = base + seek['distance']
                if position < 0 or item['value'] != position:
                    raise ValueError('Unexpected seek in ranking trace')
            if 'WriteFile' not in request or request['WriteFile']['handle'] != handle:
                continue
            write = request['WriteFile']
            payload = write['bytes']
            if isinstance(payload, list):
                expected = bytes(payload)
                length = len(expected)
                digest = hashlib.sha256(expected).hexdigest()
            else:
                length, digest = payload['length'], payload['sha256']
            count = next(bytes(w['bytes']) for w in item['writes'] if w['address'] == write['written'])
            stream.seek(position)
            actual = stream.read(length)
            passed = (item['value'] == 1 and struct.unpack('<I', count)[0] == length and
                      len(actual) == length and hashlib.sha256(actual).hexdigest() == digest)
            cases.append(dict(offset=position, bytes=length, passed=passed))
            position += length
            if length:
                highwater = max(highwater, position)
    expected_size = 0x47ee60c + 58 * (0x12c000 + 20)
    passed = bool(cases) and all(c['passed'] for c in cases) and path.stat().st_size == highwater == expected_size
    return dict(passed=passed, file_bytes=path.stat().st_size, expected_bytes=expected_size,
                writes_checked=len(cases), cases=cases,
                scope='Actual generated file versus all AOT write payloads; combine with x86 replay to assess translation')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('report', 'file', 'output'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if project / 'out' not in output.parents or output.exists():
        parser.error('New output under project/out required')
    report = json.loads(args.report.read_text(encoding='utf-8-sig'))
    result = verify(report, args.file)
    output.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Ranking file:', result['passed'], result['file_bytes'], 'bytes;', result['writes_checked'], 'writes checked')
    if not result['passed']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
