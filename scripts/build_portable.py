"""Assemble a personal portable package; original data is read-only input."""
import argparse
import base64
import gzip
import tomllib
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess


def seed_gallery(root, usercopy):
    # Only the nine launcher illustrations. Keep local overrides on updates.
    for stamp in ('03_15', '03_22', '03_36', '03_46', '03_55',
                  '04_01', '04_22', '04_29', '04_36'):
        source = root / 'Galería' / f'ChatGPT Image Dec 13, 2026, 09_{stamp} PM.png'
        if source.is_file() and not source.is_symlink():
            usercopy(source, 'Gallery/' + source.name)

def is_english_patch_override(relative):
    path = relative.replace('\\', '/').casefold()
    return path == 'data/_notice.txt' or path.startswith(
        ('data/cg/', 'data/chara/', 'data/script/'))


def read(path):
    return json.loads(path.read_text(encoding='utf-8-sig'))


def digest(path):
    h=hashlib.sha256()
    with path.open('rb')as f:
        for chunk in iter(lambda:f.read(4*1024*1024),b''):h.update(chunk)
    return h.hexdigest()


def character_exports(profile,config):
    from character_profile import deletion_markers,NAME,regular
    if not profile.is_dir():return []
    deleted=deletion_markers(profile)
    portable_deleted=deletion_markers(config)if config.is_dir()else{}
    result=[(marker.name,marker)for name,marker in deleted.items()if not(config/name).exists()]
    for source in sorted(profile.glob('chr_data*.sav')):
        if NAME.fullmatch(source.name)and source.name.lower()not in deleted and source.name.lower()not in portable_deleted:
            regular(source);result.append((source.name,source))
    return result

def launcher_media_bootstrap(root):
    """Embed the supplied launcher artwork and notes in the launcher script."""
    artwork = []
    notes = root / 'docs/development/CHANGELOG.md'
    ffmpeg = root.parent / 'tools/ffmpeg/ffmpeg-master-latest-win64-gpl-shared/bin/ffmpeg.exe'

    def encode_art(source, relative):
        if not ffmpeg.is_file():
            raise FileNotFoundError(f'Missing launcher image converter: {ffmpeg}')
        is_logo = source.stem.endswith('09_04_36 PM')
        image = subprocess.check_output([
            str(ffmpeg), '-hide_banner', '-loglevel', 'error', '-i', str(source),
            '-vf', 'scale=400:600:force_original_aspect_ratio=decrease',
            '-frames:v', '1',
            *(['-c:v', 'png', '-pix_fmt', 'rgba'] if is_logo else ['-c:v', 'mjpeg', '-q:v', '4']),
            '-f', 'image2pipe', '-'
        ])
        artwork.append((Path(relative).with_suffix('.png' if is_logo else '.jpg').name,
                        base64.b64encode(image).decode('ascii')))

    seed_gallery(root, encode_art)
    lines = []
    if artwork:
        lines.extend([
            "$embeddedGallery=Join-Path $store 'Gallery'",
            "[void][IO.Directory]::CreateDirectory($embeddedGallery)",
        ])
        for name, data in artwork:
            stem = Path(name).stem
            lines.extend([
                f"if(!(Test-Path -LiteralPath (Join-Path $embeddedGallery '{stem}.png')) -and",
                f"   !(Test-Path -LiteralPath (Join-Path $embeddedGallery '{name}'))){{",
                f" [IO.File]::WriteAllBytes((Join-Path $embeddedGallery '{name}'),[Convert]::FromBase64String('{data}'))",
                "}",
            ])
    if notes.is_file():
        encoded = base64.b64encode(gzip.compress(notes.read_bytes(), mtime=0)).decode('ascii')
        lines.extend([
            f"$notesInput=[IO.MemoryStream]::new([Convert]::FromBase64String('{encoded}'))",
            "try{",
            " $notesGzip=[IO.Compression.GZipStream]::new($notesInput,[IO.Compression.CompressionMode]::Decompress)",
            " try{",
            "  $notesOutput=[IO.MemoryStream]::new()",
            "  try{",
            "   $notesGzip.CopyTo($notesOutput)",
            "   [IO.File]::WriteAllBytes((Join-Path $store 'launcher-changelog.md'),$notesOutput.ToArray())",
            "  }finally{$notesOutput.Dispose()}",
            " }finally{$notesGzip.Dispose()}",
            "}finally{$notesInput.Dispose()}",
        ])
    return '\n'.join(lines)


def portable_ui(root, include_tester_media=False):
    ui=(root/'scripts/rbo_launcher.ps1').read_text(encoding='utf-8-sig')
    version_helper = (root/'scripts/product_version_order.ps1').read_text(encoding='utf-8-sig')
    ui = ui.replace(". (Join-Path $PSScriptRoot 'product_version_order.ps1')", version_helper.rstrip(), 1)
    controls = json.dumps(read(root/'scripts/default_player1_controls.json'), separators=(',', ':'))
    lookup = "$defaults=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'default_player1_controls.json') -Raw -Encoding UTF8 | ConvertFrom-Json"
    if ui.count(lookup) != 1:
        raise ValueError('Launcher controls contract changed')
    ui = ui.replace(lookup, "$defaults='" + controls + "' | ConvertFrom-Json")
    needle="$store=Join-Path $root 'out/launcher'"
    if ui.count(needle)!=1:raise ValueError('Launcher storage contract changed')
    ui=ui.replace(needle,"$store=Join-Path $root 'UserData'")
    start=ui.index('$results.Add_Click({');end=ui.index('$manage=New-Object',start)
    ui=ui[:start]+'''$results.Add_Click({if(-not $logs.Checked){$status.Text='Logging is off.';return};$p=Join-Path (Get-PlayStore) 'last-result.path';if(Test-Path -LiteralPath $p){$folder=Join-Path (Get-PlayRoot) ([IO.File]::ReadAllText($p).Trim());if(!(Test-Path -LiteralPath $folder) -and (Test-Path -LiteralPath ($folder+'.zip') -PathType Leaf)){$folder+='.zip'};if(Test-Path -LiteralPath $folder){Start-Process explorer.exe -ArgumentList ('"'+$folder+'"')}else{$status.Text='No logs at this location.'}}else{$status.Text='No completed session yet.'}})
'''+ui[end:]
    ui=ui.replace("$manage.Text='Builds'","$manage.Text='Check for Updates'").replace("'rbo_builder.ps1'","'tester_dialog.ps1'")
    if "tester_dialog.ps1" not in ui or "rbo_builder.ps1" in ui:raise ValueError("Portable launcher role mismatch")
    version_lookup = "    & (Join-Path $PSScriptRoot 'project_version.ps1') -SelectedBuild"
    if ui.count(version_lookup) != 1:
        raise ValueError('Launcher version contract changed')
    ui = ui.replace(version_lookup, """    . (Join-Path $PSScriptRoot 'tester_update.ps1')
    $package = Get-Content -LiteralPath (Join-Path $root 'portable-package.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    (Get-RboActiveCore $root $package).version""")
    # The signed launcher must also work with older runners that write folders.
    session_script = (root / 'scripts/session_process.ps1').read_text(encoding='utf-8-sig')
    marker = '# Keep staging files until the complete archive has been closed and published.'
    if session_script.count(marker) != 1:
        raise ValueError('Session archive helper changed')
    archive_function = session_script[session_script.index(marker):]
    before = " $runner=Join-Path $PSScriptRoot 'run_current_test.ps1'"
    after = '$lastCode=$gameProcess.ExitCode'
    if ui.count(before) != 1 or ui.count(after) != 1:
        raise ValueError('Launcher session hooks changed')
    ui = ui.replace(before, """ $resultPointer=Join-Path (Get-PlayStore) 'last-result.path'
 $script:previousResult=''
 try {
  if(Test-Path -LiteralPath $resultPointer -PathType Leaf){$script:previousResult=[IO.File]::ReadAllText($resultPointer).Trim()}
 } catch {$script:previousResult=$null}
""" + before)
    ui = ui.replace(after, after + "\n   if($logs.Checked -and $null -ne $script:previousResult){Complete-RboPortableResult (Get-PlayStore) $script:previousResult}")
    if include_tester_media:
        marker = 'New-Item -ItemType Directory -Path $store -Force | Out-Null'
        if ui.count(marker) != 1:
            raise ValueError('Launcher media initialization changed')
        ui = ui.replace(marker, marker + '\n' + launcher_media_bootstrap(root))
        original = "Join-Path $root 'CHANGELOG.md'"
        replacement = "$(if(Test-Path -LiteralPath (Join-Path $store 'launcher-changelog.md')){Join-Path $store 'launcher-changelog.md'}else{Join-Path $root 'CHANGELOG.md'})"
        if ui.count(original) != 1:
            raise ValueError('Launcher changelog location changed')
        ui = ui.replace(original, replacement)
    ui = ui.replace('$timer=New-Object Windows.Forms.Timer;',
                    archive_function + PORTABLE_LOG_RESULT + '\n$timer=New-Object Windows.Forms.Timer;')
    if include_tester_media and len(ui.encode('utf-8-sig')) > 1048576:
        raise ValueError('Signed launcher exceeds the tester download limit (1 MiB)')
    return ui


PORTABLE_LOG_RESULT = r"""
function Complete-RboPortableResult([string]$store, [string]$previousResult) {
    try {
        $pointer = Join-Path $store 'last-result.path'
        $relative = [IO.File]::ReadAllText($pointer).Trim()
        if ($relative -ceq $previousResult) { return }
        if ($relative -cnotmatch '^UserData/Logs/(run-(?:v[0-9A-Za-z._-]+-)?([0-9]{8}-[0-9]{6}-[a-f0-9]{8}))$') { return }
        $leaf = $Matches[1]
        $suffix = $Matches[2]
        $logsDir = Join-Path $store 'Logs'
        $run = Join-Path $logsDir $leaf
        $manifest = Join-Path $run 'run-manifest.json'
        $completion = Join-Path $run 'completion.json'
        foreach ($item in @($store, $logsDir, $run, $manifest, $completion)) {
            if ([IO.File]::GetAttributes($item) -band [IO.FileAttributes]::ReparsePoint) { return }
        }
        if ($leaf -ceq ('run-' + $suffix)) {
            $version = [string]([IO.File]::ReadAllText($manifest) | ConvertFrom-Json).core_version
            if ($version -notmatch '^[0-9][a-zA-Z0-9._-]{0,63}$') { return }
            $leaf = "run-v$version-$suffix"
            $renamed = Join-Path $logsDir $leaf
            [IO.Directory]::Move($run, $renamed)
            try {
                [IO.File]::WriteAllText($pointer, "UserData/Logs/$leaf", [Text.UTF8Encoding]::new($false))
            } catch {
                [IO.Directory]::Move($renamed, $run)
                throw
            }
            $run = $renamed
        }
        $result = Complete-RboSessionArchive -RunDirectory $run -ArchivePath (Join-Path $store 'logs.zip')
        if ($result -ne $run) {
            [IO.File]::WriteAllText($pointer, 'UserData/logs.zip', [Text.UTF8Encoding]::new($false))
        }
    } catch {
        # Log maintenance must never change the game exit status.
        Write-Verbose $_.Exception.Message
    }
}
"""


def update_channel(root,dest):
    channel=root/'.updates/testing'
    if channel.exists():
        policy=read(channel/'update-policy.json')
        if set(policy)!={'endpoint'} or not isinstance(policy['endpoint'],str):raise ValueError('Only an endpoint may be packaged')
        from urllib.parse import urlsplit
        url=urlsplit(policy['endpoint'])
        if url.scheme!='https' or not url.hostname or url.username is not None or url.query or url.fragment:raise ValueError('Expected a credential-free HTTPS endpoint')
        key=channel/'update-public.blob'
        if key.stat().st_size!=72:raise ValueError('Expected a P-256 public key')
        if key.read_bytes()[:8]!=b'ECS1\x20\0\0\0':raise ValueError('Invalid public key header')
        return key,policy
    elif (dest/'Updater/update-policy.json').exists():
        raise ValueError('Restore the trusted channel settings before refreshing this enrolled package')
    return None


GITHUB_TESTING_ORIGIN = 'https://github.com/D4rkFl4sh/RBO-Native-Updates'

TESTER_PUBLIC = 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAILvzJV7tsDTV9QATgGXhzDnhUCT+vwcrWNIfqZYVEbRH'

def shared_tester_key(root):
    # Only an explicitly provisioned, read-only Testing identity may be bundled.
    key = root / '.updates/testing/shared_ed25519'
    if not key.exists():
        raise ValueError('Falta la clave privada compartida de testers en .updates/testing/shared_ed25519.')
    if key.is_symlink() or not key.is_file() or key.stat().st_nlink != 1:
        raise ValueError('Se requiere un archivo de clave de testers independiente.')
    tool = Path(os.environ['WINDIR']) / 'System32/OpenSSH/ssh-keygen.exe'
    result = subprocess.run([tool, '-y', '-P', '', '-f', key], capture_output=True, timeout=10)
    if result.returncode or result.stdout.split()[:2] != TESTER_PUBLIC.encode().split():
        raise ValueError('Clave de testers incorrecta o protegida. Se requiere la identidad RBO-Testing registrada.')
    return key


def portable_git_root(explicit_root=None):
    # An explicit MinGit distribution takes precedence. Git for Windows
    # keeps its runtime relative to cmd/git.exe, so keep its full tree.
    configured = explicit_root or os.environ.get('RBO_PORTABLE_GIT_ROOT')
    git = shutil.which('git.exe')
    candidates = []
    if configured:
        candidates.append(Path(configured))
    else:
        if git:
            candidates.extend(Path(git).resolve().parents[:3])
        for name in ('ProgramW6432', 'ProgramFiles', 'ProgramFiles(x86)'):
            if os.environ.get(name):
                candidates.append(Path(os.environ[name]) / 'Git')
        for package_root in {Path(os.environ.get('ProgramFiles', 'C:/Program Files')) / 'WindowsApps'}:
            candidates.extend(
                path / 'dependencies/native/git'
                for path in sorted(package_root.glob('OpenAI.CodexPrimaryRuntime*'), reverse=True)
            )
    for candidate in candidates:
        if ((candidate / 'cmd/git.exe').is_file()
                and (candidate / 'LICENSE.txt').is_file()
                and any((candidate / arch / 'bin/git.exe').is_file()
                        for arch in ('ucrt64', 'mingw64', 'clangarm64'))):
            return candidate.resolve(strict=True)
    raise ValueError('Configure RBO_PORTABLE_GIT_ROOT with an extracted MinGit distribution or a Git for Windows runtime.')

def warn_stage7_coverage(manifest):
    blocks = manifest.get('compiled_blocks', [])
    if 0x4342A0 not in blocks:
        print('AVISO: la build seleccionada no incluye 004342A0 y puede cerrarse en Stage 7. '
              'Usa Recompile dev build antes de distribuir el Portable.', flush=True)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--build',type=Path,required=True)
    p.add_argument('--destination',type=Path,required=True)
    p.add_argument('--update',action='store_true')
    p.add_argument('--skip-character-export', action='store_true')
    p.add_argument('--product-version')
    p.add_argument('--public-updates', action='store_true')
    p.add_argument('--git-root', type=Path)
    p.add_argument('--game-root',type=Path,default=Path('C:/Decompiler/Projects/RBOOG/Ragnarok Battle Offline OG'))
    a=p.parse_args();root=Path(__file__).resolve().parents[1]
    build=a.build.resolve(strict=True);dest=a.destination.absolute()
    if not build.is_relative_to(root/'out') or dest!=root/'Portable':raise ValueError('Only an ignored local build and the requested Portable folder are allowed')
    if dest.exists()and(dest.is_symlink()or(any(dest.iterdir())and not(dest/'Runtime/portable-runtime.json').is_file())):raise ValueError('Unknown existing portable folder')
    enrollment=None if a.public_updates else update_channel(root,dest)
    git_root = portable_git_root(a.git_root) if enrollment and enrollment[1]['endpoint'] == GITHUB_TESTING_ORIGIN else None
    shared = shared_tester_key(root) if git_root else None
    old_package=read(dest/'portable-package.json')if(dest/'portable-package.json').is_file()else None
    if old_package and not a.update:raise ValueError('Use --update to preserve UserData and refresh a known package')
    old_files={v['path']:v for v in old_package['files']}if old_package else{}
    original=a.game_root.resolve(strict=True)
    manifest=read(build/'build-manifest.json');selection=read(root/'out/launcher/current-build.json')
    launcher_version = tomllib.loads((root / 'Cargo.toml').read_text(encoding='utf8'))['workspace']['package']['version']
    version = a.product_version if a.product_version is not None else manifest.get('product_version', launcher_version)
    if not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', version) or any(
        len(part) > 20 or int(part) > 2**64 - 1 for part in version.split('.')
    ):
        raise ValueError('Invalid product version. Use three numeric components without leading zeros.')
    if digest(original/'rbo.exe')!=manifest['source_sha256']:raise ValueError('Original copy does not match the selected base executable')
    if manifest.get('portable_artifact_version')!=1:raise ValueError('Recompile current code before creating a portable package')
    if manifest['profile']!='title-frame'or manifest['source_data_policy']!='base_stage_scripts_and_stage_select_packed':raise ValueError('Unsupported source policy/profile')
    warn_stage7_coverage(manifest)
    exe=build/'target/debug/rbo-bounded-init.exe'
    if digest(exe)!=manifest['compilation_storage']['executable_sha256']:raise ValueError('Runtime identity mismatch')
    movie=read(root/'out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json')
    if digest(original/'DATA/Movie/opening.mpg')!=movie['source_sha256']:raise ValueError('Selected original movie differs from the prepared movie; regenerate the prepared asset first')
    resources=sorted(path for path in (original/'DATA').rglob('*')
                     if not is_english_patch_override(path.relative_to(original).as_posix()))
    if any(v.is_symlink()for v in resources):raise ValueError('Linked original inputs are not packaged')
    total=sum(v.stat().st_size for v in resources if v.is_file())+movie['asset_bytes']+exe.stat().st_size
    if shutil.disk_usage(root).free<total+512*1024*1024:raise ValueError('Not enough free space to create the portable copy')
    dest.mkdir(exist_ok=True);files=[]

    def register(target,category,sha=None):
        if not target.resolve().is_relative_to(dest.resolve())or target.stat().st_nlink!=1:raise ValueError('Package files must be independent local copies')
        files.append(dict(path=target.relative_to(dest).as_posix(),bytes=target.stat().st_size,sha256=sha or digest(target),category=category))

    def copy(source,relative,category,expected=None):
        source=Path(source);target=dest/relative;target.parent.mkdir(parents=True,exist_ok=True)
        source_hash=expected or digest(source)
        if target.exists():
            target_hash=digest(target)
            if source_hash==target_hash:register(target,category,target_hash);return
            prior=old_files.get(relative)
            if not a.update or not prior or target_hash!=prior['sha256']:raise ValueError('Unknown changed package file preserved: '+relative)
        temporary=target.with_name(target.name+'.portable-copying')
        shutil.copyfile(source,temporary)
        if digest(temporary)!=source_hash:raise ValueError('Copy verification failed: '+relative)
        os.replace(temporary,target)
        register(target,category,source_hash)

    def write(relative,text,category,bom=False):
        target=dest/relative;target.parent.mkdir(parents=True,exist_ok=True)
        if target.exists():
            if target.read_text(encoding='utf-8-sig')==text:register(target,category);return
            prior=old_files.get(relative)
            if not a.update or not prior or digest(target)!=prior['sha256']:raise ValueError('Unknown generated package file preserved: '+relative)
        temporary=target.with_name(target.name+'.portable-copying');temporary.write_text(text,encoding='utf-8-sig'if bom else'utf-8');os.replace(temporary,target);register(target,category)

    launcher_stub=root/'RBO-Rebuilt.exe'
    if not launcher_stub.is_file():launcher_stub=root/'RBO-Native.exe'
    copy(launcher_stub,'RBO-Rebuilt.exe','launcher')
    copy(exe,'Runtime/rbo-bounded-init.exe','runtime',manifest['compilation_storage']['executable_sha256'])
    write('Runtime/portable-runtime.json',json.dumps(dict(schema_version=1,source_sha256=manifest['source_sha256']),indent=2)+'\n','runtime_metadata')
    for source in sorted((build/'image').iterdir()):
        if source.is_file():copy(source,'Runtime/image/'+source.name,'runtime_image')
    for name in ['SystemConfig.cnf','TARanking.sav']:
        copy(build/'local-config'/name,'Runtime/Defaults/'+name,'default_configuration')
    # Only the imported Microsoft VC runtime is app-local; Windows and graphics
    # driver libraries remain supplied by Windows/the user's installed driver.
    copy(Path(os.environ.get('WINDIR','C:/Windows'))/'System32/vcruntime140.dll','Runtime/vcruntime140.dll','vc_runtime')
    for source in resources:
        if source.is_file():copy(source,'GameData/'+source.relative_to(original).as_posix(),'game_data')
    if (original/'rbo.INI').is_file():copy(original/'rbo.INI','GameData/rbo.INI','game_data')
    copy(Path(movie['asset']),'Media/opening.avi','prepared_movie',movie['asset_sha256'])
    ui=portable_ui(root, include_tester_media=True)
    write('scripts/rbo_launcher.ps1',ui,'launcher_script',bom=True)
    for script in ('tester_dialog.ps1','tester_update.ps1','github_testing.ps1',
                   'recompile_dialog.ps1','portable_recompile.ps1','build_cache.ps1','public_update.ps1','product_version_order.ps1'):
        copy(root/'scripts'/script,'scripts/'+script,'launcher_script')
    if not a.public_updates:
        copy(root/'out/update-tools/release/rbo-update.exe','Updater/rbo-update.exe','updater')
    if enrollment:
        key,policy=enrollment
        copy(key,'Updater/update-public.blob','update_public_key')
        write('Updater/update-policy.json',json.dumps(policy),'update_policy')
    if shared:
        copy(shared, "Updater/shared_ed25519", "tester_identity")
        write("Updater/shared_ed25519.pub", TESTER_PUBLIC + " RBO-Testing", "tester_public")
    if git_root:
        for source in sorted(git_root.rglob('*')):
            if source.is_symlink():
                raise ValueError('Portable Git distribution contains a symbolic link')
            if source.is_file():
                copy(source, 'Updater/Git/' + source.relative_to(git_root).as_posix(), 'updater_git')
    copy(root/'scripts/session_process.ps1','scripts/session_process.ps1','launcher_script')
    write('scripts/run_current_test.ps1',(root/'scripts/portable_runner.ps1').read_text(encoding='utf-8-sig'),'launcher_script',bom=True)
    write('Verify-Portable.ps1','''param([switch]$Full)
$ErrorActionPreference='Stop'
$manifest=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'portable-package.json') -Raw -Encoding UTF8|ConvertFrom-Json
foreach($file in $manifest.files){$path=Join-Path $PSScriptRoot $file.path;if(-not(Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -ne $file.bytes){throw ('Archivo incompleto: '+$file.path)};if($Full -or $file.category -in @('runtime','launcher','vc_runtime','updater_git')){if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $file.sha256){throw ('Archivo cambiado: '+$file.path)}}}
Write-Output ('Paquete verificado: '+$manifest.files.Count+' archivos. Los guardados y preferencias son independientes.')
''','verification_script',bom=True)
    changelog = root / 'docs/development/CHANGELOG.md'
    if changelog.is_file():
        copy(changelog, 'CHANGELOG.md', 'notices')
    for name in ['LICENSE','THIRD_PARTY_NOTICES.md']:
        if(root/name).is_file():copy(root/name,name,'notices')
    write('LEEME.txt','''RBO-Rebuilt portable â€” build experimental del juego base

Abre RBO-Rebuilt.exe. No necesitas Python, Rust ni las herramientas de desarrollo.
Requiere Windows 11 de 64 bits y un controlador compatible con la API elegida.

Copia esta carpeta completa al pendrive o a otra ubicacion. No basta con copiar
el EXE. Las rutas se calculan al iniciar y se adaptan a la letra de la unidad.

UserData contiene tus preferencias y partidas; conserva esta carpeta al actualizar.
Puedes activar o desactivar los logs en el launcher. Las sesiones con logs se guardan en carpetas separadas dentro de UserData/logs.zip y las copias de partidas en UserData/SaveBackups.
'''+('Select Check for Updates to find new versions on https://github.com/D4rkFl4sh/RBO-Rebuilt/releases.\n'
     'Keep your UserData when installing a new version.' if a.public_updates else
     'Legacy private updates require the included Git client and Windows OpenSSH.')+'''
El launcher permite elegir resolucion, controles, volumen, modo de ventana y pausa.
Para4:3 directo, desactiva16:9 nativo y selecciona, por ejemplo,1280x960.

GameData contiene una copia personal de tus recursos originales. El juego que
se ejecuta es la base local o su actualizacion verificada. No se incluye ni
se ejecuta el rbo.exe original. El opening validado esta en Media/opening.avi.
Vulkan es la API predeterminada. Tambien puedes elegir Direct3D 11 en el launcher.
Ambas permiten resolucion nativa,16:9 y los modos de pantalla disponibles.
Direct3D9 es experimental y usa Windowed/4:3 interno640x480.
Este paquete personal con recursos originales no es el repositorio distribuible.

Verify-Portable.ps1 permite comprobar la copia; con -Full verifica todos los SHA256.
La validacion visual y de funcionamiento en el segundo equipo queda pendiente.
''','instructions')
    mutable=[]
    def usercopy(source,relative):
        source=Path(source);target=dest/'UserData'/relative;target.parent.mkdir(parents=True,exist_ok=True);
        if not target.exists():shutil.copyfile(source,target)
        if target.stat().st_nlink!=1:raise ValueError('User data copy failed')
        mutable.append(dict(path=target.relative_to(dest).as_posix(),sha256=digest(target),bytes=target.stat().st_size))
    seed_gallery(root, usercopy)
    preferences = dest/'UserData/settings.json'
    if not preferences.exists():
        preferences.parent.mkdir(parents=True, exist_ok=True)
        defaults = dict(resolution='1024x768', native_widescreen=False, window_mode='windowed',
                        controls=read(root/'scripts/default_player1_controls.json'),
                        keep_aspect_ratio=True, volume_percent=100, graphics_api='vulkan',
                        pause_on_focus_loss=False, enable_logs=True)
        with preferences.open('x', encoding='utf-8') as file:
            json.dump(defaults, file, indent=2)
            file.write('\n')
    usercopy(preferences, 'settings.json')
    completed=sorted((root/'out/manual-tests').glob('*/completion.json'),key=lambda p:p.stat().st_mtime,reverse=True)
    for name in ['SystemConfig.cnf','TARanking.sav']:
        source=build/'local-config'/name
        for finished in completed:
            candidate=finished.parent/'configuration'/name
            if candidate.is_file()and candidate.stat().st_size==source.stat().st_size:source=candidate;break
        usercopy(source,'Configuration/'+name)
    # Existing portable characters belong to that user; updates preserve them.
    export_characters = not a.skip_character_export and (
        old_package is None or old_package.get('export_development_characters', True)
    )
    if export_characters:
        for name,source in character_exports(root/'out/launcher/characters',dest/'UserData/Configuration'):
            usercopy(source,'Configuration/'+name)
    for category,pattern in [('gallery','gamecg*.cg')]:
        for source in sorted((root/'out/launcher'/category).glob(pattern)):
            if source.is_file():usercopy(source,'Configuration/'+source.name)
    from replay_profile import export_files
    replay_profile=root/'out/launcher/replays'
    if replay_profile.is_dir():
        replay_files=export_files(replay_profile)
        slots={name[6:8]for name,_ in replay_files}
        for slot in slots:
            pair=[dest/'UserData/Configuration'/('replay'+slot+'.'+ext)for ext in ['rep','sim']]
            if any(p.exists()for p in pair)and not all(p.exists()for p in pair):raise ValueError('Unpaired portable replay preserved: '+slot)
        for name,source in replay_files:usercopy(source,'Configuration/'+name)
    package=dict(schema_version=1,product_version=version,launcher_version=launcher_version,graphics_api_version=manifest.get('graphics_api_version',0),source_build=build.relative_to(root).as_posix(),personal_copy=True,source_sha256=manifest['source_sha256'],source_data_policy=manifest['source_data_policy'],runtime_sha256=digest(exe),opening_bytes=movie['asset_bytes'],opening_sha256=movie['asset_sha256'],backend='Vulkan',available_backends=(['vulkan','d3d9','d3d11','opengl'] if manifest.get('graphics_api_version',0)>=3 else ['vulkan','d3d9','d3d11'] if manifest.get('graphics_api_version',0)>=2 else ['vulkan','d3d9']),files=files,initial_user_files=mutable,selected_development_build=selection['build'],game_executed=False,manual_acceptance='pending user')
    package['export_development_characters'] = export_characters
    if a.public_updates:
        package['update_channel'] = 'github_releases'
    (dest/'portable-package.json').write_text(json.dumps(package,indent=2)+'\n',encoding='utf-8')
    actual=sum(p.stat().st_size for p in dest.rglob('*')if p.is_file())
    print(json.dumps(dict(portable=str(dest),bytes=actual,gb=actual/1e9,gib=actual/1024**3,immutable_files=len(files),user_files=len(mutable),runtime_sha256=package['runtime_sha256'],game_executed=False)))


if __name__=='__main__':main()
