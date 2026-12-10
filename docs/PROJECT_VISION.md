# RBO Native — Visión y objetivos

Decisiones de producto confirmadas por el usuario el 2026-11-22.
Este documento define el destino del proyecto; no declara funciones implementadas.
Sustituye las decisiones anteriores incompatibles sobre glitches, versiones,
idiomas y mods. Los acuerdos que no contradice permanecen vigentes.

## Propósito

Reconstruir Ragnarok Battle Offline de forma nativa en Rust para hardware y
software modernos, utilizando los archivos de una copia identificada del usuario.
Conservar la jugabilidad: mecánicas, física, combate, colisiones, comportamiento
de personajes y enemigos, progresión y reglas del juego.

La estrategia vigente es traducción estática a Rust compilado y servicios de
plataforma modernos. El ejecutable original es entrada de construcción, no el
proceso de juego ni un respaldo que ejecute o interprete instrucciones x86.
El estado interno de 32 bits y los scripts del juego son conceptos distintos de
ejecutar instrucciones x86 originales. La viabilidad completa requiere pruebas.

## Entregas

| Versión | Resultado exigido |
|---|---|
| v0.5.0 | Primera sección jugable del base; permite probar controles, comportamiento y diferencias/glitches frente a la referencia. No exige expansiones. |
| v0.7.0 | Alfa/beta del base con todos sus personajes, escenarios, jefes y finales accesibles; pruebas para descubrir errores y problemas de compatibilidad. No significa ausencia de fallos. |
| v1.0.0 | Base y Ex1/Ex2/Ex3 completos, con fidelidad funcional, estabilidad y cobertura verificadas en el alcance declarado; sistema de idiomas descrito abajo. |

Las versiones no equivalen a porcentajes ni a fechas prometidas. Fases y versiones
son dimensiones distintas: una entrega puede reunir trabajo de varias fases.
El usuario considera hacer público el repositorio alrededor de v0.7.0 para ampliar
las pruebas y recibir logs de distintos equipos. La publicación requiere una
decisión explícita posterior; este acuerdo no autoriza subir archivos ni mensajes.

## Fidelidad y glitches

La prioridad es que la jugabilidad sea fiel, sin exigir reproducir todos los
glitches. Evaluarlos individualmente desde v0.5.0 y registrar el comportamiento
original, su efecto y la decisión adoptada. No confundir un fallo del port con
un glitch nativo ni usar esta flexibilidad para alterar arbitrariamente las reglas.
No se ha aprobado una política automática de corregir todos los bugs originales.

Conservar la lógica temporal aunque cambie la presentación. La relación entre
dibujo, cálculo, entradas y audio se resuelve con evidencia, no suponiendo FPS.
Omitir el aviso antiguo de actualización, conservando la secuencia acordada.

## Modernización

- Windows 11 x86-64 como primer objetivo; otras plataformas quedan para después.
- Resoluciones modernas; Windowed, Fullscreen exclusivo y Borderless Fullscreen.
- Teclado y mandos Xbox, PlayStation, Nintendo y genéricos, con compatibilidad
  declarada por modelos y pruebas, sin prometer todo dispositivo existente.
- Tres jugadores locales y combinaciones de teclado/mandos; pausa automática
  ante desconexión de mando y recuperación tras reconexión.
- Launcher con resolución, controles e inicio directo del ejecutable construido.
- Configurar controles, audio y gráficos dentro del juego es deseable, no una
  condición obligatoria de v1.0.0.
- Guardados y replays forman parte del alcance; la interoperabilidad con formatos
  originales debe investigarse. Importar guardados originales es conveniente.

## Idiomas, diálogos y tipografía

v1.0.0 debe incluir japonés original y un sistema nativo para modificar, agregar,
importar y exportar diálogos/traducciones. No se exige otra traducción completa.
Usar primero la fuente original y comprobar sus caracteres reales. Si faltan,
evaluar entonces otra fuente conservando el estilo; la cobertura latina completa
no está verificada. Investigar codificación, maquetación y recursos modificados
de la copia antes de declarar una referencia japonesa íntegra.

## Mods y separación del núcleo

Es deseable admitir categorías de idiomas, gráficos, sonidos e interfaz, según
la funcionalidad alcanzada. El sistema completo puede posponerse si complica
v1.0.0; esto no elimina el requisito mínimo de idiomas y diálogos anterior.
Los mods admitidos son cosméticos o superficiales. No deben modificar código
del juego, hitboxes, daño, estadísticas, física, IA, reglas o lógica del núcleo.
Una extensión de archivo no demuestra que su contenido sea solo cosmético:
separar y validar los datos utilizados por la presentación y por la simulación.

## Copia original, construcción y distribución

La instalación original permanece intacta y de solo lectura. Generar un build
local separado, reproducible desde una copia identificada y herramientas fijadas.
El usuario aporta ejecutables, assets, música, fuentes y demás datos originales;
el repositorio distribuye herramientas propias, no el juego ni sus derivados.
Mantener configuración, guardados y resultados fuera de la instalación fuente.
Herramientas descargadas: `C:\Decompiler\Projects\tools`.

## Desarrollo y aceptación

El usuario dirige el proyecto, prueba jugabilidad/configuración/presentación y
aporta feedback. El asistente implementa, investiga y documenta cada cambio.
Usar logs, entradas reproducibles y vídeos con audio para comparar comportamientos;
no considerar esas capturas por sí solas una prueba de fidelidad total.
Las capturas/datos derivados permanecen locales; compartir logs requiere una acción
del usuario, con información de hardware/software pertinente y revisión de datos.
Online no forma parte del alcance actual. No introducir cambios de reglas como mods.

## Referencias aportadas por el usuario

- [wolf3d-x64](https://github.com/mkalkhoven-po/wolf3d-x64)
- [overbright](https://github.com/j0braun/overbright)
- [th04](https://github.com/N0zoM1z0/th04)
- [rea](https://github.com/morluto/rea)
- [rust-anything](https://github.com/erkamyaman/rust-anything)
- [DDHM-Recomp](https://github.com/Syncr0ndi/DDHM-Recomp)

Son referencias para evaluar; no implica adoptar código, licencias o garantías.

## Documentos relacionados

- [Especificación](PROJECT_SPECIFICATION.md).
- [Fases y aceptación](development/PROJECT_PHASES.md).
- [Progreso por hitos](development/PROJECT_PROGRESS.json).
- [Checkpoint de F3](development/F3_CHECKPOINT.md).
- [Bitácora](development/CHANGELOG.md).
- [Estrategia AOT](architecture/decisions/ADR-0003-bounded-rust-aot.md).
