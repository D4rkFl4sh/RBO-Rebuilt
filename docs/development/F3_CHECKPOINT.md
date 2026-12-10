# Checkpoint final — F3 completa (2026-11-23)

**F3 15/15**, proyecto35/100 por hitos; jugabilidad0. I4 y S4 aceptados para
el alcance acotado de F3. Desarrollo detenido al completar el encargo de F3.
No se ha comenzado F4. Reservas y silencio de cuota conservados para futuras
continuaciones; no hay automatización periódica.

- Cierre formal: F3_ACCEPTANCE.md y F3_ACCEPTANCE_RESULTS.json. Bitácora164–165.
- Build final verificado: out/f3-init/engine-i4-final-20261123-001,288 funciones,
  corte439D10. Cargo toolchain1.100.0.104 Rust/10 Python y prueba nativa de audio
  pasan; formato comprobado. Auditoría183 originales coincide con checkpoint.
- I4: prefijo y PCM fuente en misma VM/ventana/dispositivos, callbacks del
  WndProc fuente durante worker, EOF y limpieza.15 casos compuestos+18 de
  fallo gráfico correctos; revisión final de CreateThread y rechecks3+3 pasan.
- S4: constructor/fallos/worker/Stop contra x86;50 pistas en una VM cierran150
  eventos/50 hilos,98 interfaces anteriores más cleanup[0,0,0], tres slots COM,
  CPU/memoria restauradas. DLL/buffer/eventos con propiedad compartida y retiro
  de stack/TEB al salir. Fallo Win32 de creación devuelve NULL/LastError real.
- Sin título, dibujo/presentación o jugabilidad. Fixtures PCM propias con volumen
  mínimo; no audio del juego ni prueba perceptual/tiempo idéntico. Límites y
  diferencias D3D7→9/FOB/aviso están en aceptación y ADRs. No afirmar contador
  global de handles constante: el SDK independiente también presenta variación.

Siguiente trabajo, cuando el usuario continúe: **F4**, desde439D10 hacia título
real y secuencia visual/audio, primer launcher y pruebas visuales del usuario.
Mantener copia OG de sólo lectura, derivados en out ignorado y ningún repositorio
publicado sin autorización. Avisos14/15 y15/15 registrados; no repetirlos.

Las secciones siguientes son historial de continuidad y no representan pendientes
actuales de F3. No reabrir puntos sin una regresión comprobada.

## S4 aceptado — continuación de I4 (2026-11-23)

**F3 14/15**, proyecto34/100, jugabilidad0. S4 aceptado con el alcance documentado
en F3_SERVICE_ACCEPTANCE; **sólo I4 pendiente**. Desarrollo activo, reservas
vigentes en PROJECT_PROGRESS.json; no informar porcentajes de uso.

Build engine-s4-closure-20261123-001 verificado,288 funciones/corte439D10.
50 ciclos fuente en la misma VM/raíz/archivo/clase pasan:150 eventos y50 hilos
cerrados BOOL1,98 interfaces previas más cleanup [0,0,0], tres slots COM,
CPU/memoria restauradas. Source constructor normal/cuatro fallos/worker EOF/
Stop y creación contrastados contra x86. 102 Rust/10 Python; originales183
coinciden con source-audit-thread-final-001. Ver informes s4-final-* y bitácora.

I4 próximo: ejecutar el prefijo real hasta439D10 y luego el audio fuente en la
**misma sesión nativa**, manteniendo dispositivos/ventana y usando callbacks
del WndProc fuente durante el worker. Aislar archivo PCM propio con namespace
que no colisione con archivos originales/configuración. Probar también fallos
de constructor sobre esa composición y limpieza conjunta. No dar punto sólo
por las comprobaciones aisladas: prueba preliminar I4 ya pasó3+3 y ctor.

S4 no es audio completo del juego ni exactitud temporal/perceptual; limitaciones
expresas en aceptación. Counter global de handles variable incluso en SDK: no
reclasificar el ensayo fallido como estabilidad global. No más automatizaciones.
Aviso14/15 se registra una vez;15/15 sólo tras aceptar I4. No iniciar F4 sin
concluir F3 en este encargo. Original/derivados/publicación conservan políticas.

## Constructor de audio completo — validación 2026-11-23

**Desarrollo activo, F3 13/15**. Reservas vigentes en PROJECT_PROGRESS.json;
no informar cuota. Constructor 418080, fills iniciales417C50, Play418380 y
Stop418490 pasan con lector PCM propio silencioso. Oráculo source-constructor-
differential-20261123-001 compara descriptor/GUID/eventos/ABI/bytes/CPU/flags/
pila/estructuras con x86 aislado y respuestas Windows observadas. No equivale
a validación de audio del juego. Build engine-audio-constructor-20261123-003
verificado, 288 funciones/corte normal439D10; 101 pruebas Rust pasan, más prueba
local explícita de PCM/Lock contiguo/envuelto y STOP tras cerrar evento guest.

Puntos pendientes I4/S4: **recarga continua en worker**, recursos COM de audio
compartidos con vida sincronizada, errores/fin de pista y composición final.
NativeHost del worker aún no recibe el registro COM: no activar callbacks de
mitades mientras no esté conectado. El constructor sólo llena las dos mitades
en el hilo principal, reproduce PCM cero y se detiene inmediatamente.

Stress de Stop50: contador global de handles191→193, ensayo fallido conservado.
El fixture C SDK independiente también varía175..193, por lo que no basta ese
contador para atribuir fuga. No afirmar estabilidad global hasta aislarla.
init_runner ahora tiene muestras por ciclo, todavía sin build nuevo de esa
variante de stress hasta constructor-001 y posteriores (comprobar manifest).

Sombra de audio7B000000: una sola Lock activa, máximo2MiB, copia guest y
Unlock exacto, unmap tras éxito. No punteros nativos en guest. Release durante
Lock se rechaza. Los métodos nuevos siguen limitados a contratos observados.

CHANGELOG131–147 detalla cada cambio. No título, dibujo del juego ni jugabilidad;
no originales ejecutados/modificados por este trabajo ni publicación/descargas.

## Continuación — buffers PCM y ciclo de parada

Desarrollo activo. **F3 13/15**, I4/S4 pendientes; no nuevos hitos aceptados.
Reservas vigentes: 5% disponible en cinco horas y 10% semanal, sin informar
porcentajes de uso. Se consulta lectura real durante el trabajo.

- PCM: formato propio validado; descriptor x86 36 bytes convertido a ABI nativo.
  DSBCAPS confirma 58800 bytes. Pruebas de memoria/ABI y sonido local pasan.
- Notify: posiciones convertidas a ABI nativo, eventos duplicados retenidos
  hasta reemplazo/liberación. STOP funciona tras cerrar el evento guest; PCM
  de fixture silenciado, no audio del juego ni servicios guest Lock/Play.
- Fuente: creación 4182D6 y cola post-Stop 4184D2 consultan/cierra el hilo nativo,
  borran handle y concuerdan con x86 aislado. Informe source-thread-close-
  differential-20261123-001; build engine-thread-close-20261123-001 verificado.
- Se prepara build engine-source-stop-20261123-001 para validar 418490 completo.
  Esperar compilación y diagnóstico antes de declarar ese resultado.
- 98 pruebas Rust pasan (más una prueba explícita con dispositivo de audio).
  I4/S4 necesitan constructor/refill, vida compartida y composición; no se
  concede avance por los nuevos servicios. CHANGELOG 131–136 detalla archivos.

## Continuación autorizada — nuevas reservas ysin informes decuota

Elusuario solicita completarF3 yactualiza reservas a5% disponible encincohoras y
10% semanal. No mostrar porcentajes deuso deCodex. La lectura real permite
reanudar; desarrollo activo. Estas reglas sustituyen reservas previas1%/2%.
F3 sigue13/15, I4/S4 pendientes. Verificar cierre delbuild final anterior antes
cambiar elruntime; siguiente buffers/notificaciones/streaming yvida delworker.

## Desarrollo detenido — reserva1% disponible confirmada

Lectura real2026-11-23: **99% cincohoras usado /1% disponible**,31% semanal
usado/69%disponible. Se detiene desarrollo conforme allímite delusuario; noF3completa.
**F3 13/15**, proyecto33/100, jugabilidad0%; I4/S4 siguenpendientes.

95Rust y10Python pasan. Prueba adicional de pánico en callback nativo confirma
restauraciónCPU/FPU ylock utilizable; se corrigió captura depánico antes de soltar
SharedMachine. Build de cierre: engine-f3-checkpoint-final-20261123-001,281funciones,
corte439D10; revisar log/verificación si continúa compilando alretomar. Build
engine-thread-fp-final-20261123-001 verificado; fuenteCreateThread final pasa
referencia yarranque gráfico3/3. Auditoría source-audit-thread-final-001:183archivos
sin cambios respecto alI3. NoEXEoriginal ejecutado ni publicación/descargas.

El resto deestecheckpoint detalla SourceCreateThread/VMcompartida, pruebas,
correcciónCW027F, límites deconstructor/streaming/COMaudio y siguientespasos.
Aviso13/15 yaemitido; no repetir. No nuevasimplementaciones hasta quecuota permita
continuar o elusuario cambie ellímite. Sin automatización.

## Checkpoint en preparación — cuota de cinco horas95% usada

Fecha2026-11-23. Se respeta reserva1% disponible; no se afirmaF3completa.
Estado: **F3 13/15**, proyecto33/100, jugabilidad0%; I3aceptado, I4/S4pendientes.
Aviso13/15 yaemitido/registrado. Sin automatización, publicación ni descargas.

Última compilación enpreparación: engine-thread-fp-final-20261123-001,281funciones,
corte normal439D10. Esperar su finalización yrevisar verificación antes de usarlo.
Build previo engine-source-thread-resource-20261123-001 funciona. 94Rust pasan;
Python10 previa, regresión final pendiente. Todas las pruebasrealizadas son locales.

**Cambios desde13/15:** Session/Process compartenSharedMachine conguardas que
esperan otrohilo yrechazan recursión local. Process restauraCPUresidente tras
slice/servicio/error/pánico; no hayguardas duranteAPIs/esperas. ExtracciónMachine
exige propietario único. Regresión gráfica después delcambio pasó3/3.

CreateThread tiene frontera tipada para417F20/defaultstack/flags0, parámetros
comprobados. --probe-source-audio-create ejecuta cola fuente4182D6 yllamada
4182E9, almacenaID/handle fuente ydetiene en418351. Referenciax86 confirma seis
argumentos/retorno/stdcall24/registros/flags definidos. Hilo nativo original417F20
termina coneventoSTOP, estado2/ExitThread1. Cuarentacallbacks deventana usan
**handlerRust propio**, CPUresidente intacta; no confundir conWndProcjuego concurrente.

Diagnóstico --probe-source-audio-repeat50 traswarmup:2000callbacks, recursosdel
mismo proceso[handles,GDI,USER] permanecen[114,0,1]. Cada ciclo usaVMnueva; **no**
prueba reutilizar más de16slots enunProcess. --probe-window-audio-terminal sigue
siendo otrodiagnóstico explícito. No se ejecutaEXE original como proceso.

**CorrecciónFPU:** RawCreateThread sinCRTstartup, con/sinDLLsSystem32, PC/RCpadre
variados:48observacionesx86/x64 danCW027F yMXCSR1F80 paraelhijo. Process antes
usaba037F/PC64; ahora027F/PC53 sinmodificarCPUmain. No se implementóSSE ni se
capturó elentorno original deDLLsdeljuego. Informes thread-fp-native-001/002.

**SiguienteS4:** falta constructor418080 completo, buffers/codec417C50 yrecursos
COMaudio compartidos, CreateThread/GetExitCodeThread/Close desdeel motor y su
cierre418490, streaming/errores/notificaciones. Sólo la cola deCreateThread y
camino terminal están probados. NativeHostworker aún comparteeventos/archivos/
configuración; noCOMaudio. Existecap16contextos porProcess sinreutilización.
ReferenciaSDK dsound-stream-feasibility-001 pruebaPCM silencioso58800bytes,
flags101E8,QueryNotify,Lock/Unlock,Play/Stop yeventoSTOP x86/x64,Release0; **no**
implica que elruntime tenga esosmétodos ni audiojugable. No concederS4poresta prueba.
Después: composiciónI4, fallos/limpieza/handoff alarranquevisual. No reducircriterios
ni otorgarpuntos porfunciones/tests. OG sigue estrictamente sólolectura.

## Hito aceptado — F3 13/15

I3 aceptado2026-11-23: preparación completa de dispositivos alretorno439D10,
engine-graphics-faults-20261123-001,279 funciones. Normal3/3 yseis fallos deAPI
controlados3/3 cadauno (18/18), buffers deerror/registros/pila/flags comparados.
Release propios0 ennormal/fallos, SDKx86/x64 dispositivos/formatos/37estados,
resolverHRESULT179/179 y90Rust/10Python. OG183archivos sin cambios desdeprevio.
F3 **13/15**, proyecto33/100, jugabilidad0%; no título ni juego visible.

Se corrigióProcess.advance/complete: CPUresidente restaurada incluso alfallar/
pánico, memoria/allocator siguen compartidos. Dos pruebas específicas pasan;
esto **no integra aún Session/RefCell con Process** ni concedeS4. ContinúaI4/S4.
Worker real417F20 se crea en4182E0/IATCreateThread47A104: siguiente mapa en
out/f3-init/audio-worker-start-map-20261123-001.txt. Falta integrar vida/esperas/
recursos/cierre ycomposición delcorte. No sustituir soloRefCellporMutex.

Cuotas: reserva1% cincohoras/2%semanal vigente; consultarlectura real. Sin
publicación/descargas/automatización. Avisar una vez13/15, después14/15 y15/15.

## Punto de continuación — adjuntoD16 y reinicio de estado

F3 **12/15**, proyecto32/100; no título ni juego visible. Último corte verificado:
engine-render-reset-20261123-001,277 funciones,40F427, replay3/3. Build final
engine-render-reset-final-20261123-001 verificado en el mismo corte40F427.
87Rust/10Python pasan. Seis setters/readbacks (tres matrices,viewport,stencilFALSE,
texturaNULL) contrastados conSDKx86/x64. Contadores fuente completos conservados.
D3D9 ahora **sí tieneD16 adjunto real**:32bytes GetDepthStencilSurface/GetDesc
coinciden conSDKx86/x64 y referencia limpiaTARGET/Z. No prueba de dibujo/testZ.

Siguiente:40F427 lee flaghardware ysolicitaRS4 TEXTUREPERSPECTIVE=1 en40F43C.
Este selector no está implementado ni se devuelve éxito vacío. Después: mezcla,
samplers/TSS y otros estados40F410. Revisar enums/semántica7->9 explícitamente.
Funciones411380/411360/411250/410F50/410FD0 ya traducidas/agrupadas. Después de
40F410:40E5E0/textura final yretorno gráfico, composición yworker I3/I4/S4.

OG sololectura; sin descargas/publicación/automatización. Límites1% disponible
cincohoras y2% semanal. Lectura inicial36% usado/21% semanal; histórica.

## Punto de continuación — matrices y viewport verificados

F3 **12/15**, proyecto32/100; no título, dibujo de juego ni jugabilidad.
engine-transform-viewport-20261123-001:271 funciones,40DDB8, replay3/3.
SetTransformWORLD1->256/VIEW/PROJECTION yviewport contrastados completos con
SDKx86/x64; readback nativo dentro del puente. 86Rust/10Python pasan;
CMPSD648 casos hardware. Build final engine-transform-viewport-final-20261123-001
verificado con fuentes formateadas; mismo corte40DDB8 yviewport640x480.
No asumir cambios posteriores sin revisar esta sección yCHANGELOG112.

**Siguiente:**40F410 llama411380 y establece SetTexture(NULL), render states y
TextureStageState. Necesita mapeos explícitos DX7/9: TEXTUREPERSPECTIVE4 no es
estado9 común; filtros/address legacyTSS pueden ser samplerstates9; no trasladar
números ciegamente ni devolver éxito vacío. D3D9 aún sin profundidad adjunta,
aunque el objetoZDirectDraw sí está creado/adjunto. No se ha probado dibujo.
Después:40E5E0 crea textura final, retorno40DAB0 y ramas posteriores; I3/I4/S4
continúan pendientes. No reemplazarRefCell porMutex sin contexto principal explícito.

InstalaciónOG estrictamente sololectura. Límites vigentes: reserva1% cincohoras,
2% semanal. Última lectura de checkpoint34% cincohoras usado/21% semanal: histórica,
volver a consultar. Automatización eliminada; no recrear. No nuevos hitos.

## Corte verificado — conversión16bpp sobre texturas reales

engine-conversion-probes-20261123-002:269 funciones,40DD8F, replay3/3. Fuente
crea/libera texturasA1R5G5B5/A4R4G4B4256x256 y calcula sus máscaras4147F0;
SDKx86/x64 confirma descriptores9 completos. CMPSD648 casos pasa. Suite previa
84Rust/10Python; nuevo test de descriptor requiere cierre. No Lock/upload/dibujo.
Siguiente:40E230 transformaciones y40E190 viewport, después estados40F410
(conversión explícita de enumsDX7/9) y superficieZ9 si se habilitaZ. F3 sigue12/15.

## Corte verificado — seis formatosRGB

engine-texture-formats-20261123-002:266 funciones,40DCCB, replay3/3 sin máscara.
Seis formatos verificados conSDKx86/x64 y texturas nativas8x8; tabla fuente44bytes
por registro completa e índice4. No texturasD3D9 runtime/dibujo/presentación.
Siguiente build de pruebas temporales de conversión16bpp en curso, añadeGetCaps
Device7 yCMPSD. La solicitud fuente es16 aunque el escritorio sea32; no omitirla.
F3 permanece12/15, I3/I4/S4 abiertos.

## Corte verificado — dispositivo3D creado

engine-d3d-device-20261123-001:263 funciones,40DCBA, CreateDevice realD3D9
HRESULT0/result1. Descriptor nativo32 bytes=X8R8G8B8 640x480, SDKx86/x64;
replay3/3. BúferDirectDraw asociado por identidad, sin transferencia/presentación
ni superficieZ D3D9 todavía. Próximo: formatos de textura/40EFD0 y40DF50.
F3 sigue12/15; no título/jugabilidad. Sin automatización ni cambios enOG.

## Corte verificado — superficieZ conectada

engine-depth-surface-20261123-002:263 funciones, entrada40DE10 antes deCreateDevice.
SuperficieD16 640x480 creada/adjuntada, HRESULT0, flagsfuente2. Replay3/3;
formatosZ3/3 y referenciaSDKx86/x64 pasan; 82Rust/10Python. Auditoría183archivos
sin cambio de hashes desdecierregráfico. F3 sigue12/15. Dispositivo pendiente.

## Reanudación activa — formatos de profundidad

Usuario autoriza continuar F3. Lectura inicial3% usado en cinco horas y16%
semanal; reserva1% cinco horas/2% semanal vigente. Son lecturas históricas.
F3 sigue12/15. Último build engine-depth-formats-20261123-002,261 funciones,
corte40DC84. EnumZBufferFormats D16/callback fuente y selección conectados;
referencia SDKx86/x64 confirma32 bytes y factibilidad de superficieD16.
Replay integrado en curso. Siguiente:40ECA0 superficieZ/adjuntar y40DE10
CreateDevice. D3D9 device/composición/hilos I3/I4/S4 siguen pendientes.

## Detención confirmada — 1% disponible

Lectura real de cierre:99% usado/1% disponible en cinco horas;15% semanal usado.
Checkpoint preparado antes del agotamiento. Desarrollo detenido por el límite
solicitado. Sin más implementación hasta que la cuota permita reanudar.
F3 sigue12/15; pruebas y último build del cierre104 conservan su alcance.

<!-- Current continuation and quota override take precedence over historical sections below. -->
## Continuación autorizada — reserva de 1% en cinco horas

El usuario autoriza continuar hasta99% usado/1% disponible en cinco horas y
solicita guardar checkpoint antes de0%. Sustituye el límite anterior95% usado.
Lectura inicial:98% cinco horas usado,15% semanal usado. Son datos históricos.
No se cambió el runtime ni se concedieron puntos en este tramo: F3 sigue12/15.
Se amplió la referencia SDK D3D9 para comprobar formatoD16 y compatibilidad
con destinoX8R8G8B8. Informe d3d9-depth-feasibility-20261123-001 confirma ambos
HRESULT0 en x86/x64. EnumeraciónZ del runtime todavía pendiente: no anunciarla.
Último ejecutable verificado: engine-window-clipper-final-20261123-001,40DC30.
Siguiente: callback40EE00/EnumZBufferFormats, dispositivo, composición e hilos.

# F3 — Punto de continuación activo



Reanudación autorizada el 2026-11-22. Nuevo límite confirmado: detenerse al quedar

2% semanal disponible (98% usado). Sustituye reserva anterior de 15%.

Se mantiene límite de cinco horas: 95% usado/5% disponible.

Lectura antes de reanudar: 92% semanal usado y 2% usado en cinco horas;

son lecturas históricas, no un indicador vivo. No guardar identificadores de cuenta.

Automatización eliminada: no recrear. Avisar hitos 13/15, 14/15 y 15/15 al aceptarlos.

Visión sincronizada en [PROJECT_VISION.md](../PROJECT_VISION.md).



Estado formal: **F3 12/15 (80%)**, proyecto **32/100**, jugabilidad **0%**.

No hay título ni juego iniciado. Puntos por hitos, no por archivos/tests/funciones.



## Cierre por cuota — 2026-11-23

Desarrollo detenido al confirmar95% usado/5% disponible en cinco horas.
Semanal15% usado/85% disponible. Lectura histórica de cierre, sin identificadores.
No iniciar más implementación hasta que la cuota permita reanudar.
F3 permanece12/15, proyecto32/100 y jugabilidad0%; no se alcanzó otro hito.
Build final con fuentes formateadas: engine-window-clipper-final-20261123-001,
verificación nativa correcta, mismo corte40DC30. Referencias/replays del corte
anterior permanecen válidos; no se modificó lógica al fijar este manifiesto.

## Reanudación activa — 2026-11-23



Cuota semanal reiniciada; lectura inicial0%. Límites vigentes98% semanal usado

(2% disponible) y95% cinco horas usado (5% disponible). Automatización eliminada.



- Último corte verificado: engine-window-clipper-20261123-001, 259 funciones,

  0x40DC30. Superficie principal y búfer640x480 preparados; clipper asociado a

  ventana propia. window-clipper-differential-001 pasa3/3, sin máscara de flags.

- Superficie principal/color-key/descriptor124 bytes contrastados completos con

  SDKx86/x64. Búfer: creación/descriptor y llenado negro contrastados; referencia

  SDK comprueba307.200 píxelesRGB en cada arquitectura. No hay presentación.

- Direct3D7 nativo falla con80004002 en x64 y funciona en x86(3 dispositivos).

  ADR-0005: fachada experimental de enumeración sobreD3D9 real. Conserva fallo

  nativo en diagnóstico y marca adaptador; métodos de render/dispositivo pendientes.

  Proyección conservadora de selectores236 bytes y selección fuente pasan; replay3/3.

- Tablas trigonométricas:12.960 valores en12 modos PC/RC coinciden con Cx86/x64;

  Unicorn omite excepción de precisión, por eso se exige referenciaC explícita.

  SHR8:16.384 casos frente a hardware, resultados/flags definidos coinciden.

- Nueve PAC, ocho fondos base, GetVersion2. Ranking local146.696.852 bytes y756

  escrituras verificadas; frío/caliente/versión inválida replay3/3. Fuente sololectura.

-80 Rust y10 Python pasan (graphics-final-tests-20261123-001 y final-python).

  Auditoría source-audit-graphics-20261123-001:183 archivos,2.869.708.558 bytes;

  cero cambios frente a resume-20261123-001, incluidos hashes/metadatos registrados.

- Próximo: EnumZBufferFormats (D3D7slot6), callbackfuente0x40EE00 y descriptor32

  bytes. Comprobar formatos reales con API9 antes de anunciarlos; luego mapear

  creación de dispositivo/estado mínimo. Errorformatter414B00 aún no traducido.

- S4 sigue abierto: Process.install cambia CPU global al contexto activo; no basta

  cambiar RefCell porMutex. Debe instalarse contexto principal antes de callbacks,

  compartir recursos/hilos sin préstamos durante esperas y validar worker real.

- F3 sigue12/15, proyecto32/100; I3/I4/S4 pendientes. No título/render/audio/juego.



Para reproducir el corte actual desde un directorio nuevo bajoout/f3-init:



```powershell

.\scripts\build_initialization.ps1 -GameExecutable 'C:\Decompiler\Projects\RBOOG\Ragnarok Battle Offline OG\rbo.exe' -Profile engine-config -WindowedProbe -OutputDirectory out/f3-init/windowed-new

```



WindowedProbe crea SystemConfig.cnf local explícito y deja intacta OG. La prueba

termina en un corte; no es una opción para jugar. Comparación requiere ambas

excepciones aprobadas, --system-config-seed y --graphics-fpu-referenceC compilada.



Los apartados inferiores conservan el cierre anterior; esta sección manda.



## Corte vigente — cierre 092 por cuota semanal



Trabajo detenido el 2026-11-22 al confirmar 98% semanal usado/2% disponible;

cinco horas 38% usado/62% disponible. No son indicadores vivos.



- Corrección autorizada expresamente por usuario e implementada: terminar bucle

  FOB cuando su contexto fue destruido, sin tocar valor de retorno ni protecciones

  de memoria. ADR-0004-fob-context-lifetime.md documenta diferencia intencional.

- `engine-script-lifetime-20261122-001`: retorno del ejecutor FOB, valor2, una

  salida compatible y cero módulos cargados. Replay con ajuste aprobado 3/3.

- `engine-script-return-20261122-002`: 221 funciones, corte 0x4389CF en camino

  de éxito de comprobación de versión. `script-return-differential-20261122-002`

  pasa 3/3 con --approved-fob-context-fix; no es equivalencia literal con fuente

  sin modificar. El manifiesto declara el ajuste y comparador exige la opción.

- Guard de vida solo en 0x428D2C: contexto vivo no cambia; destruido señala salida;

  índice/estado/destino inválidos fallan. No se relaja lectura tras liberar.

- `fob-lifetime-tests-20261122-001`: 68 Rust pasan; diez Python pasan. Se conservan

  3584 observaciones SETcc anteriores. No se declara validación de jugabilidad.

- Fuente OG solo lectura; última auditoría resume-20261122-001 sin cambios frente

  a sound-003. Código/recursos derivados quedan bajo out, no se publican.

- I3/I4/S4 pendientes: F3 12/15, proyecto32/100, jugabilidad0. Sin título/audio.



### Continuación concreta



1. Completar retorno de 0x438890 hasta caller 0x439C6C y contrastar efectos.

2. Seguir inicialización restante y fronteras necesarias de gráficos/dispositivos;

   cerrar I3/I4/S4 únicamente con criterios y evidencia documentados.

3. Probar salida de contexto en otros caminos/errores de scripts al alcanzarlos.

   Verificar efecto en jugabilidad con el usuario cuando exista sección jugable.

4. Conservar prueba del defecto original y distinguir siempre comparación literal

   de comparación con la corrección aprobada. No forzar versión ni desactivar guardas.



No continuar desarrollo con el límite alcanzado. No crear automatizaciones.

Avisos siguientes: 13/15, 14/15, 15/15 al aceptarlos.



## Historia de cortes anteriores



## Último corte comprobado



engine-joystick-002: 88 funciones, parada 0x439C52 al volver de preparar entrada.

3/3 replays x86, sin mandos conectados. NativeCallbacks con secuencia común,

580/316 bytes solo lectura y vida temporal; BOOL/pila/errores/CPU restaurados.



- input-callback-003/differential-003: 398/398 casos de los dos callbacks fuente.

- enum-native-differential-002: SDK i686/x64, lista vacía y layouts 580/316, type24.

- joystick-tests-002: 50 Rust; python-tests-001: 10 Python. Formato correcto.

- I2 aceptado en F3_SERVICE_ACCEPTANCE; I3/I4/S2/S4 siguen abiertos.

- Sin compatibilidad física, GetDeviceState integrado ni título/jugabilidad.



## Evidencia local de esta reanudación



Todo bajo out/f3-init y Git-ignorado:



- icon-pixel-differential-001; icon-exchange-namespace-001.json.

- local-command-differential-001 (20/20); config-icon-differential-001 (18/18).

- display-differential-002 (3/3), display-native-x86-differential-002 (descriptor

  completo real x86 y layouts); local-command-display-differential-001 (20/20),

  config-display-differential-001 (18/18).

- device-array-differential-002 (3/3, incluye hashes de asignaciones vivas);

  device-sequences-differential-002 (32/32); string-differential-001 (504/504).

- Fallos previos conservados: stop 0x439C4D estaba a mitad de bloque y fue

  corregido a 0x439C4A antes de extender; primer oráculo de arrays olvidó tres

  argumentos iniciales del runtime (solo hash de pila); comparación repetida

  después de inicializarlos idénticos. No se cambió lógica para forzar resultados.



## Siguiente trabajo



1. 0x4389E7 termina la llamada inicial de arrays; a continuación 0x4389EF pasa

   ventana/parámetros a 0x436E40. Esta rutina instala SEH guest (datos FS:[0], no

   sistema SEH completo) y crea el gestor de entrada de ocho bytes.

2. 0x415E70 constructor pone campos a cero; 0x415EA0 obtiene GetModuleHandleA(NULL)

   y llama thunk 0x46E2C6 / DirectInput8Create, versión 0x800 e IID_IDirectInput8A

   BF798030-483A-4DA2-AA99-5D64ED369700. Esa interfaz y GetModuleHandleA aún no

   están implementados al guardar este checkpoint.

3. Crear interfaz tipada/registro nativo/vtable guest sin truncar, y comprobar

   convención y cleanup. Detener antes de crear/adquirir dispositivos hasta

   contrastar formato de datos, cooperación, callbacks y vida de objetos.

4. Más adelante: teclado/mouse/mandos, enum y estructuras/callbacks; hilos,

   sincronización, COM/objetos restantes, recursos y handlers F1/escape/audio.

   No atribuir compatibilidad física por inicializar arrays o interfaz.

5. Mantener OG solo lectura y sin ejecución original; herramientas nuevas solo

   en C:/Decompiler/Projects/tools. Sin publicación ni descargas en esta sesión.



Histórico completo, cambios/errores/límites: CHANGELOG.md entradas 042–046.



Indicador refinado por subhitos: ver F3_SERVICE_ACCEPTANCE.md y bitácora 048.

No confundir los porcentajes históricos anteriores con el estado vigente.



Actualización 049–051: creación de teclado/formato/cooperación/búfer comprobados.

Siguiente: adquisición acotada sin consultar teclas; luego mouse/dispositivos y

callbacks necesarios. Los subhitos I2/I3/I4/S2/S4 continúan pendientes.





## Última reanudación



- `engine-integration-001`: 88 funciones hasta 0x439C52; replay 3/3 tras servicios

  añadidos. Mandos ausentes; no compatibilidad física declarada.

- `resource-read-006`: resolver y lector originales. `resource-lookup-differential-001`

  27/27, `resource-read-differential-007` 13/13 (x86 incluido),

  `real-resource-read-001` cuatro recursos con índices completos CG/ETC, 256 bytes.

- `audio-thread-001/audio-thread-differential-001`: camino terminal del worker

  original sobre hilo nativo, estado2/exit1. Streaming y conexión al motor pendientes.

- `thread-frame-tests-001.log`: 60 Rust; diez Python pasan; fmt aplicado. OG auditada

  idéntica a baseline: 183 archivos/2.869.708.558 bytes.

- I2/S2 aceptados; faltan I3/I4/S4. Ver F3_THREAD_CONTEXT_EXPERIMENT.md antes de

  ampliar hilos. Nunca conceder S4 solo por el experimento terminal.

- Avisos 11/15 y 12/15 emitidos y registrados. Próximo aviso: 13/15.





Siguiente trabajo concreto: completar integración CreateThread del motor y hosts

compartidos del worker de audio, con streaming/errores/cierre; revisar I3/I4

contra criterios sin confundir servicios experimentales con soporte del juego.

Límite nuevo de 75% usado de cinco horas se controla con lectura real.





## Reanudación con límite de 5% disponible



- Nuevo límite cinco horas: 95% usado. Se mantiene límite semanal 80% usado.

- Host de hilo comparte registro de archivos/cursor de solo lectura además de

  eventos; COM de audio todavía pendiente. Prueba cruzada de hilo nativo válida.

- `engine-control-config-002`: 91 funciones, parada 0x438B24 tras leer

  KeyConfig.cdt. `control-config-cases-001`: 8/8 x86 con buffer completo 324 bytes.

  Es lectura, no aplicación/escritura ni validación de mapeos físicos.

- `resume-tests-001.log`: 61 Rust pasan, fmt aplicado. F3 permanece 12/15.

- Siguiente frontera: aplicar bindings y sus errores sin escribir OG; decidir

  implementación dentro de configuración local ya aprobada antes de habilitar

  guardado. Native host actual rechaza escrituras explícitamente.



Pase corregido: resume-tests-002.log sí incluye thread_file_tests; 61 Rust pasan.

Trabajo detenido al aproximarse a 95% usado de cinco horas. Continúa desde lectura

KeyConfig (0x438B24) y host de archivos compartidos; no escritura original.





## Incidente de integridad de guardados — prioridad antes de usar OG



Pruebas con OG detenidas: hash de ArenaInfo.rv4 y SystemData.v4 cambió, mtime

17:58:05 Santiago. Usuario informa que no modificó/ejecutó el juego. Causa aún

no determinada; baseline conservado, originales no restaurados. Revisar bitácora

077 e informe local source-save-incident-001 antes de afirmar integridad o reanudar

pruebas con OG. Se puede investigar código/fixtures propios sin ejecutar la fuente.

La automatización periódica fue eliminada, no volver a crearla.





Aclaración posterior del usuario: abrió RBO_Ex3J.exe de OG hasta el menú para

comprobar idioma y cerró. Cambios de guardados Ex3 consistentes con esa ejecución;

no se considera prueba de corrupción causada por el recompilador. Conservar el

baseline histórico; no restaurar OG. El asistente mantiene prohibido ejecutarla

allí y sigue usando builds separados. Incidente actualizado en bitácora 078.

