"""Verify D16 facade projection and source collection using independent SDK probes.

Own SDK programs only. This checks a declared platform replacement, not native
D3D7 capability parity, rendered game pixels or full graphics compatibility.
"""
import argparse
import json
import subprocess
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verification', required=True, type=Path)
    p.add_argument('--output', required=True, type=Path)
    args = p.parse_args()
    project = Path(__file__).resolve().parents[1]
    out = args.output.resolve()
    if project / 'out' not in out.parents or out.exists():
        p.error('Use a new output directory under project/out')
    out.mkdir()
    v = json.loads(args.verification.read_text(encoding='utf-8-sig'))
    callbacks = [r for r in v['graphics_callbacks'] if r['target'] == 0x40ee00]
    if len(callbacks) != 1:
        raise ValueError('Expected exactly one checked D16 callback')
    pixel = bytes(callbacks[0]['instance'])
    state = v['depth_formats']
    results = []
    for arch, compiler in [('x86', 'i686-w64-mingw32-gcc.exe'), ('x64', 'gcc.exe')]:
        exe = out / f'sdk-depth-{arch}.exe'
        subprocess.run([str(Path(r'C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin') / compiler),
                        str(project / 'tests/fixtures/d3d9_device_reference.c'), '-o', str(exe)],
                       check=True, capture_output=True)
        reference = json.loads(subprocess.check_output([str(exe)], text=True, timeout=30))
        (out / f'sdk-depth-{arch}.json').write_text(json.dumps(reference, indent=2) + '\n', encoding='utf-8')
        checks = {
            'sdk_pixel_format_32_bytes': pixel == bytes.fromhex(reference['d16_pixel_format_hex']),
            'native_D16_supported': reference['d16_format'] == reference['d16_match'] == 0,
            'native_surface_created_and_described': reference['d16_created'] == reference['d16_described'] == 0,
            'native_surface_D16_640x480': reference['depth_dimensions'] == [640, 480] and reference['depth_format'] == 80,
            'source_collected_one_format': state['count'] == 1 and state['selected'] == 0 and bytes(state['table'][:32]) == pixel,
            'source_continued_enumeration': callbacks[0]['value'] == 1,
        }
        results.append(dict(architecture=arch, passed=all(checks.values()), checks=checks))
    passed = all(r['passed'] for r in results)
    (out / 'results.json').write_text(json.dumps(dict(passed=passed, results=results,
        scope='D16 projection, native allocation feasibility and source table; runtime device/depth surface creation still pending'), indent=2) + '\n', encoding='utf-8')
    print('Depth format projection and SDK x86/x64:', passed)
    if not passed:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
