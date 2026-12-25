"""Private offline updater migration. Never compile, publish or copy game files."""
import argparse
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import zipfile
from build_portable import (read, shared_tester_key, portable_ui, update_channel,
                            GITHUB_TESTING_ORIGIN, TESTER_PUBLIC, portable_git_root)


def payload(root, include_git):
    signing, policy = update_channel(root, root / 'Portable')
    if policy['endpoint'] != GITHUB_TESTING_ORIGIN:
        raise ValueError('GitHub Testing channel required')
    key = shared_tester_key(root)
    yield 'Updater/shared_ed25519', 'tester_identity', key.read_bytes()
    yield 'Updater/shared_ed25519.pub', 'tester_public', (TESTER_PUBLIC+' RBO-Testing').encode()
    yield 'Updater/update-policy.json', 'update_policy', json.dumps(policy).encode()
    yield 'Updater/update-public.blob', 'update_public_key', signing.read_bytes()
    yield 'Updater/rbo-update.exe', 'updater', (root/'out/update-tools/release/rbo-update.exe').read_bytes()
    yield 'scripts/rbo_launcher.ps1', 'launcher_script', portable_ui(root, include_tester_media=True).encode('utf-8-sig')
    for name in ('tester_dialog.ps1','tester_update.ps1','github_testing.ps1'):
        yield 'scripts/'+name, 'launcher_script', (root/'scripts'/name).read_bytes()
    if include_git:
        # Use only inventoried Git files, never the developer's Git configuration.
        portable = root/'Portable'
        portable_git_root(portable/'Updater/Git')
        for entry in read(portable/'portable-package.json')['files']:
            if entry['category'] != 'updater_git':
                continue
            name = entry['path']
            if not name.startswith('Updater/Git/') or '..' in name or '\\' in name or ':' in name:
                raise ValueError('Invalid Git path')
            data = (portable/name).read_bytes()
            if hashlib.sha256(data).hexdigest() != entry['sha256']:
                raise ValueError('Git file changed: '+name)
            yield name, 'updater_git', data


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--include-git', action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    folder = root/'out/updater-patches'
    folder.mkdir(parents=True, exist_ok=True)
    kind = 'Git' if args.include_git else 'Lite'
    output = folder / f'RBO-Rebuilt-Updater-{kind}-{datetime.now():%Y%m%d-%H%M%S}.zip'
    temp = output.with_suffix('.partial')
    entries = []
    with temp.open('xb') as stream:
        try:
            with zipfile.ZipFile(stream, 'w', zipfile.ZIP_DEFLATED) as archive:
                for path, category, data in payload(root, args.include_git):
                    archive.writestr('payload/'+path, data)
                    entries.append(dict(path=path, category=category, bytes=len(data),
                                        sha256=hashlib.sha256(data).hexdigest()))
                if args.include_git and not any(e['path']=='Updater/Git/cmd/git.exe' for e in entries):
                    raise ValueError('Missing Git runtime')
                archive.writestr('inventory.json', json.dumps(entries))
                archive.write(root/'scripts/install_updater_patch.ps1','install.ps1')
                archive.writestr('Actualizar-Launcher.cmd', '@echo off\r\npowershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"\r\npause\r\n')
        except BaseException:
            stream.close()
            temp.unlink()
            raise
    os.replace(temp, output)
    print('Parche privado: '+str(output))


if __name__ == '__main__':
    main()
