# Estado vigente — F3 completa15/15 (2026-11-23)

I4 y S4 aceptados; cierre en F3_ACCEPTANCE.md/F3_ACCEPTANCE_RESULTS.json.
Build engine-i4-final-20261123-001,288 funciones, corte439D10;104 Rust/10 Python,
prueba nativa local de PCM y33 casos de integración correctos, con rechecks
finales3+3 tras corregir retorno de fallo de creación de hilos. Fuente183
archivos sin cambios frente al checkpoint anterior. Jugabilidad0; F4 pendiente.

Los estados que siguen son históricos y sus pendientes quedan supersedidos por
la aceptación final; no se deduce de ellos que se haya iniciado el juego.

Estado vigente — S4 aceptado 2026-11-23: **F3 14/15**, proyecto34/100; I4
pendiente. 102 Rust/10 Python pasan. Worker PCM hasta EOF y50 ciclos fuente
en la misma VM verificados; ningún título o juego visible. Próxima composición
en una misma sesión de ventana/gráficos y audio fuente. Véanse checkpoint y
aceptación; las cifras/pendientes anteriores son estados históricos.

Estado vigente — 2026-11-23: desarrollo activo, **F3 13/15**. Las reservas e
instrucciones actuales están en PROJECT_PROGRESS.json y F3_CHECKPOINT.md; no
mostrar porcentajes de uso. Los estados de detención que siguen son históricos.

Buffers PCM secundarios y notificaciones STOP comprobados en Windows con
fixture silenciosa propia; la cola fuente de consulta/cierre pasa referencia x86.
Se valida ahora 418490 completo con worker 417F20. Constructor/refill de
streaming, recursos de audio compartidos e I4/S4 siguen pendientes. Sin juego.

Desarrollo detenido con1% disponible en cincohoras (99% usado),31%semanal usado.
F3 **13/15**, no completa. 95Rust/10Python pasan; checkpoint de cierre vigente en
F3_CHECKPOINT.md, I4/S4 pendientes. No título ni juego visible.

Checkpoint vigente2026-11-23: **13/15**. SharedMachine yfronteraCreateThread
source417F20 ya conectados, pruebas decola fuente/workerterminal/ventana propia;
constructor/streaming/COMaudio/cierre real ycomposiciónI4/S4 pendientes. 94Rust.
Se prepara cierre porreserva1% decuota. VerF3_CHECKPOINT.md para estado exacto.

Estado vigente: I3 aceptado2026-11-23; F3 **13/15**. Dispositivos preparados,
normal3/3 yfallos controlados18/18, Release propios0. PendientesI4/S4.
Las secciones de evidencia anteriores conservan sus limitaciones de ese momento.

# F3 — Estado de integración



Desarrollo reanudado por el usuario; reserva de cuota1% en cinco horas. **F3
13/15 (87%)**, proyecto33/100, jugabilidad0%. Criterios enF3_SERVICE_ACCEPTANCE.md
yF3_CPU_ACCEPTANCE.md. No se puntúan funciones/archivos/tests.

## Corte vigente

- engine-graphics-faults-20261123-001:279 funciones,0x439D10; replay3/3.
  D16 enumerado/superficieZDirectDraw adjunta; dispositivo9 real640x480;
  seis formatosRGB y dos texturas9 temporales256x256 para máscaras fuente16bpp.
  DLLsSystem32, identidades propias; creación/liberación/formatos contrastados
  conSDKx86/x64. BackendDDraw7 nativo no ofreceD3D7/texturas en estehost64;
  adaptación explícitaADR-0005. NoLock/upload/dibujo/presentación/juego.
- Transformaciones yviewport iniciales contrastados conSDKx86/x64/readback nativo.
- D16 adjunto nativo9 yreinicio de stencil/textura contrastados conSDKx86/x64.
- Pendientes: estados gráficos restantes (perspectiva,mezcla,samplers);
  integración final/fallos/limpieza yworker. No se concedeI3/I4/S4.

## Evidencia previa




- engine-window-clipper-20261123-001:259 funciones,0x40DC30; replay3/3.

  Ventana propia, superficie principal y búfer640x480, color-key, descriptores y

  recorte de ventana preparados. Sin cambio exclusivo de monitor ni presentación.

- API nativaD3D7 no disponible en estehostx64 (80004002). ADR-0005 documenta

  adaptación de enumeración sobreD3D9 real, selectores conservadores y diagnóstico

  explícito. Creación de dispositivo/render aún pendientes; no éxito fingido.

- Superficies verificadas contra SDKx86/x64;307.200 píxeles negros por arquitectura

  en referencia independiente. Estado fuente y callbacks pasan los tres replays.

- Tablas80bits:12.960 valores contra Cx86/x64; SHR8:16.384 casos contra hardware.

- Ranking local y recursos del inicio verificados; ocho fondos localizados,

  GetVersion2 y aviso antiguo omitido según decisión aprobada. No se dibujan fondos.

-80 Rust y10 Python pasan; auditoría graphics-20261123-001 sin cambios aOG.

- I3/I4/S4 pendientes, F3 12/15 y proyecto33/100. No título/audio/jugabilidad.

  Continuación: formatos de profundidad, dispositivo y composición/hilos reales;

  detalles, comandos y límites en F3_CHECKPOINT.md.



Los apartados siguientes conservan la progresión histórica; no sustituyen este corte.



## Evidencia por cortes previos



El constructor propio Rust/iced-x86 emite bloques AOT del prefijo de aplicación,

imagen PE inerte con IAT apuntando a stubs propios, permisos/BSS, pila/TEB y arena

guest32. No ejecuta bytes originales ni carga el EXE original como proceso.

build_initialization.ps1 genera, resuelve lock offline, formatea, compila --locked

y ejecuta un probe. Los cuerpos y datos derivados quedan bajo out ignorado.



El corte 0x46DBD0→antes de 0x46DC94 copia command line y limpia 2.000 entradas.

Diez casos (cinco longitudes por tabla limpia/sucia) coinciden con referencia

aislada en registros/flags/pila/memoria/calls; diez más pasan con las tres APIs

Windows reales. La referencia usa contratos explícitos y asignación exitosa, no

reproduce internamente Windows ni los fallos complejos de operator-new.



El perfil PAC traduce el lector real 0x4229E0 y wrappers de I/O. Los doce PAC y

un archivo ausente coinciden con la referencia; son directorios, no payloads.

GetFileSize del oráculo usa fstat para conservar la posición. Se verifican además

8.784 vectores enteros sintéticos y dos pruebas nativas de QPC/QPF/timeGetTime.



El procedimiento 0x46DD70 se traduce en un perfil separado: 1.131 casos coinciden

en efectos definidos con slots vacíos. Se retienen 45 diferencias de AF indefinido

en el informe, sin convertir la elección del oráculo en requisito x86. Cinco

mensajes escalares llegan desde una ventana message-only propia al callback real

AOT y retornan por DefWindowProcA; se conserva estado de CPU interrumpido.

Servicios suspenden ejecución para liberar préstamos antes de Windows. El perfil

application-window alcanza 0x46DCDC: RegisterClass/CreateWindow y callbacks reales,

20 por caso, profundidad máxima 3. Tres replays de los argumentos/resultados

nativos coinciden con x86 en efectos definidos. Estructuras de creación solo se

reenvían mediante referencias opacas no mapeadas; no hay marshaling general.



El perfil timer-gates traduce doce funciones, incluidos helpers enteros de 64 bits.

49/49 casos pasan con QPC/fallback y wrap, flujo entero x86 y FPU hardware. La

secuencia FILD i32/FIDIV i32/FSTP f32 coincide en 6.516/6.516 casos hardware con

PC24/53/64, RC4, representación80, status/C1/TOP/control. No se presupone frecuencia

de simulación ni control efectivo del CRT; falta integrarlos al motor real.



Se cierra el bloque de cinco puntos para este contexto acotado. Los bloques de

cuatro/cuatro siguen abiertos: handlers registrados, COM/objetos, resolución

completa, hilos/sincronización y extensión del inicio. CRT/SEH y x87 general son

límites visibles, no éxitos implícitos. Integración propia: 32 tests Rust y 10 Python.



No es arranque hasta título ni soporte de todos los opcodes, CRT/SEH, COM o hilos.

La aceptación de F3 exige ampliar estas pruebas y resolver los contratos del corte.





Extensión posterior al bloque CPU: el prefijo compuesto llega hasta 0x46DD19,

antes del motor 0x439B60, con foco/actualización, semilla de calendario y bombeo

MSG28. Tres replays pasan en pre-engine-differential-001; calendario aislado

28/28. Invocaciones de host identificadas individualmente conservan el árbol de

reentrada aun cuando se repite el mismo import. Las referencias de mensajes de

ventanas auxiliares son opacas y solo se reenvían en este corte. No hay COM ni

motor/título todavía. Recuento auditado actual: 32 tests Rust (29 al aceptar CPU).





Último checkpoint: engine-prefix-001 alcanza 0x439B8E con COM y parámetros

iniciales; 3/3 replays pasan. Último workspace: 33 pruebas Rust correctas.

Reanudación autorizada; ver F3_CHECKPOINT.md.





Actualización de la reanudación: engine-config-002 llega a 0x439BCE después de

lectores y aplicación inicial de parámetros. SystemData 24/24, configuración

18/18, ambos válidos integrados 3/3. Workspace actual 35 tests Rust; fmt aplicado

y comprobado. El contrato propio de liberar memoria temporal no reproduce el

allocator CRT; no hay reutilización y los accesos liberados fallan explícitamente.

No hay título/jugabilidad. Registro del handler 0x438D70 y objetos aún pendientes.

F3 sigue 7/15; global 27/100. Checkpoint y changelog contienen artefactos/límites.



Detalle de lectores y siguiente frontera IME: ../reverse-engineering/SYSTEM_CONFIGURATION.md.





Estado más reciente (sustituye los límites históricos del prefijo anterior): IME

atravesado, registro 0x438D70 alcanzado hasta 0x439BF8; handler parcial comprobado

con 72 casos y seis mensajes nativos. Workspace 37 pruebas Rust y 10 Python pasan.

Próximo: recurso icono 101 / WM_SETICON, ramas de handler y objetos aún pendientes.

F3 7/15 (47%), global 27%, jugable 0%. Ver checkpoint y bitácora 040/041.

