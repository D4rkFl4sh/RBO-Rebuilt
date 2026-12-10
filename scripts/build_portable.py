"""Assemble a personal portable package; original data is read-only input."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil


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

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--build',type=Path,required=True)
    p.add_argument('--destination',type=Path,required=True)
    p.add_argument('--update',action='store_true')
    p.add_argument('--game-root',type=Path,default=Path('C:/Decompiler/Projects/RBOOG/Ragnarok Battle Offline OG'))
    a=p.parse_args();root=Path(__file__).resolve().parents[1]
    build=a.build.resolve(strict=True);dest=a.destination.absolute()
    if not build.is_relative_to(root/'out') or dest!=root/'Portable':raise ValueError('Only an ignored local build and the requested Portable folder are allowed')
    if dest.exists()and(dest.is_symlink()or(any(dest.iterdir())and not(dest/'Runtime/portable-runtime.json').is_file())):raise ValueError('Unknown existing portable folder')
    old_package=read(dest/'portable-package.json')if(dest/'portable-package.json').is_file()else None
    if old_package and not a.update:raise ValueError('Use --update to preserve UserData and refresh a known package')
    old_files={v['path']:v for v in old_package['files']}if old_package else{}
    original=a.game_root.resolve(strict=True)
    manifest=read(build/'build-manifest.json');selection=read(root/'out/launcher/current-build.json')
    if digest(original/'rbo.exe')!=manifest['source_sha256']:raise ValueError('Original copy does not match the selected base executable')
    if manifest.get('portable_artifact_version')!=1:raise ValueError('Recompile current code before creating a portable package')
    if manifest['profile']!='title-frame'or manifest['source_data_policy']!='base_stage_scripts_and_stage_select_packed':raise ValueError('Unsupported source policy/profile')
    exe=build/'target/debug/rbo-bounded-init.exe'
    if digest(exe)!=manifest['compilation_storage']['executable_sha256']:raise ValueError('Runtime identity mismatch')
    movie=read(root/'out/f4-startup/opening-clock-asset-20261125-001/asset-manifest.json')
    if digest(original/'DATA/Movie/opening.mpg')!=movie['source_sha256']:raise ValueError('Selected original movie differs from the prepared movie; regenerate the prepared asset first')
    resources=sorted((original/'DATA').rglob('*'))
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

    copy(root/'RBO-Native.exe','RBO-Native.exe','launcher')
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
    ui=(root/'scripts/rbo_launcher.ps1').read_text(encoding='utf-8-sig')
    needle="$store=Join-Path $root 'out/launcher'"
    if ui.count(needle)!=1:raise ValueError('Launcher storage contract changed')
    ui=ui.replace(needle,"$store=Join-Path $root 'UserData'")
    start=ui.index('$results.Add_Click({');end=ui.index('$script:process=$null',start)
    ui=ui[:start]+'''$results.Add_Click({if(-not $logs.Checked){$status.Text='Los logs estan desactivados.';return};$p=Join-Path $store 'last-result.path';if(Test-Path -LiteralPath $p){$folder=Join-Path $root ([IO.File]::ReadAllText($p).Trim());if(Test-Path -LiteralPath $folder){Start-Process explorer.exe -ArgumentList ('"'+$folder+'"')}else{$status.Text='No hay registros en esta ubicacion.'}}else{$status.Text='Todavia no hay una prueba terminada.'}})
'''+ui[end:]
    write('scripts/rbo_launcher.ps1',ui,'launcher_script',bom=True)
    copy(root/'scripts/session_process.ps1','scripts/session_process.ps1','launcher_script')
    write('scripts/run_current_test.ps1',(root/'scripts/portable_runner.ps1').read_text(encoding='utf-8-sig'),'launcher_script',bom=True)
    write('Verify-Portable.ps1','''param([switch]$Full)
$ErrorActionPreference='Stop'
$manifest=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'portable-package.json') -Raw -Encoding UTF8|ConvertFrom-Json
foreach($file in $manifest.files){$path=Join-Path $PSScriptRoot $file.path;if(-not(Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -ne $file.bytes){throw ('Archivo incompleto: '+$file.path)};if($Full -or $file.category -in @('runtime','launcher','vc_runtime')){if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $file.sha256){throw ('Archivo cambiado: '+$file.path)}}}
Write-Output ('Paquete verificado: '+$manifest.files.Count+' archivos. Los guardados y preferencias son independientes.')
''','verification_script',bom=True)
    for name in ['LICENSE','THIRD_PARTY_NOTICES.md']:
        if(root/name).is_file():copy(root/name,name,'notices')
    write('LEEME.txt','''RBO-Native portable — build experimental del juego base

Abre RBO-Native.exe. No necesitas Python, Rust ni las herramientas de desarrollo.
Requiere Windows 11 de 64 bits y un controlador compatible con la API elegida.

Copia esta carpeta completa al pendrive o a otra ubicacion. No basta con copiar
el EXE. Las rutas se calculan al iniciar y se adaptan a la letra de la unidad.

UserData contiene tus preferencias y partidas; conserva esta carpeta al actualizar.
Puedes activar o desactivar los logs en el launcher. Los registros estan en UserData/Logs y las copias de partidas en UserData/SaveBackups.
El launcher permite elegir resolucion, controles, volumen, modo de ventana y pausa.
Para4:3 directo, desactiva16:9 nativo y selecciona, por ejemplo,1280x960.

GameData contiene una copia personal de tus recursos originales. El juego que
se ejecuta es Runtime/rbo-bounded-init.exe, compilado en Rust; no se incluye ni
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
    usercopy(root/'out/launcher/settings.json','settings.json')
    completed=sorted((root/'out/manual-tests').glob('*/completion.json'),key=lambda p:p.stat().st_mtime,reverse=True)
    for name in ['SystemConfig.cnf','TARanking.sav']:
        source=build/'local-config'/name
        for finished in completed:
            candidate=finished.parent/'configuration'/name
            if candidate.is_file()and candidate.stat().st_size==source.stat().st_size:source=candidate;break
        usercopy(source,'Configuration/'+name)
    # Existing portable characters belong to that user; updates preserve them.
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
    package=dict(schema_version=1,graphics_api_version=manifest.get('graphics_api_version',0),source_build=build.relative_to(root).as_posix(),personal_copy=True,source_sha256=manifest['source_sha256'],source_data_policy=manifest['source_data_policy'],runtime_sha256=digest(exe),opening_bytes=movie['asset_bytes'],opening_sha256=movie['asset_sha256'],backend='Vulkan',available_backends=(['vulkan','d3d9','d3d11'] if manifest.get('graphics_api_version',0)>=2 else ['vulkan','d3d9']),files=files,initial_user_files=mutable,selected_development_build=selection['build'],game_executed=False,manual_acceptance='pending user')
    (dest/'portable-package.json').write_text(json.dumps(package,indent=2)+'\n',encoding='utf-8')
    actual=sum(p.stat().st_size for p in dest.rglob('*')if p.is_file())
    print(json.dumps(dict(portable=str(dest),bytes=actual,gb=actual/1e9,gib=actual/1024**3,immutable_files=len(files),user_files=len(mutable),runtime_sha256=package['runtime_sha256'],game_executed=False)))


if __name__=='__main__':main()
