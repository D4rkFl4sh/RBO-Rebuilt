# ADR-0005 — Preparación gráfica nativa cuando Direct3D7 no está disponible

- Fecha:2026-11-23. Decisión técnica experimental dentro del alcance de
  modernización aprobado; no cambia versiones, jugabilidad ni fases/puntuación.
- Estado: adaptación de enumeración implementada y contrastada por recorrido;
  D16 comprobado y enumerado; dispositivo/renderizadoD3D9 todavía pendientes.
  Superficies/clipperDirectDraw nativos preparados, sin presentación del juego.

## Evidencia concreta

Programas propios compilados con SDK i686/x64 consultan solo las DLL de System32.
En este equipo, DirectDraw7 se crea en ambas arquitecturas. QueryInterface para
IID_IDirect3D7 funciona en x86 y enumera tres dispositivos; en x64 devuelve
E_NOINTERFACE(80004002). La comparación anterior de consulta3/3 validaba ese
**fallo**, no un dispositivo3D operativo. Se conserva el resultado sin modificar.

La prueba propia Direct3D9 crea un dispositivoHAL en ventana oculta y ejecuta
Clear en x86/x64: los resultados son0. Máximo de textura16384x16384 en estehost.
Esto demuestra disponibilidad local, no fidelidad de RBO ni soporte universal.
Informes: out/f3-init/graphics-api-feasibility-20261123-001/results.json.

## Decisión

No ejecutar código originalx86 ni introducir un proceso auxiliarx86 de producción.
Ante ese E_NOINTERFACE específico, crear una fachada propia acotada sobre una
interfazD3D9 real de64bits. Solo DLL de System32. Otros fallos siguen visibles.

La consulta conserva en diagnósticos el HRESULT nativo fallido y marca el uso del
adaptador; el éxito posterior significa creación de la fachada implementada,
**no** que Windows haya entregado IDirect3D7. Objetos/vida/handles guest separados.
Manifiesto declara D3D7_ENUMERATION_ON_D3D9 como sustitución de plataforma.

La enumeración expone unHAL comprobado mediante GetDeviceCaps y CheckDeviceType
en ventana32bpp. Solo anuncia selectores comprobados: flagsHAL/TnL compatibles,
profundidad32, dimensiones máximas yGUID de clase adecuado. Otros campos quedan
sin capacidades anunciadas hasta implementarlas/verificarlas. No inventar
formatosZ, modos8/16bpp, métodos de dispositivo, efectos de dibujo ni éxito de
operaciones todavía ausentes. Release retira la identidad propia de la fachada.

La lógica fuente0x40EE70 procesa sus valores con las mismas instrucciones AOT;
strings/descriptor236 bytes temporalesRO y callbacks de cuatro argumentos tienen
ABI/pila/reentrada/restauración/limpieza explícitas. Replays verifican efectos de
caller y callback bajo esta frontera; no equivalencia entre capacidades deDX7 y9.

## Consecuencias y límites

Hace falta implementar progresivamente superficies, formatos, dispositivo,
estados, texturas y presentación sobre el backend nativo, y contrastar píxeles,
transparencia, encuadre y ritmo en F4. No hay título ni juego visible por adoptar
D3D9. Backend revisable si las pruebas de fidelidad muestran impedimentos.

La ruta nativaD3D7 se mantiene cuando Windows sí entrega esa interfaz. La API
propia aún es acotada: destinos/métodos no implementados fallan, sin fallback a
bytes originales ni valores de éxito ficticios. F3 conserva12/15; I3/I4/S4 abiertos.

## Extensión acotada — formatosZ

EnumZBufferFormats expone únicamenteD16 para el HAL anunciado si las consultas
nativas CheckDeviceFormat/CheckDepthStencilMatch lo admiten conX8R8G8B8.
No se anuncia stencil ni formatos no implementados. DDPIXELFORMAT32 y callback
fuente40EE00 contrastados conSDKx86/x64; retorno0 cancela enumeración. El
formato admitido no implica que el runtime haya creado dispositivo/superficieZ.

## Extensión acotada — CreateDevice

La fachada crea un dispositivoD3D9 real para ventana y dimensiones del búfer3D
DirectDraw propio; targetX8R8G8B8/SoftwareVertexProcessing. GetRenderTarget y
GetDesc validan formato/dimensiones reales. Hay asociación de identidades;
no hay aún copia de píxeles entreAPIs ni presentación/dibujo/texturas/estados
implementados. Tampoco se declara superficieZ D3D9 por el adjuntoDirectDraw.
Otros GUID/objetos/métodos no implementados fallan. Registro y limpieza conservan
referencias nativas y módulos hasta liberar dispositivos/superficies. El adaptador
se retiene conRc durante creación reentrante, sin préstamo deSession sobreAPI.

## Extensión acotada — texturas nativasD3D9

La referenciaSDK ddraw-texture-feasibility-20261123-001 crea texturaA1R5G5B5
256x256 con/sinDDSCAPS2_TEXTUREMANAGE: x86HRESULT0; x64E_NOINTERFACE en
ambos casos y salida noNULL que no se dereferencia como interfaz válida.
No se cambia la solicitud fuente16bpp ni se elimina su rama de conversión.

Cuando está activo el adaptadorD3D9, las superficiesDDSCAPS_TEXTURE admitidas
se respaldan conIDirect3DTexture9 reales (un nivel, poolMANAGED, usage0, RGB
comprobado, dimensiones<=4096). GetLevelDesc comprueba formato/dimensiones.
GetSurfaceDesc devuelve proyección explícita124 bytes: caps solicitados,
formato/tamaño nativos, sinDDSD_PITCH ni dirección de superficie. No equivale
al descriptor binario nativoDirectDraw: no se inventa un pitch obtenido sinLock.
Release y limpieza liberan texturas antes de dispositivos. Lock/upload/dibujo
siguen fuera del contrato. Otras solicitudes/métodos fallan; no éxito vacío.

## Extensión acotada — matrices y viewport

SetTransform admite las tres matrices iniciales finitas: WORLDlegacy1 se traduce
aWORLDnative9256; VIEW2/PROJECTION3 mantienen valor. SetViewport usa24 bytes
sin punteros y rangoZ finito0..1. Los setters9 leen de vuelta sus valores y
rechazan discrepancias; SDKx86/x64 confirma slots44/45/47/48 y bytes completos.
Ruta7 nativa conserva sus métodos11/13. Esto no verifica geometría proyectada
ni píxeles. Estados de rasterizado/mezcla/muestreo yprofundidad9 aún pendientes.

## Extensión acotada — adjuntoZ real enD3D9

El adjuntoDirectDraw confirmado guarda su formato como valor propio. Al crear
el dispositivo9, si existe adjuntoD16, se vuelven a verificar soporte y compatibilidad
nativos; AutoDepthStencil crea/adjuntaD16 real. GetDepthStencilSurface/GetDesc
comprueban32 bytes, formato, uso, pool, muestras y dimensiones. Sin adjuntofuente
no se solicita profundidad9. Otros formatos se rechazan; no se habilita stencil
por la existencia deD16. No se afirma equivalencia visual ni testZ por crearZ.

## Extensión acotada — reinicio de estado

SoloSTENCILENABLE=FALSE ySetTexture(stage0,NULL) están admitidos por los nuevos
slots20/35. Se ejecutanAPI9 reales ylectura de vuelta; SDKx86/x64 confirma slots
57/58 y65/64. Otros selectores/valores/etapas ytexturas noNULL fallan antes deAPI.
No se declara soportadoTEXTUREPERSPECTIVE ni estados/mezclas/samplers siguientes.

## Extensión acotada — estados de inicialización

Los estados posteriores se permiten solo mediante tabla revisada7->9. La opción
legacyTEXTUREPERSPECTIVE=1 corresponde a la interpolación de perspectiva del
pipeline fijo9 y exige TextureCaps.PERSPECTIVE delHAL real. No se inventa una
llamadaSetRenderState9 inexistente. Referencia propia de triángulo conRHWvariable
produce texel(8,22) frente al afín(24,16) esperado: ambas arquitecturas pasan.
Esto valida esa semántica de plataforma, no píxeles del juego ni modoafín=0.

BOTHSRCALPHA12 se expande aSRCALPHA5 eINVSRCALPHA6 (dos estados). TSS_ADDRESS
se expande a samplerU/V; MAG/MINlegacy pasan a los samplers9 correspondientes.
Los seis estados de etapa COLOR/ALPHA conservan sus selectores revisados.
Setters9 se consultan de vuelta y errores abortan el experimento; otros valores
fallan antes deAPI. Validación de todo el corte en curso. ReferenciaMicrosoft:
https://learn.microsoft.com/en-us/windows/win32/direct3d9/d3dblend


## Extensión F4 — texturas, quads y calibración (2026-11-23)

La ruta normal de calibración original46AF90 completa está ejecutada hasta439D47:
21 readbacks reales, cuatro clases2 y offsets escritos por el propio algoritmo.
Diferencial uv-calibration001 pasa3/3 sobre build005. No equivale a título ni
cobertura general del renderizador. F3 permanece aceptada15/15 en su alcance.

Lock/Unlock de textura usa memoria temporal checked32, pitch real y objeto9
administrado. Se preservan padding y datos; el puntero nativo nunca se trunca.
El servicio de Unlock incluye digest del span para verificar efectos fuente.
Los quads de comando3 usan FVF1C4, índices0/1/2/3 yDrawIndexedPrimitiveUP9;
SetTexture stage0 consulta de vuelta la textura real. Otros comandos fallan
si no están seleccionados; no se sustituyen silenciosamente por quads.

TargetsRGB32 del mismo tamaño se asocian a superficies9 reales. Se conserva el
target inicial, se replica el clear negro de la superficie enlazada y se restaura
antes de liberar. Lectura mediante staging SYSTEMMEM/GetRenderTargetData yLock
nativo; para la calibración, el shadow sólo puede usarse sin modificar contenido.
No se declara implementada escritura guest de esos targets ni subrectángulos.
Este readback es síncrono: no se afirma igualdad del tiempo/fallos no bloqueantes
DDLOCK_DONOTWAIT frente aDX7. El límite del experimento es64 lecturas y32M pasos;
el algoritmo fuente conserva600 iteraciones. La ruta medida converge en21.

CapturaBMP local muestra los cuatro patrones de prueba de los recursos del
usuario. Píxel negro crudo medido en fixtures propios DX7x86/DX9x64 coincide0;
no se normalizó el canalX ni se forzó convergencia. Los fixtures SDK propios
comprueban slots, formato, pitch, dibujo, color muestreado yreadback; el replay
x86 consume los resultados observados del backend, sin afirmar paridadGPU7/9.
Pruebas visuales del arranque/título ypresentación siguen pendientes.


## Extensión F4 — presentación windowed y visor diagnóstico (2026-11-24)

La llamada fuenteBlt en413EBE sólo admite primary propia, target inicial del
misma device, rectángulo fuente completo ycliente propio640x480 sinflags/efectos.
ClientToScreen/GetClientRect usan estructuras nativas propias ydestinos guest
comprobados; nunca pasan punteros guest aWindows. Present9 usa slot17 real,
NULLrects/override/dirtyregion. Captura antes de presentar, sin normalizar píxeles.

SwapEffectCOPY3, un backbuffer ysin multisampling conservan el origen como el
Blt windowed. Fixtures propiosi686/x64 verifican ABI,resultadoS_OK,píxeles y
readback inalterado después dePresent. Fuente normativa:
https://learn.microsoft.com/en-us/windows/win32/direct3d9/d3dswapeffect
https://learn.microsoft.com/en-us/windows/win32/api/d3d9helper/nf-d3d9helper-idirect3ddevice9-present

El modo --manual-preview-ms avanza código fuente hasta alpha255 de caution y
contenido legible; no parchea memoria,escenas,reloj oimagen. Luego detiene laVM
yrefresca el target congelado durante hasta5min; Esc/X ycaption se gestionan
porWindows sin ejecutar actualizaciones fuente. No es gameplay, animación
continua, título ni salida original del motor. Los refrescos del visor no se
cuentan comoPresent fuente. Primera prueba legible015:65Present fuente.

La captura manual se escribe mediantecreate_new enconfiguración aislada, junto
a logs locales; no reemplaza imágenes de checkpoints. Pantalla completa,
estiramiento, otras geometrías yrecuperación del dispositivo perdido siguen
fuera del alcance. El usuario valida ahora presentación del intro en su escritorio.


## Visor diagnóstico1024x768 — 2026-11-24

Sólo después de congelar laVM en la caution opaca, elhost cambia elcliente propio
a1024x768 o640x480 yconsulta GetClientRect para confirmar dimensiones. Mantiene
centro/marco mediante rectángulos actuales, sin cambiar concienciaDPI, escritorio
oresolución delmonitor. No se redimensiona durante losBlt fuente; sus guardas
de640x480 siguen vigentes. Viewport,backbuffer,texturas ycaptura fuente no cambian.

Present9 conrectángulosNULL ocupa elcliente completo ypuede escalar elorigen.
COPY conserva sus datos; 1024x768 mantiene4:3. Esto es ampliación delvisor
congelado, no soporte general de resoluciones/dibujo fuente. Se verifica tamaño,
ventana real, cierre yhash de captura. Referencia:
https://learn.microsoft.com/en-us/windows/win32/api/d3d9helper/nf-d3d9helper-idirect3ddevice9-present


## Extensión acotada — prueba alfa en comandos de logos (2026-11-24)

El comando fuente4110E0 solicita ALPHATESTENABLE15=1 y ALPHAREF24=1.
Se admiten enable0/1 y referencias0..255, manteniendo setter/readback nativos.
Los selectores coinciden en los headersSDK locales d3dtypes.h/d3d9types.h; el
fixture propio confirma256 referencias y habilitación/deshabilitación en x86/x64.
Resultados: out/f4-startup/logo-alpha-state-20261124-002/results.json.
No se afirma equivalencia de píxeles entreDX7/DX9 ni soporte de otros estados
por esta extensión. Los valores fuera del contrato siguen rechazados.
