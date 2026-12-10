# Herramientas locales

Actualizado: 2026-11-16. Por instrucción del usuario, las herramientas descargadas
se guardan en `C:\Decompiler\Projects\tools`, separadas del proyecto y de OG.
Raíz usada: `C:\Decompiler\Projects\tools\rbo-native`.

| Carpeta bajo esa raíz | Herramienta/origen | Versión fijada y uso |
|---|---|---|
| rust | Distribución oficial Rust, instalación trasladada de out/toolchain | 1.100.0; Cargo/Rustup, compilación del proyecto |
| theseus | https://github.com/evmar/theseus | 33ca29dc44cb914f7443aa5df90e8081820d1f67; candidato Rust |
| pcrecomp | https://github.com/sp00nznet/pcrecomp | 837e037f4cde5f077e47033875df48d224185a01; candidato C |
| python | Venv del Python local; paquetes de PyPI | capstone 5.0.7, pefile 2024.8.26, unicorn 2.1.4 |
| sdl3/SDL3-3.4.20 | Desarrollo VC oficial libsdl-org/SDL | 3.4.20; enlace de Theseus |
| downloads | Archivo SDL3 y sdl3-source.json | URL, versión y SHA-256 verificado |
| pip-cache | Caché de paquetes de evaluación | No se distribuye con RBO Native |

SDL3 ZIP: `https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-devel-3.4.20-VC.zip`.
SHA-256: `1ec3009655ee37b1f73e52b3b120acc5afd8abaf9532f3303b1bf1dfe91b5969`,
coincide con el digest del release. No se ha adoptado SDL3 como backend del producto.

GCC ya existente: `C:\Decompiler\Projects\tools\w64devkit\w64devkit\bin\gcc.exe`.
No se descargó un compilador C adicional. Las dependencias transitivas Cargo de la
evaluación se guardan en rust/cargo y sus locks en las respectivas compilaciones.

Los clones sparse excluyen ejemplos/out que puedan contener juegos. Adaptación local
de Theseus: retirar miembros `out/` del workspace Cargo.toml para compilar sin esos
ejemplos; el código del traductor/runtime no se modificó. pcrecomp no fue modificado
manualmente; Python puede crear caché __pycache__ al importar su módulo.

`scripts/dev.ps1` prefiere esta instalación Rust, con fallback al antiguo out/toolchain
y finalmente PATH. El harness configura Cargo/Rustup y el enlace/DLL de SDL3 solo para
sus subprocesos; no modifica el PATH permanente de Windows.

Los candidatos no se incorporaron al workspace ni se redistribuyen. Antes de adoptar
o distribuir uno, se deben registrar licencias, dependencias y avisos aplicables.
Los resultados de esta evaluación están en `TRANSLATOR_COMPARISON.md`.

Evaluación x87 posterior: rustc_apfloat 0.2.3+llvm-462a31f5a5ab, bitflags 2.13.2
y smallvec 1.16.5 se descargan en la caché Cargo externa indicada. Cargo.lock fija
versiones/checksums; licencias retenidas en third_party/licenses. El crate propio
rbo-x87-experiment es un componente experimental, no un backend definitivo.

Puente nativo Windows: windows-sys 0.61.2 y windows-link 0.2.1, desde el registro
Cargo oficial, misma caché externa; notices MIT/Apache y checksums conservados.
La ventana del ejemplo es message-only y no contiene ni ejecuta archivos de RBO.
