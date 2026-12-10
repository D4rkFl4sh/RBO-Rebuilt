Estado vigente: **F3 completa15/15**, I4 y S4 aceptados el2026-11-23 para
servicios mínimos del corte439D10. Véase F3_ACCEPTANCE.md y su JSON de evidencia.
Las secciones históricas que siguen conservan sus pendientes de aquel momento.

# F3 — Subhitos de servicios y aceptación parcial



2026-11-17. Revisión motivada por la pregunta del usuario sobre el 47% constante.

Se conservan **15 puntos para F3 y 100 para el proyecto**. Los cinco puntos CPU

y dos del constructor mantienen su aceptación y alcance anteriores. Se desglosan

los otros dos bloques de cuatro en subhitos de un punto; completar un bloque

continúa exigiendo sus cuatro subhitos. No se puntúan archivos, funciones ni tests.



## Funciones, imports, callbacks y COM — 4/4



| Subhito | Criterio comprobable | Estado |

|---|---|---|

| I1: frontera de imports | IAT de datos enlazada con servicios propios tipados; argumentos/retornos/datos x86↔x64 contrastados con APIs nativas; destinos desconocidos fallan y ningún puntero host se expone como dirección guest | Aceptado: 1 |

| I2: callbacks necesarios | Handlers y estructuras necesarios durante la inicialización de dispositivos, reentrada y errores contrastados; los caminos pendientes no se dan por implementados | Aceptado: 1 |

| I3: COM/dispositivos mínimos | Métodos y vida de objetos necesarios para completar la preparación de entrada/pantalla, con formatos y errores verificados | Aceptado: 1 (2026-11-23) |

| I4: composición de inicialización | Recorrido completo del corte final de F3, con contratos de fallos y limpieza comprobados, listo para pasar al arranque visual | Aceptado: 1 (2026-11-23) |



I1 evalúa el enlace real de APIs y conversión de datos, distinto del contexto de

CPU/registro/memoria ya aceptado. Evidencia: `display-native-x86-differential-002`

compara los 124 bytes del descriptor con DirectDraw x86; cabeceras i686/x64

confirman offsets y slots; `input-native-interface-differential-001` compara

factory/HRESULT/referencia de interfaz; `icon-pixel-differential-001` compara

píxeles, y `icon-exchange-namespace-001.json` comprueba identidad/retornos HICON.

Los replays de arranque comprueban además efectos del caller bajo esas fronteras.

Solo cubre APIs declaradas; no equivale a todos los imports del EXE.



I2 aceptado para los callbacks del corte de preparación de dispositivos, no para

cualquier evento de juego. Se mantienen las 72 comprobaciones del handler y los

mensajes nativos de ventana; se añaden los dos callbacks originales necesarios:

0x416190 (selección) y 0x416800 (rango de ejes), contrastados en 398/398 casos con

x86, incluidos fallos de APIs, selección, salida y efectos de memoria/pila.



El puente nativo comprueba tamaños SDK x86/x64 580/316 y offset dwType=24,

vida de memoria temporal solo lectura, BOOL0/1, restauración CPU/FPU, errores y

retiro de direcciones. Pruebas propias de frontera con ambas estructuras pasan;

EnumDevices real vacío coincide con programas C x86/x64. La composición llega

hasta regresar de inicialización de entrada (0x439C52), 3/3 replays. Esto no

concede I3 ni compatibilidad física: ningún mando presente fue probado aquí,

y GetDeviceState no se alcanza al fallar adquisición por falta de primer plano.

Otros callbacks futuros (audio/gráficos y eventos posteriores) siguen fuera del

corte de preparación; no se presentan como soportados por esta aceptación.



I3 permanece abierto aunque Create/GetDisplayMode/Release y factory de entrada

funcionen: aún faltan métodos de configuración/adquisición y otros dispositivos.



## Archivos, recursos, relojes e hilos — 4/4



| Subhito | Criterio comprobable | Estado |

|---|---|---|

| S1: archivos de inicio | Raíz explícita de solo lectura, handles propios, lecturas/posición/EOF/errores coherentes con Win32 y ausencia de cambios en datos | Aceptado: 1 |

| S2: resolución de recursos | Resolver nombres/entradas de recursos necesarios en contenedores y módulo fuente; no basta con listar sus índices | Aceptado: 1 |

| S3: servicios de reloj | QPC/QPF/timeGetTime y espera/calendario usados por el corte con tipos correctos, memoria validada y valores de Windows reales | Aceptado: 1 |

| S4: hilos/sincronización | Contextos y primitivas necesarias por el código alcanzado, con vida, bloqueo/señalización y errores comprobados | Aceptado: 1 (2026-11-23) |



S1: `file-native-differential-001` pasa 18/18 operaciones contra Win32 directo en

fixture propia: sharing, tamaño sin mover cursor, lectura parcial/EOF, seeks,

errores y cierre. Fixture intacta. Hay además 13 casos PAC, 24 SystemData,

18 SystemConfig y 20 opcionales, con instrucciones fuente en referencia aislada.

El contrato sigue limitado a lectura síncrona, rutas relativas admitidas y

transferencias acotadas; no se concede escritura de guardados ni replays.



S3: tests nativos `clock_contract.rs` verifican QPC/QPF/timeGetTime, ABI, 64 bits

y guardas/rechazo previo a efectos. Sleep usa Windows, incluido Sleep(0). Calendario

y semilla están compuestos en el prefijo y contrastados en sus informes. Este

punto evalúa el servicio host, **no** la aritmética x87 ya puntuada ni la cadencia

visual/simulación del juego. La integración final de esa cadencia y control CRT

efectivo sigue abierta; no se fuerza un valor de FPS por estos resultados.



S2 aceptado para resolución y lectura del inicio: lookup fuente 0x423990,

resolver 0x423AA0 y lector 0x423C60/0x422C00, con nombres/rutas y prioridad

originales. 27/27 búsquedas y 13/13 fixtures verifican duplicados, archivo suelto,

orden inverso de PAC, reapertura fallida sin fallback, lectura parcial/EOF y

comportamiento de XOR conservado (incluido su efecto con offset no cero).



resource-read-006/real-resource-read-001 usa índices completos de CG/ETC y

contrasta 256 bytes de Title, Boot_logo, Caution01 y _NOTICE contra lectura

independiente. El icono PE101 ya cubre la resolución de módulo. Lectura de índices

previa 13/13 se conserva como evidencia distinta del payload. No se concede

renderizado/decodificación IMG/audio, todos los nombres CP932, todas las variantes

de módulo ni registro compuesto de todos los PAC; son límites explícitos.



## Resultado del desglose



CPU/memoria 5 + constructor 2 + I1 1 + I2 1 + I3 1 + S1 1 + S2 1 + S3 1 = **13/15**.

Proyecto: **33/100**; jugabilidad verificada: **0%**. El incremento reconoce

subhitos acumulados que antes quedaban retenidos en bloques indivisibles. No es

trabajo completado instantáneamente, cambio del denominador, estimación de tiempo

restante ni promesa de compatibilidad del juego. I3/I4/S4 siguen pendientes.



Los informes citados permanecen bajo `out/f3-init`, ignorados por Git, junto a

los recursos y cuerpos derivados. La bitácora registra la revisión de medición.





## Evidencia adicional — 2026-11-23 (sin nuevos puntos)



Consulta/factory, modos, contexto de ventana, superficie principal y búfer, color-key,

formatos y clipper avanzan hasta0x40DC30 (window-clipper-differential-001,3/3).

Descriptores completos comparados conSDKx86/x64; pruebas de entrada/adquisición

siguen teniendo los límites anteriores. Direct3D7 nativo falla en x64; ADR-0005

registra fachada de enumeraciónD3D9 con capacidades comprobadas y render pendiente.

No concede I3: faltan formatos de profundidad/dispositivo/estado mínimo y aceptación

integrada. No concede I4: el corte final y sus fallos/limpieza aún no completos.

S4 mantiene requisitos de contexto compartido, espera, recursos y worker real.

Pruebas80Rust/10Python y más funciones traducidas no son puntos de aceptación.


## Continuación gráfica — formatos/dispositivo/texturas/matrices (sin nuevos puntos)

Hasta40DDB8: profundidadD16 enumerada y adjuntoDirectDraw, dispositivoD3D9 real,
seis formatosRGB, dos texturas temporales9 256x256 para máscaras16bpp fuente,
transformaciones yviewport. Replays sucesivos3/3; referenciasSDKx86/x64 confirman
formatos, descriptores y valores nativos. 86Rust/10Python, CMPSD648 casos.

No concedeI3: faltan estados gráficos iniciales, profundidad9 e integración de
errores/vida necesaria por el corte. El adjuntoZDirectDraw no es un adjunto9.
No concedeI4 niS4: composición/fallos/limpieza del corte completo yworker real
pendientes. Sin título/dibujo/audio/jugabilidad. ADR-0005 detalla las proyecciones
intencionalesD3D7->9, sin afirmar equivalencia literal entreAPIs.

## D16 nativo9 y reinicio de estado — sin nuevos puntos

Adjunto9 real confirmado porGetDepthStencilSurface/GetDesc completo, referencia
SDKx86/x64 yClearTARGET/Z propio. Reinicio fuente277funciones hasta40F427,
replay3/3: contadores,stencilFALSE ytexturaNULL. Seis setters/readbacksSDK pasan.
87Rust/10Python. Faltan perspectiva/mezcla/samplers/estados restantes yvalidación
integrada de fallos/vida; noI3/I4/S4 ni dibujo/título/jugabilidad concedidos.

## Aceptación I3 — 2026-11-23: preparación mínima de dispositivos

Se acepta **I3:1punto**, F3 **13/15**, proyecto **33/100**. No se cambian criterios
ni denominador. Las cifras12/15 de evidencias anteriores son históricas.

- engine-graphics-faults-20261123-001 completa la preparación gráfica40DAB0 y
  retorna1 alcaller439D10; comparación fuente3/3 (graphics-composed-differential).
  Entrada/teclado/ratón ysonido primario ya están en este mismo prefijo; su
  preparación yretornos nativos se mantienen. Ningún mando físico fue probado.
- SDKx86/x64 contrasta formatos/descriptores/dispositivo/D16/texturas/matrices/
  viewport y37 cambios deestado. Perspectiva se verifica contriángulo propio
  RHWvariable; no es una prueba depíxeles del juego. AdaptaciónADR-0005 explícita.
- Seis fallos deAPI controlados (primaria,búfer,Z,device,transformación,viewport),
  tres configuraciones cadauno: **18/18** recorridos equivalentes alcallerx86,
  retorno0 ybuffers deerror coincidentes. No se afirman averías reales delGPU.
  ResolverHRESULT aislado179/179; escrituras/pila/flags definidos/textos contrastados.
- Release nativo devuelve0 para todas las referencias propias adquiridas en los
  seis fallos ycaso normal. Sonido [0], entrada [0,0,0]. Textura/dispositivo,
  superficies/clipper yraíces se liberan antes de módulos/ventana; sin raíz9 diferida.
- Desconocidos/objetos liberados/valores no revisados se rechazan; sin punteros
  nativos enmemoria guest ni fallback aejecución original. 90Rust/10Python pasan.
  Auditoría183archivos sin cambios respecto al checkpoint anterior.

Alcance: preparación de dispositivos enventana para esta copia/estehost. Exclusivo,
mandos físicos, Lock/upload/renderizado/presentación ycompatibilidad completa de
APIs quedan fuera de esta aceptación, conpruebas de juego/modernización futuras.
**I4 yS4 siguen pendientes**: composición final/fallos/limpieza enel corte elegido
eintegración delworker real. El experimento deCPU residente corregido no concedeS4.


## I4 — comprobación preliminar solicitada, 2026-11-23

Sin conceder I4 ni S4: build engine-audio-streaming-20261123-002 pasa el corte
actual439D10 en tres variantes normales y tres con fallo controlado de creación
de dispositivo. Los registros/flags/efectos coinciden con x86 aislado que usa
respuestas Windows observadas. Todas las referencias de entrada, audio inicial
y gráficos comprobadas quedan en cero. Informes i4-quick-normal-001 e
i4-quick-device-fault-001 en out/f3-init.

Oráculo del constructor PCM propio pasa en i4-quick-audio-constructor-001.
El modo continuo, separado de la ventana integrada, llega a EOF con 9 pares
Lock/Unlock, verifica patrón inicial nativo y silencio final, estado2 y Release
[0,0,0]. No se presenta como una reproducción jugable ni como integración de
streaming en el recorrido principal. Pendientes: fallos de audio/hilos, cierre
repetido y composición final con vidas simultáneas necesarias para F3.


## Aceptación S4 — 2026-11-23: contexto y servicios mínimos de hilo/audio

Se acepta **S4: 1 punto**, F3 **14/15**, proyecto **34/100**. Criterio original:
contextos/primitivas necesarios por el código alcanzado, con vida, bloqueo,
señalización y errores. No se concede I4 ni compatibilidad completa del audio.

Evidencia de la aceptación (informes locales ignorados bajo out/f3-init):

- s4-final-constructor y cuatro s4-final-fault-* contrastan con x86 aislado la
  rutina418080, PCM, GUID, eventos/notificaciones, API/stdcall, memoria/registros/
  flags y limpieza. Fallos explícitos de buffer, Notify, posiciones y Thread:
  retorno0, campos limpiados, memoria/CPU restauradas y releases0. Son fallos
  controlados de contrato, no fallos reales provocados al hardware.
- s4-final-streaming contrasta worker417F20/refill417C50 hasta EOF, con APIs
  Windows observadas, escrituras PCM y estado de lector. Nueve pares Lock/Unlock;
  patrón inicial nativo correcto, ambas mitades nativas a cero en EOF, salida1,
  estado2 y referencias [0,0,0]. CW027F y CPU residente preservada.
- s4-final-creation-close y s4-final-stop comprueban cola de creación, parada
  fuente, consultas/Close y handle cero; callbacks propios con CPU restaurada.
- s4-final-same-VM-cycles-001:50 constructores/Play/Stop en la misma VM/raíz/
  clase/archivo,150 eventos y50 handles cerrados con BOOL1,98 interfaces
  anteriores liberadas y cleanup final [0,0,0]. Sólo tres slots COM usados;
  stacks/TEB se retiran y reutilizan, memoria/CPU vuelven al estado previo.
- 102 pruebas Rust y10 Python pasan; prueba explícita de audio local comprueba
  bytes contiguos/envueltos, Notify/STOP y acceso de otro hilo con lease.
  Regresión del prefijo integrado3/3 y auditoría de183 originales sin cambios.

Límites: fixture PCM propia con volumen mínimo, no audio del juego, PAC/otros
codecs, exactitud temporal entre CPUs ni mezcla perceptual. Cap16 hilos vivos,
una sombra Lock activa de2MiB, métodos/flags revisados; destinos desconocidos
fallan. La variación global de handles de Windows también ocurre en el SDK
independiente; no se afirma contador global constante. Se verificó propiedad
concreta y retorno de recursos de nuestro código. La composición simultánea
con ventana/gráficos reales y los contratos finales de F3 quedan para I4.


## Aceptación I4 — 2026-11-23: composición de inicialización

Se acepta **I4:1 punto**, F3 **15/15**, proyecto **35/100**. No cambia el
criterio ni el denominador. F3_ACCEPTANCE.md detalla el cierre y sus límites.

Misma sesión nativa: ventana/dispositivos del prefijo439D10 permanecen vivos
mientras el worker PCM fuente atiende notificaciones, rellena hasta EOF y
responde a Stop; el WndProc fuente procesa callbacks concurrentes. Composición
normal3/3, cuatro fallos de audio12/12, fallos gráficos18/18; releases comprobados0,
CPU/pila viva/raíces conservadas y regiones de worker retiradas. El prefijo
registrado antes del diagnóstico concuerda con x86 aislado y APIs observadas.
Revisión de fallo real CreateThread y rechecks finales3+3,104 Rust/10 Python y
prueba local de audio pasan. Fuente183 archivos coincide con auditoría previa.

El test PCM es fixture explícita y silenciada; no es una pista del juego ni su
recorrido de inicio original. Sin título/jugabilidad; F4 empieza después de este
cierre. La limpieza del harness es host y las diferencias aprobadas permanecen.
