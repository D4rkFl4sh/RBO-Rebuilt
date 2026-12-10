# F4 — Checkpoint: avance hacia título/menú (2026-11-24)

Revisión eficiente: el usuario prueba cuando lo decida y avisa al terminar
o cerrarse la ventana. Se leen registros completos entonces; no necesita esperar
monitoreo en vivo para pulsar teclas. Reservarlo para bloqueos o datos no guardados.
No se requiere una palabra de activación ni un aviso previo a la prueba.

## Última prueba y candidato — 2026-12-01

Prueba menu-20261201-000636-3412e453 sobre text-state-20261130-001:
1600x900, volumen10%, saltos de logos hechos manualmente por el usuario,
menú y Start Game. El usuario informa unos30 segundos negros antes del cierre.
Código1: falta0040F220, retorno00411169. Ya no falla en004153A0.
No se valida taberna ni se atribuye el cierre a resolución/volumen.

Candidato **out/f4-startup/depth-clear-20261201-001**, SHA-256
`b6ab65fc0373d4b95a658a0559eb8d356fb8a1cf980567389d24b9e8540d0f8b`. BuildOnly; no se ejecutó juego/GUI.
Traduce0040F220..0040F282: limpieza de profundidad condicionada y diagnóstico
HRESULT original.414B00 ya estaba traducida. Puente permite flags2, Z=1,
stencil0 y viewport completo, conservando HRESULT. No limpia color ni finge éxito.

Pasan97 regresiones, una prueba host con vtable simulada y seis casos AOT de
guardas, éxito, HRESULT positivo y errores conocidos/desconocidos. No prueban
renderizado real. Se verifican manifiestos/inputs/semillas y originales.

El usuario inicia desde el mismo launcher y avisa cuando termine o se cierre;
el asistente lee registros completos entonces, sin observación repetitiva,
abrir ventanas ni pulsar teclas. No hay salto automático de logos. Preferencias
1600x900 y10% conservadas. Limpieza sólo por indicación del usuario.
Pendientes: taberna/jugabilidad, Demonstration435C40, matriz00050005 y View Replay.
F4 permanece5/15, global40/100, jugabilidad aceptada0.

## Reutilización acotada y pruebas retomadas — 2026-11-30

El usuario vuelve a solicitar pruebas propias tras detener el control con Escape.
El último opening de prueba aceptó volumen0; falló en WM_PARENTNOTIFY0210/w201,
coordenadas del hijo de vídeo. Se añade ese forwarding escalar y su prueba.
La ejecución184720 distinta agota instrucciones en41263D; no se oculta ese resultado.

La gestión del heap ya reutiliza bloques liberados: mapa de asignaciones activas,
primer ajuste y coalescencia. Conserva64 MiB y mapa global128 MiB. La cuarentena se
retira sólo cuando todo el nuevo intervalo estaba liberado. GlobalAlloc0x40 aplica
cero también después de reutilizar. No se usa el primer tamaño del historial
para liberar una dirección con una vida nueva. Véase ADR-0006.

Pasan95 regresiones y una prueba host del forwarding. Candidato BuildOnly:
**out/f4-startup/heap-reuse-20261130-001**. Aún pendiente de su prueba de interfaz
antes de atribuir un avance a la entrada en taberna. Evidencia en el análisis
con el mismo prefijo. El volumen del launcher se mantiene.

## Pruebas propias y volumen del launcher — 2026-11-30

El usuario solicita que el asistente pruebe los cierres y añade selección de
volumen. AGENTS.md registra esa excepción para el EXE construido, sin autorizar
la ejecución de OG ni sustituir la aceptación de jugabilidad del usuario.

El registro del usuario menu-20261130-182704-4c1050bd supera la reserva de memoria
anterior: solicita18914440 bytes; luego tropieza con el límite de lectura8 MiB.
Se eleva sólo la transferencia síncrona a32 MiB en frontera guest y host mediante
una constante común; siguen prohibidos OVERLAPPED, escrituras y rutas externas.

Pruebas propias por interfaz con configuración aislada:

- menu-20261130-183132-8cccad5a: opening completo y título observados; la
  confirmación inyectada no evita la ruta de inactividad. Finaliza en435C40 por
  demostración no traducida. No cuenta como reproducción de Start Game.
- menu-20261130-183455-40c62f18, start-read001: Numpad4 confirma Start Game y
  supera la lectura anterior. Permanece negro mientras carga; después falla al
  pedir4194304 bytes con65185872 usados,6786853 vivos y58391279 liberados.
  Es el arena monotónico de64 MiB sin reutilización. No se concluye fuga del juego
  a partir de ese consumo acumulado; no se arregla subiendo otra vez el límite.

La comprobación de cuarentena se acelera mediante intervalos ordenados y búsqueda
binaria. Una matriz de accesos se contrasta con un oráculo por byte, incluyendo
liberaciones desordenadas/adyacentes y longitud cero. Benchmark sintético de100000
consultas con702 liberaciones:295573000 ns frente a13804600 ns en esta máquina,
sin extrapolar esa relación al tiempo total de carga. No añade reutilización.

El launcher añade volumen0–100% persistente, aplicado al reiniciar. El host usa
un archivo de configuración aislado para atenuar buffers secundarios y opening;
100% conserva los niveles fuente y0 silencia. Se mantiene independiente de la
lógica del juego y del volumen de Windows. Configuraciones antiguas usan100%.

Pasan92 regresiones y una prueba host pura de volumen. Validación del launcher
con PowerShell7 y Windows PowerShell5, sin ventanas. Candidato BuildOnly:
**out/f4-startup/volume-read-20261130-001**. Verificación de opening con volumen
desde la interfaz pendiente de completar antes de entregar este checkpoint.

Pendientes: reutilización acotada del heap, taberna, Demonstration435C40,
matriz00050005 y View Replay. F4 5/15, global40/100 y jugabilidad aceptada0.

## Start Game: presupuesto del heap — 2026-11-30

menu-20261130-181640-ec3171cc supera el comando literal anterior y se detiene
en GlobalAlloc, retorno423D9A, al agotar el arena acotado de32 MiB. El opening
registra96035 ms de posición y96145 ms reales. La llamada de423D94 reserva el
buffer solicitado por el cargador de recursos. El registro anterior no guarda
el tamaño de esa petición ni cuánto corresponde a reservas vivas/liberadas;
no se concluye que todos los tamaños sean correctos ni se descarta una fuga.

machine.rs amplía el arena contiguo a64 MiB, manteniendo base30000000 y todas
las direcciones del prefijo. El mapa agregado conserva su límite128 MiB. No hay
reciclaje: regiones liberadas siguen inaccesibles. Un aviso al cruzar el antiguo
umbral y cualquier agotamiento incluyen tamaño solicitado, uso, capacidad,
memoria viva/liberada, últimas seis reservas y último nombre/tamaño de archivo.
No se vuelcan bytes de recursos. El manejo completo de fallo de asignación sigue
pendiente: se detiene explícitamente en lugar de inventar éxito o memoria.

Pasan89 regresiones. La prueba nueva cubre40 MiB, límite exacto64 MiB, rechazo
sin mutación al excederlo, desbordamiento, canarios y protección tras liberar.
Tres casos adicionales ejecutan sólo el fragmento Rust423D89..423D9A con tamaños
sintéticos0/40/80 MiB: stdcall, éxito de40 y rechazo de80. La imagen inerte más
el contexto mapean103572356 bytes, por debajo del límite128 MiB. No hay lectura
de archivos, decodificación, bucle de juego, ventanas, gráficos ni audio.

Launcher seleccionado, BuildOnly: **out/f4-startup/start-heap-20261130-001**.
SHA-256: `fadfd34bb6e9fb60ce7205a9c9a159e5a4d597d282485d25f2682ed0a3158ad3`.
Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
opening; semillas independientes, preferencias conservadas y 183 originales intactos.
Evidencia: out/f4-startup/start-heap-analysis-20261130-001.
Pendiente: mismo launcher, Start Game al aparecer menú, confirmar con Numpad4
y comparar avance hacia taberna. No se acepta jugabilidad por ampliar un límite.
Demonstration435C40, matriz00050005 y View Replay siguen pendientes.
F4 5/15, global40/100, sin cambios.

## Start Game: comando literal; demostración registrada — 2026-11-30

menu-20261130-145308-b43afacf termina opening a 96035 ms, transcurridos96090 ms,
y después alcanza el cálculo de la escena Start Game; no vuelve a fallar en IME.
Esta prueba y menu-20261130-145535-ad8a52af se detienen en formateador CRT,
retorno43D1FD. El formato es el nombre literal set_command_check_data, no una
ruta indexada. Se admite copia exacta de formatos ANSI sin %, sin leer varargs.
Se mantienen límite de 64 bytes de lectura, memoria escribible y no solapamiento.

Pasan 88 regresiones sin interfaz. Un caso adicional ejecuta sólo la preparación
Rust 43D1D0 con un objeto sintético: verifica texto, retorno22, borrado de1204
bytes, canarios y argumentos cdecl conservados. Se detiene antes de buscar el
comando en el script. No valida toda la taberna ni ejecuta juego/ventanas/audio.

El vídeo del usuario muestra base v1.100, demostración de partida automática y
retorno al título; Start Game conduce a la taberna y pregunta por participantes.
Véase BASE_TITLE_DEMONSTRATION_REFERENCE.md. En el último registro aparece un
destino no traducido diferente:435C40, retorno43927A, inicialización de escena0/1.
Se analiza esa raíz (965 instrucciones nuevas,44 propietarios) sin incorporarla
todavía al AOT. Su contador original de atracción1800 ticks permanece intacto.
La demostración no queda aceptada ni implementada por documentarla o analizarla.

Launcher seleccionado, BuildOnly: **out/f4-startup/start-literal-20261130-001**.
SHA-256: `f63acf56f0d64cfd06b67927cecbd81eb786f0e28de47ae7da02da78ac691263`.
Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
opening, semillas independientes, ajustes conservados y 183 originales intactos.
Evidencia: out/f4-startup/start-literal-analysis-20261130-001.
Prueba pendiente: elegir Start Game al aparecer el menú y comparar avance hacia
taberna. Esperar a Demonstration aún puede cerrar por435C40. Matriz00050005 y
View Replay permanecen pendientes. F4 5/15, global40/100, sin puntos nuevos.

## Dos rutas: final del opening y Start Game — 2026-11-30

El usuario distingue dos fallos con start-filenames001:

- menu-20261130-144126-6516a23b: opening termina a 96035 ms, con 96144 ms
  transcurridos; después falla el marshalling de WM_IME_NOTIFY (0282), w=1, l=0.
  Corresponde a IMN_CLOSESTATUSWINDOW; ya se admitía la apertura w=2. Se conserva
  el comando y el marco nativo para DefWindowProc. Se mantiene el rechazo de
  otras notificaciones sin esquema y no se modifica el reproductor ni su reloj.
- menu-20261130-144333-8f9edb2b: al saltar opening alcanza menú y Start Game
  supera los nombres DAT/FOB; falta SHLWAPI!PathRenameExtensionA, retorno 46C830.
  Se añade la operación sobre cadenas con buffer MAX_PATH propio. Windows
  conserva sus reglas ANSI/DBCS; ningún puntero guest se entrega a la API.
  No se renombra ni escribe ningún archivo. Se verifican destino de 260 bytes,
  terminación y separación de entradas antes de solicitar el servicio.

Pasan 87 regresiones y dos pruebas host seleccionadas sin ventanas ni archivos:
notificaciones IME 1/2, rechazo de payloads desconocidos, sustitución/adición de
extensión, bytes ANSI y límites. Cuatro casos adicionales ejecutan sólo el
wrapper Rust 46C820 con nombres sintéticos: retorno, pila stdcall interna/cdecl
externa, canario de memoria y fallo por longitud sin escritura. El host sólo
obtiene el módulo de este proceso e invoca la edición de cadena SHLWAPI. No hay
bucle de juego, reproducción, gráficos, ventanas ni instrucciones originales.

Launcher seleccionado, BuildOnly: **out/f4-startup/start-path-ime-20261130-001**.
SHA-256: `db90acec25404868573f3790535adb4a848edfaaba9a02f4a87073cf1e82288e`.
Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
opening; semillas independientes, preferencias conservadas y 183 originales intactos.
Evidencia: out/f4-startup/start-path-ime-analysis-20261130-001.
Pendiente del usuario, en dos ejecuciones: dejar terminar opening y probar
Start Game; después repetir saltando opening con Numpad 4 y probar Start Game.
No se acepta el retorno al menú tras opening sólo por la prueba de marshalling.
La matriz 00050005 y View Replay siguen pendientes. F4 5/15, global 40/100.

Referencias de contrato:
[IME close status](https://learn.microsoft.com/en-us/windows/win32/intl/imn-closestatuswindow),
[PathRenameExtensionA](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/nf-shlwapi-pathrenameextensiona).

## Start Game: nombres de recursos DAT/FOB — 2026-11-30

La prueba menu-20261130-143338-e141c71a con start-fidiv001 supera la división
anterior y falla en wsprintfA, retorno 0043D4B9. El formato leído estáticamente
en 0048A390 es %s.dat. La misma rutina 43D480 también usa %s.fob en 0048A388,
llamada 43D4F8. Se admiten ambos casos exactos mediante el servicio existente
de concatenación, manteniendo bytes ANSI, NUL, longitud sin terminador y cdecl.
El resultado debe caber en los 260 bytes locales; se rechazan solapamientos,
memoria no escribible y formatos no revisados. No se interpreta el contenido
del nombre como una nueva cadena de formato ni se modifica ningún recurso.

Pasan 86 regresiones sin interfaz. Cuatro casos aislados usan los fragmentos
Rust compilados de ambas llamadas con nombres sintéticos ASCII y ANSI que
contienen un signo %. Comprueban bytes, retorno y argumentos cdecl conservados.
Sólo invocan la concatenación: no cargan recursos ni ejecutan el bucle de juego,
ventanas, gráficos, audio o instrucciones originales.

Launcher seleccionado: **out/f4-startup/start-filenames-20261130-001**; BuildOnly.
SHA-256: `5f711e5d4ea7680e4d6e28207726071088552da9f1d0537085bf29a380835c1f`.
Verificados 91 entradas propias, 2344 fuentes generadas, cinco segmentos,
lock/EXE y opening; dos semillas independientes. Los 183 originales no cambian.
Evidencia: out/f4-startup/start-filenames-analysis-20261130-001.
Prueba manual pendiente desde el mismo launcher: Start Game, Numpad 4.
La matriz 00050005 y View Replay siguen pendientes por separado.
F4 5/15, global 40/100 y jugabilidad aceptada 0, sin cambios.

## Start Game: división de historial fraccionario — 2026-11-30

menu-20261130-142104-7494b120 supera el límite anterior y se detiene en
004600E8: FIDIV operand history not implemented, retorno 00460129. La rutina
4600D0 multiplica el tiempo por 90 antes de dividirlo: su resultado ya no tiene
la etiqueta de carga entera que exigía fidiv32. Se añade división extendida por
un entero ampliado exactamente; no se omite la transición ni se cambia su curva.
La ruta racional existente de cargas enteras se conserva, junto con PC/RC.

Pasan 85 regresiones sin interfaz. Además, un programa aislado comprueba la
rutina Rust compilada y su conversión final con cinco entradas sintéticas:
inicio/mitad/final, avance, retroceso y valores negativos. Comprueba resultados,
pila cdecl y FPU equilibradas, con cero solicitudes host. No ejecuta el bucle de
juego, ventanas, gráficos, audio ni instrucciones originales. No sustituye la
validación visual del usuario ni demuestra compatibilidad de todo el juego.

Candidato: **out/f4-startup/start-fidiv-20261130-001**.
SHA-256: `ac9043938e9b85a686395863cc3019e69528614eb86f9aa25cf740ed53e04260`.
Se prepara sólo con BuildOnly; selección tras comprobar manifiestos y semillas.
Evidencia: out/f4-startup/start-fidiv-analysis-20261130-001.
El patrón de matriz 00050005 sigue pendiente de investigación; no se sustituye.
View Replay permanece pendiente por separado. F4 5/15, global 40/100 sin cambios.
Siguiente paso manual: mismo launcher, seleccionar Start Game y confirmar con
Numpad 4; informar hasta qué pantalla llega y si vuelve a cerrarse.

## Start Game: agotamiento de identidades COM — 2026-11-30

menu-20261130-140443-3c08e55e supera el bloqueo numérico y se detiene en
"Bounded guest COM identities exhausted". El límite de 64 celdas corresponde
al runtime de pruebas, no a una regla del juego. El banco antiguo está justo
antes de las vtables: no se amplía sobre ellas. Se conserva su dirección y se
añaden 4032 celdas en 76010000, con capacidad total finita de 4096 (16 KB).
La conversión inversa y el reciclaje explícito existente reconocen ambos bancos.
No se reutilizan objetos activos ni se cambia aquí la liberación de gráficos.

Pruebas sin interfaz: 84 regresiones y una prueba host que reserva todo el banco,
comprueba agotamiento, reciclaje sólo de una celda liberada, rechazo duplicado y
vtables protegidas, sin crear ventanas ni recursos COM nativos. El agotamiento
futuro incluirá contadores para investigar la vida de recursos.

La traza numérica observó 00050005 en la matriz leída por 40FEEF y operaciones
posteriores. Se conserva ese subnormal; no se acepta todavía su procedencia ni
la corrección visual del render. No se fuerza una matriz identidad para avanzar.

Launcher seleccionado: **out/f4-startup/start-com-20261130-001**.
SHA-256: `ece6b194362cdf23c39103f1cd3853283ed684bd7753aa4502848f78319213fe`.
Verificados 91 entradas propias, 2344 generadas, cinco segmentos, EXE/lock y
opening; semillas aisladas. Prueba visual pendiente del usuario en Start Game.
View Replay continúa pendiente por separado. F4 5/15, global 40/100 sin cambios.

## Start Game: transformación gráfica y operandos IEEE — 2026-11-30

La prueba menu-20261130-135105-a9e88d29 con start-script001 supera el lector
que antes faltaba y llega a 40FEEF (FMUL m32, matriz leída mediante A33340).
La aritmética rechazaba el operando por ser subnormal, infinito o NaN; el registro
anterior no conserva el patrón exacto. No se afirma que la matriz sea correcta
ni se interpreta el valor local 43FA0000 mostrado como caller como un retorno real.

Se implementan los casos IEEE en aritmética enmascarada y carga m32, propagación
de flags/payloads, suma y comparación no ordenada. Se mantienen los controles de
codificación extendida y máscara, y límites trigonométricos. No se fuerzan ceros
ni se sustituyen los valores. Los primeros 16 operandos especiales de FMUL se
registran con PC/dirección/bits/ST0/control para investigar cualquier fallo posterior.
83 pruebas propias pasan sin interfaz, incluyendo PC/RC y entorno host.

Launcher seleccionado: **out/f4-startup/start-ieee-20261130-001**.
SHA-256: `8ec8a763799365a4f23f2ffcd62ec4c72986fad648ab69d9159e8a64db33110c`.
Verificados 91 entradas propias, 2344 generadas, cinco segmentos, lock y EXE;
semillas independientes y opening conservado. No se ejecuta el juego por el asistente.
Pendiente: el usuario vuelve a probar Start Game desde el mismo launcher y
comunica resultado. View Replay sigue pendiente por separado. F4 conserva 5/15,
global 40/100 y F5 sin jugabilidad aceptada. Evidencia en start-ieee-analysis-20261130-001.

## Corrección del lector de scripts de Start Game — 2026-11-30

El usuario identifica dos ejecuciones diferentes con start-scene-20261130-003:

- Start Game: menu-20261130-132958-b31f6600, destino no traducido 004288E0,
  caller 00428CD4, dentro del despachador FOB 00428AA0.
- View Replay: menu-20261130-133044-5a35638c, destino 00451440, caller 00439319.

La atribución inicial del registro más reciente a Start Game era incorrecta.
La comprobación estática de tablas confirma Start Game -> escena 4 y la segunda
opción identificada por el usuario como View Replay -> escena 10. No se afirma
que 451440 sea una pantalla intermedia de Start Game. View Replay sigue pendiente.

Se amplían los lectores de instrucciones FOB invocados por el despachador existente,
incluido 4288E0 y su tabla de seis casos. Se revisan también las llamadas directas
del cuerpo ya compilado 428AA0..428E54: la auditoría anterior sólo recorría los
intervalos nuevos y no cubría esas ramas antiguas. La nueva comprobación no deja
destinos directos pendientes en ese cuerpo ni en los nuevos lectores seleccionados.
Los metadatos están en start_script_ranges.rs; los cuerpos derivados sólo en out.

Se añaden JECXZ (ECX completo, sin decrementar ni leer flags) y REPE CMPSB, con
dirección, contador y efectos precisos tras un fallo de memoria. Pasan 81 pruebas
de regresión sin interfaz. Un programa aislado ejecuta el lector Rust compilado
con ocho datos sintéticos: seis códigos y dos valores fuera de rango; comprueba
cursor, retorno y pila equilibrada, con cero peticiones host. No hay bucle de
juego, gráficos, audio ni ejecución de instrucciones originales en esa prueba.
Ese alcance no acepta los argumentos no vacíos ni todo el lenguaje FOB.

El launcher selecciona **out/f4-startup/start-script-20261130-001**, SHA-256
`09f879d903e6a95279f334538e2243efe0d519c65dc0bc6d83a8de4d8350c943`.
Verificación: 91 entradas propias, 2344 fuentes generadas, cinco segmentos de
imagen, ejecutable/lock y opening; dos semillas copiadas independientemente.
El launcher raíz y los ajustes conservan sus hashes. La prueba visual está
pendiente del usuario: abrir el mismo RBO-Native.exe e intentar Start Game.
Evidencia en start-script-analysis-20261130-001 y build-only-validation.json.
F4 sigue 5/15; global 40/100; no hay nueva jugabilidad aceptada.

## Candidato para probar Start Game — 2026-11-30

Después del mantenimiento se continúa desde el título/menú y arrastre confirmados.
El launcher único selecciona `out/f4-startup/start-scene-20261130-003`, objetivo
`start_scene`. Ejecutable SHA-256:
`dcd8feaa8d26472d0ba604607296fe3df5a1b0360a22faa9a4f0f38e02926d83`.
El ejecutable raíz del launcher y las preferencias del usuario no cambian.
Se conserva fixed-window-20261130-001 para comparación y recuperación.

El candidato incorpora la liberación compartida del título y las entradas fuente
4068C0/406980/406B00 (inicialización/carga), 408C70 (actualización), 40D210 (dibujo)
y 4069E0 (liberación), con dependencias seleccionadas por recorrido estático.
Metadatos propios en start_scene_ranges.rs; cuerpos derivados e imagen sólo en out.
112 descriptores de tablas revisados, cero saltos indirectos sin tabla resuelta
en ese recorrido y cero destinos directos faltantes en el ejecutable compilado.
Esto no resuelve por sí solo todas las llamadas indirectas, imports o scripts.
Se excluye el literal 0x404040 usado como máscara de color: no es un callback.

Se amplían operaciones x87 usadas por la escena con precisión extendida, PC/RC,
TOP/POP y conservación del entorno host; se añaden STOSW y los formatos exactos
de hojas de habilidades (1..3) y rutas de slots (1..15). No hay atajos de éxito
ni ejecución x86 original. No se autoriza escribir guardados en la instalación.

Pasan 79 pruebas propias sin interfaz. Compilación sólo BuildOnly. Verificados
90 entradas propias, 2044 fuentes generadas, cinco segmentos de imagen y hashes
de ejecutable/lock/configuración/opening. Copias regulares independientes de
SystemConfig.cnf y TARanking.sav; se reutiliza el AVI preparado sin duplicarlo.
Detalle en build-only-validation.json y manual-inputs-validation.json del build.

**Prueba pendiente del usuario:** abrir RBO-Native.exe, Iniciar, elegir Start Game
con W/S y confirmar con Weak Attack (Numpad 4 por defecto). Informar qué pantalla
aparece o si se cierra. Resultados automáticos bajo out/manual-tests. View Ranking
sigue pendiente: su entrada 44CE80 no está traducida en este candidato.
No hay aceptación visual ni de jugabilidad por parte del asistente.

F4 conserva 5/15 y global 40/100. La traducción inicial del recorrido jugable se
registra como trabajo de F5 en curso, con 0 puntos aceptados y sin nivel jugable
verificado. No cerrar F4/F5 por compilar o por ampliar intervalos.

## Arrastre y navegación confirmados; salidas de menú incompletas — 2026-11-30

Usuario confirma que puede mover ventana sincrash y subir/bajar por menú con
fixed-window001. Al elegir StartGame/ViewRanking, ambos registros014527-931b34e5
y015251-9d569576 se detienen en46BB30, caller439445: liberación común del título.
No inferir fallo distinto en cada pantalla ni aceptar Exit limpio sólo porque
el usuario no haya reportado un fallo en esa opción.

menu-release-20261130-001 añade46BB30..46BB7E y46B570..46B58A. Registra liberación
de recursos por sourceRelease, puesta aNULL y salto a limpieza ya seleccionada.
Compilación sin juego/GUI; no basta para declarar seleccionables las opciones.

Rutas siguientes identificadas: StartGame -> estado4, init4068C0/406980/406B00;
ViewRanking -> estado3, init44CE80/44CF00/44CFB0. No están traducidas en perfil
actual. Análisis parcial de dependencias en menu-transitions-analysis-20261130-001:
150funciones visitadas, frontera restante45; los rangos son candidatos de análisis,
no funciones autoaceptadas. No convertir este recorrido en cobertura o progreso.

El launcher continúa en fixed-window001, último candidato validado por usuario.
No seleccionar menu-release001 para pedir una prueba destinada a fallar de nuevo
en entradas siguientes conocidas. Próximo trabajo: primera pantalla real de
StartGame como prioridad jugable; Ranking mantiene camino separado. No hay
juego/primer nivel aceptado. Actualizar preparación de prueba cuando una ruta
nueva sea comprobable por usuario.

## Tamaño fijo solicitado y candidato de arrastre — 2026-11-30

Usuario confirma fijar cliente al tamaño elegido en launcher; no siempre640x480.
fixed-window-20261130-001 quita marco redimensionable/maximización y limita
propuestas de tamaño de Windows, preservando movimiento. Render interno sigue
640x480; primerPresent aplica cliente seleccionado y luego se bloquea el tamaño.

Arrastre anterior: validación move/size fallida sin valores en013229/013250.
Se elimina requisito erróneo wParam==0 para WM_MOVING (parámetro sin uso según
Microsoft). Tests sin UI permiten valores reservados/anchos opacos y prueban
que fijar dimensiones no cambia posición, flags ni HWND nativos. No se inicia
juego por asistente; nuevo comportamiento necesita validación del usuario.

Resolución original: usuario se refería a RBOEx3Config.exe/J.exe al mencionar
1024x768. Etiquetas encontradas en ese configurador no prueban cómo utiliza
Ex3 la opción.640x480 es render de nuestra recompilación actual, no límite
nativo demostrado para Ex3. Esta investigación no cambia nuestro perfil base.
F4 continúa5/15; título aceptado, ventana/navegación aún por validar.

## Menú observado; navegación y arrastre pendientes — 2026-11-30

Usuario confirma menú visible, incluso saltandoCaution; no puede interactuar y
arrastre aún falla. Se acepta sólo criterio título5/5 deF4: total5/15, global40/100,
jugabilidad0. Criterios/pesos sin cambios; ver F4_ACCEPTANCE.md. F5 no iniciada.

Dos bloqueos observados: WM_MOUSEACTIVATE0021 con HWND/bitfields no admitidos
(011519-f365182a) y sonido de menú Playflags0 rechazado (011754-4d11a93b,
caller417799). Este sonido se llama antes de actualizar cursor/confirmar, por
lo que fallo de sonido puede bloquear navegación aunque se hayan leído teclas.

menu-input-20261130-001 conserva reproducción cíclica1 y añade one-shot0 con
HRESULT nativo, sin forzar loop ni silenciar el error. Mensaje de activación
mantiene HWND nativo y bitfields escalares. Pruebas sin UI verifican ABI/flags y
punteros opacos. Compilación sin iniciar juego; candidato pendiente del usuario.

## Candidato de texto del título — 2026-11-30

Usuario confirma apertura hasta opening en1024x768 y1280x720. Fallo actual
40EC60 no traducido, caller40EB96, en el rasterizado de texto del título.
title-text-20261130-001 incorpora callback fuente de clasificación/avance de
texto, pasado por dirección en40EB67. No cambia resolución o tiempos del vídeo.

138 funciones auditadas estáticamente con referencias a punteros de código;
ningún candidato de puntero sin seleccionar en ese recorrido. Destinos CRT de
terminación/localización permanecen sin cobertura dinámica: no es equivalencia
de todo el menú. Tabla fuente del base [0,7,2,-1] confirma3 opciones esperadas.

RBO-Native.exe se mantiene; sólo se actualiza current-build.json al nuevo
candidato verificado. Prueba pedida: esperar sin teclas hasta que termine opening
y comprobar si aparece título/menú, después W/S. Abrir partida sigue fuera del
alcance probado. Ninguna prueba visual por asistente ni aceptación del menú aún.

## Corrección candidata de arranque escalado — 2026-11-30

Unificado001 falla antes deCaution:415E60 no traducido, caller438DB8, registro
menu-20261130-010047-676ed8ab. La primera presentación1024x768 genera WM_MOVE;
la ruta fuente requiere getter415E60 y helper46C370, ahora añadidos a AOT.
SetForegroundWindow sólo usa handle principal propio y BOOL nativo. No se evita
la ruta fuente de movimiento ni se deshabilitan protecciones de memoria.

unified-launcher-20261130-002 se compila sin abrir juego. Se seleccionará tras
verificar EXE/fuentes; se sigue usando RBO-Native.exe. Repetir arranque sin
teclas y comprobar si ahora apareceCaution. Ninguna aceptación nueva por compilar;
sin puntos F4 ni afirmación de menú/salto corregidos.

## Launcher unificado — 2026-11-30

Nueva entrada estable RBO-Native.exe, con scripts de GUI/runner propios y puntero
out/launcher/current-build.json. Preferencias persistentes de resolución/8 teclas.
Render640x480, presentación estirada al tamaño elegido, nombre de ventana fijo.
Ver LAUNCHER.md para uso/actualización y límites. No volver a crear accesos con
nombres de prueba nuevos; los anteriores se conservan, no se eliminan.

Candidato unified-launcher-20261130-001 compila sin iniciar juego. Añade fill0
real de textura administrada (Lock/Unlock) y diagnóstico de objeto/servicio/caller.
Test con COM falso propio, sin ventana, pasa: padding, errores y unlock comprobados.
64 pruebas runtime/recomp sin fallos; mapeo de teclasPS y perfilPython pasan.
Pruebas visuales de GUI, escala, título/menú y salto quedan a cargo del usuario.

Últimos errores tras opening: Unknown/released surface. Dos cierres manuales
posteriores sin error capturan escena8; Numpad4 confirmado por usuario. No se
afirma que ambos fallos tengan idéntica causa ni que ya estén corregidos.
Sin puntos nuevosF4, cambiosOG o descargas. Recuperación own-before en
out/maintenance/20261130-launcher, fuera del repositorio publicable.

## Candidato de movimiento de ventana — 2026-11-30

menu-20261130-002828-a03d67ae termina al mover ventana: mensaje0112/F012 no
admitido. title-menu-20261130-005 añade protocolo de movimiento y transición de
captura, conservando parámetros nativos para DefWindowProc. Test propio de
mensajes aprobado; sin nueva prueba visual del asistente. No es confirmación
de que el menú ya sea visible: el último registro sólo demuestra ese bloqueo.

PRUEBA_MENU_RBO.exe mantiene perfilWASD/Numpad y opening validado. Permite mover
mediante marco/barra; sesión manual bloquea redimensionado/maximización para
preservar cliente640x480. CerrarX sigue siendo la salida del harness.
Prueba del usuario pendiente: arrastrar barra/tocar borde y continuar arranque.

## Candidato de título/menú base — 2026-11-30

Se prepara title-menu-20261130-003 y acceso separado
out/manual-tests/PRUEBA_MENU_RBO.exe. Conserva opening006 y su AVI validado.
No se ha ejecutado el juego por el asistente; título/menú siguen pendientes
de validación visual del usuario. No se declaran nuevos puntos F4.

Cambios: formato fuente DemoReplay%02d.rep para0..6, con ABI cdecl y memoria
comprobada;14 cuerpos de título/cursor/fade/sonido/lowercase añadidos a AOT.
Revisión estática de aristas distingue destinos compilados de ramas CRT de
terminación/error o localización no demostradas. No es cobertura de ejecución.

--live-menu, exclusivo de title-frame, permite continuar después del corte del
primer dibujo439683. Límite de pared300s e instrucciones del perfil conservados;
la X finaliza el harness de prueba sin exigir que la ruta fuente Exit/cleanup ya
esté completa. No cambia selección, movimiento o confirmación de la escena.
No equivale a validar Exit del juego. Se mantiene el modo congelado anterior.

prepare_manual_controls.py crea KeyConfig.cdt local de328bytes/version0. P1:
W/S/A/D, Numpad4/5/6/1; orden/tipos revisados en438A50/4373D0, scancodes en SDK.
Noveno slot conservaQ del preset fuente sin asignarle una función nueva. P2/P3
sin asignación en este perfil de prueba para evitar conflictos de teclado;
no define la configuración final multijugador. Menú fuente confirma con bit10h
(Weak Attack); aún falta prueba física. Nunca se escribe configuración en OG.

Prueba pedida: dejar terminar opening, comprobar título y menú base, mover cursor
conW/S y cerrar conX. No iniciar partida ni asumir Ranking/Exit funcionales.
Resultados en out/manual-tests/menu-<fecha>-<id> con configuración independiente.

## Controles definidos por el usuario — 2026-11-30

Perfil solicitado para las próximas pruebas de teclado del juego base:

| Acción | Tecla |
| --- | --- |
| Arriba | W |
| Abajo | S |
| Izquierda | A |
| Derecha | D |
| Weak Attack | Numpad 4 |
| Strong Attack | Numpad 5 |
| Guard | Numpad 6 |
| Special | Numpad 1 |

Numpad designa teclado numérico, no la fila superior de números. Estas son
preferencias confirmadas, todavía no una prueba de controles físicos funcionales.
No se asignan Confirmar/Cancelar a ataques por suposición ni se fijan controles
de otros jugadores. La correspondencia con acciones fuente de menú se verificará
al continuar el título; no se modifica la semántica del juego para imponerla.

La configuración local KeyConfig.cdt ya dispone de lectura y redirección de
escritura aislada, con fixtures anteriores; falta revisar el orden de acciones y
tipos/códigos antes de generar el perfil binario real. No se ha cambiado el
ejecutable006 ni los accesos existentes por registrar estas preferencias. OG
permanece de sólo lectura. Pruebas físicas/visuales exclusivamente del usuario.

## Confirmación manual del usuario — 2026-11-25

### Opening006 validado y referencia de menús

Usuario confirma que el opening se reproduce correctamente. Registro de sesión
opening-20261125-123944-0e553faa: longitud96035ms, posición final96035ms y tiempo
real96109ms. Resultado audiovisual aceptado por usuario para este candidato.
No confirma equivalencia audiovisual de todos los equipos ni del juego entero.

El mismo registro se detiene después en wsprintfA, caller46B6FB. Por tanto,
no se da por validado título/menú nativo a partir de la descripción del flujo
esperado que aporta el usuario. Próximo bloqueo registrado: contrato de formato
en la ruta de carga posterior al opening, sin omitirla ni fabricar un menú.

Referencia indicada por el usuario para la secuencia opening -> título -> menú:

- Juego base: Start Game, View Ranking, Exit.
- Base + Ex1/Ex2/Ex3: Normal mode, Arena mode, Utility, View Ranking, Exit.

Especificación de comportamiento aportada por usuario; primero completar el
menú base. No mezclar opciones de expansiones en la ejecución del base ni dar
soporte a expansiones por mostrar sus nombres. Sin cambios de runtime o puntos.

### Candidato006 tras rechazo de reproducción005

Usuario: opening no se ejecutó. Log conservado de123605-45de3ea8: parada antes
del final, sin datos suficientes para determinar su causa.006 conserva AVI
RGB24/PCM y usa controladorMCI DirectShow en vez deMCIAVI. Añade diagnóstico y
ventana de arranque2s únicamente para estado detenido en posición0; las paradas
prematuras continúan siendo error. Una prueba propia de esta política pasa.
Compilación exclusivamente; nueva validación audiovisual pendiente del usuario.
PRUEBA_OPENING_RBO.exe actualizado a006;005 y su evidencia se conservan.

### Candidato005: velocidad del opening pendiente de nueva prueba

Usuario confirma reproducción en004 pero acelerada; grabaciones en
C:/Decompiler/Projects/RBO-Native.mp4 y Normal Behaviour.mp4. Comparación digital
de audio estima aproximadamente2x en nativo frente a referencia; diferencia
de Caution por traducción aceptada. No hay nueva prueba visual del asistente.

005 usa copia local decodificadaAVI RGB24/PCM, reloj29.97fps/44100Hz,96.029267s,
en out/f4-startup/opening-clock-asset-20261125-001. Los hashes de vídeo/audio
decodificados coinciden con original; datos fuente intactos. MCI avivideo
sustituye experimentalmente MPEG en este candidato; no se declara corregida
la anomalía antes de que el usuario lo pruebe. Acceso PRUEBA_OPENING_RBO.exe
apunta a005. Cache2.670GB compartida, no copiada por sesión ni distribuible.

También se conserva el error posterior de004: wsprintfA fuera del contrato
desde46B6FB. Llegada al título no validada. No se cambian puntos ni aceptación.

### Corrección candidata004 tras fallo manual

Ambas ejecuciones manuales de opening003, conservadas en out/manual-tests/
opening-20261125-121053-ce5a9bb9 y opening-20261125-121259-a27c4834, fallan
con destino no traducido46C730, caller439E18. stdout vacío: no se afirma
reproducción visual/audible a partir de estos registros.

opening004 incorpora46C730..46C76F,18 instrucciones revisadas: PeekMessageA,
comprobación WM_QUIT, TranslateMessage y DispatchMessageA. Son servicios ya
implementados; no se omiten mensajes ni se cambia el orden de la escena.
Se compila sin ejecutar juego; mismo acceso PRUEBA_OPENING_RBO.exe apuntará a004.
La prueba audiovisual y continuación al título siguen pendientes del usuario.

### Nuevo candidato para prueba: opening-20261125-003

Acceso separado: out/manual-tests/PRUEBA_OPENING_RBO.exe. Integra el opening en
la misma ventana mediante servicios multimedia Windows, con sonido y velocidad
normal solicitados. La lógica de escena sigue AOT; el módulo de reproducción
es una sustitución explícita de plataforma. No equivale a traducir DirectShow.
BuildOnly permite compilar sin abrir juego; el usuario realizará toda inspección
de imagen/audio. No hay todavía confirmación de película ni título.63 tests
propios pasan sin fallo; F4 mantiene puntos hasta aceptación por entregables.

Prueba solicitada: esperar sin teclas a que terminen los logos y la película,
observar continuidad, velocidad y audio. Conservar native-errors.log si cierra
o falla. El avance posterior al vídeo sigue experimental. Repetir en un proceso
nuevo genera configuración aislada y no modifica la instalación original.

El usuario ejecutó PRUEBA_LOGOS_RBO.exe y confirmó que llegó al tercer logo.
Siguiente objetivo indicado: reproducir opening después de Gravity. Esta
confirmación no valida película, audio ni título, ni completa entregables F4.
No se recibió una grabación o logs nuevos en este intercambio.

Se inicia revisión estática de película: scripts/map_opening_movie.py verifica
el SHA del base y conserva mapa/listado local en
out/f4-startup/movie-map-20261125-001.18 entradas agrupadas por responsabilidad;
438560 configura,44C5B0 inicia mediante44C0F0, que llama CoCreateInstance,
convierte la ruta a UTF16 y usa interfaces COM aún sin fronteras implementadas.
4386B0 consulta entrada/estado/finalización; la transición fuente a título
depende del resultado de esta actualización. La liberación también necesita
contratos COM; no basta con traducir el inicializador ni abrir un reproductor
externo tras cerrar el proceso.

No se cambió runtime ni ejecutable. No se abrió juego ni reproductor. La siguiente
implementación requiere marshaling x86/x64 de las interfaces usadas, resolución
de ruta bajo los datos autorizados, reloj audiovisual, eventos de fin/salto y
liberación. Verificación visual exclusivamente por el usuario cuando exista
un nuevo build; el ejecutable actual sigue sin reproducir opening.


## Trabajo detenido — checkpoint002 guardado

Se alcanzó la reserva de uso confirmada por el usuario. No quedan probes ni
compiladores activos. No se publican porcentajes de cuota.

El build018 recorre advertencia y logos hasta la inicialización de la película:
438560 no traducido, caller4393D5. Se observaron FrenchBread y Gravity en la
ventana nativa. El título aún no fue alcanzado; no hay nueva prueba manual de
menú disponible. El acceso al visor024 aprobado sigue intacto.

- Comando4110E0 y estados alfa incorporados: SDKx86/x64 valida habilitación0/1
  y las256 referencias de byte, con lectura nativa. No es equivalencia de píxeles.
- TitleFrame usa1.000M instrucciones y guardia de180s por sesión; no cambia
  el reloj ni las transiciones fuente. El presupuesto anterior128M agotó013.
- Dependencias revisadas de carga/dibujo del título y raster de fuentes compilan;
  no se ha demostrado su ejecución. IMUL completoEDX:EAX cuenta con regresión.
- Visor para439683 y captura title-frame.bmp implementados, pendientes de
  validación dinámica. No se entrega ni reemplaza el acceso del usuario.
- Intentos de salto conZ/Return conservados en title-skip-test001..003. No se
  demostró que activaran la ruta fuente. Revisar bindings/adquisición real antes
  de afirmar que existe un fallo de traducción de controles; el024 histórico
  registra Acquire denegado, pero no establece la causa en los intentos nuevos.
- Validación final:120Rust/0fallos/1ignorada y15Python aprobadas;697/697 inputs
  de build018 íntegros, EXE coincide con manifiesto y hash delrbo.exe intacto.
  title-final-validation-20261124-001.json y logs de regresión003/Python001.
- Almacenamiento:92.485GB lógicos, bajo150GB; sin limpieza histórica.
- Checkpoint actual: out/f4-startup/TITLE_PROGRESS_CHECKPOINT_20261124_002.json.

Próximo: revisar entrada física y bindings para salto normal, continuar el módulo
de película438560 con tiempos/audio correctos y alcanzar escena2. Validar la
imagen del título antes de pedir nuevas comparaciones al usuario. F4 conserva
0/15, global35/100 y jugabilidad verificada0; no se cambian criterios ni pesos.

## Checkpoint anterior — detenido al alcanzar la reserva fijada

El nuevo perfil title-frame compila y006 ejecuta laSession nativa, pero se detiene
visiblemente en45FF50, llamado desde401E6C durante la salida de la advertencia.
No se ha llegado al título/menú; no hay nueva prueba manual de título disponible.
El acceso delvisor024 permanece intacto. F4 sigue0/15; global35/100.

- Nuevo perfil añade entradas fuente revisadas de título yliberación/transición;
  selección/compilación no significa que esos cuerpos se hayan ejecutado.
- MOVSW soportado mediantecopy2bytes comprobado;119Rust/0fallos/1ignorada pasan
  en title-regression-20261124-001.log. No son pruebas de aceptación del título.
-001: selección duplicada439410;002:MOVSW faltante;003/004/005:runner omitía
  Session en su lista deperfiles;006 corrige todas las listas yexpone frontera real.
- Conservar errores ybinarios. Noverification de006 ni nuevo mérito visual.
- Checkpoint: out/f4-startup/TITLE_PROGRESS_CHECKPOINT_20261124_001.json.
- Próximo paso: inspeccionar/traducir45FF50, continuar porlogo/película/título
  ypreparar observación visible real. Revisar metadata delvisor TitleFrame antes
  de entrega: aún no admitepreview_startup con439683.

Se detiene por la reserva deuso previamente fijada por elusuario, sin publicar
porcentajes. No quedan compilaciones/probes activos observados. OG no se modifica.

F3 permanece aceptada en 15/15. F4 conserva 0/15 por los criterios existentes;
proyecto 35/100 por hitos, jugabilidad verificada 0. Hay una primera prueba visual
limitada del intro, con build024: visor1024x768 del fundido fuente y advertencia legible congelada
para inspección. Todavía no llega al título ni permite jugar. No se acreditan
puntos por este visor. Instrucciones: F4_MANUAL_VISUAL_TEST.md.
El usuario aprobó la imagen inicial640x480; queda disponible el visor1024x768.
No se publican porcentajes de cuota.

## Entrega actual: visor1024x768 y referencia de vídeo

- Build actual: `out/f4-startup/intro-frame-20261124-024`.
- Almacenamiento actual medido:91.700GB lógicos, inferior altecho150GB.
- Acceso estable: `out/manual-tests/INICIAR_PRUEBA_VISUAL.cmd`, predeterminado1024x768.
- Ventana ampliada observada completa ycerrada conEsc en
  `out/manual-tests/20261124-180928-35a5da11`; salida0,65Present fuente,cleanup0.
- Expiración automática1000ms yrevalidación delscript nuevo también pasan.
  Legacy023 sigue funcionando en640x480; no se alteran sus binarios/semillas.
- Captura fuente640x480 conservaSHAa305d528...; sourceAOT no cambia.
- Regresión deampliación:118Rust/0fallos/1ignorada,
  `preview-size-regression-20261124-001.log`.
- Referencia: STARTUP_RECORDING_REFERENCE.md. Ex3 parcheado, grabación silenciosa;
  opening≈2x se considera anomalía moderna, no objetivo defidelidad. El base usa rbo.exe.
- Checkpoint actual: `out/f4-startup/MANUAL_VISUAL_CHECKPOINT_20261124_1024.json`.

La presentación se amplía después de detener laVM, conservando4:3. Render,viewport,
assets ycaptura quedan640x480. Resolución configurable deljuego completo,título y
reproducción audiovisual continúan pendientes. No se cambian pesos ni criterios.

## Evidencia previa del build023 conservada

- Build: `out/f4-startup/intro-frame-20261124-023`.
- Acceso: `out/manual-tests/INICIAR_PRUEBA_VISUAL.cmd`.
- Replay del intro legible: `readable-intro-differential-20261124-001/results.json`,
  3/3, con 65 Present fuente por caso; estado, servicios, callbacks, memoria y
  escena coinciden con referencia x86 aislada usando retornos nativos registrados.
  Conserva las diferencias aprobadas de contexto FOB y aviso de actualización.
  No es comparación independiente entre GPU DX7/DX9 ni prueba del juego completo.
- Pruebas manuales automatizadas mediante computer-use sobre la ventana real:
  salida0 con X en `out/manual-tests/20261124-134116-cd5c207a` y con Esc en
  `out/manual-tests/20261124-134211-87a9c0bd`. Ambas muestran el aviso completo,
  65 Present, alpha255, captura idéntica y cleanup gráfico con referencias0.
- Regresión final: 118 Rust aprobadas, 0 fallos, 1 ignorada; 15 Python aprobadas.
  Logs: manual-preview-regression-20261124-004.log y manual-preview-python-20261124-002.log.
- Almacenamiento medido: 90.313 GB lógicos; techo150 GB. No se retomó limpieza
  histórica. El comparador conserva el manifiesto de restauración de copias
  temporales de ranking idénticas; semillas y variantes históricas permanecen.
- Checkpoint legible por herramientas:
  `out/f4-startup/MANUAL_VISUAL_CHECKPOINT_20261124.json`.

El visor ejecuta las instrucciones originales traducidas hasta la caution opaca;
después detiene la VM y refresca esa imagen durante hasta cinco minutos. Esc/X
cierran el diagnóstico desde el host. No es el bucle de juego ni su salida fuente.
Se usan los recursos e idioma actuales de la copia. Capturas y logs son locales.

Siguiente trabajo después del feedback: continuar la secuencia de intro/logos,
alcanzar la escena2 de título mediante el flujo fuente y verificar continuidad,
audio y cierre. Mantener límites de memoria/CPU explícitos y errores visibles.
No cambiar criterios de F4, pesos o versiones para declarar este visor como cierre.

## Historial anterior

## Implementado y comprobado

El perfil separado `visual-prefix` conserva el corte F3 `engine-config` en
439D10 y extiende el recorrido normal hasta 439D42. Traduce 304 funciones,
incluidas posición/centrado de ventana y ocho matrices de vista. No ejecuta
el EXE original; los cuerpos derivados y resultados permanecen en `out/`.

SetWindowPos sólo admite HWND propio y los flags fuente 5/201, con callbacks
reales. Se incorporó WM_GETOBJECT escalar de 32 bits, conservando los argumentos
nativos para DefWindowProc. El recorrido posterior solicita DirectInput
no exclusivo en segundo plano (flags 10), además del inicial foreground (6):
confirmado por 4163C0..41641B y constantes del SDK local. Otros modos se rechazan.

FLD f32 finito normal/cero, FCHS y FADDP ST1 soportan las matrices con pila
comprobada y redondeo del control guest. La suma extendida está aislada en
helper compilado que guarda/restaura el entorno x87; sin ejecutar bytes guest.

## Evidencia y límites

- Build `out/f4-startup/visual-prefix-20261123-005`: ejecución nativa hasta
  439D42 verificada; anterior 003/004 rechazó flags DirectInput 10 y se conservó.
- `out/f4-startup/window-camera-differential-20261123-003/results.json`:
  3/3 comparaciones del prefijo, CPU/ABI/callbacks y matrices, comandos de
  longitud 0/14/255, con memoria limpia/sucia. Hash del EXE fuente intacto.
- Las ocho matrices y tabla de ángulos coinciden byte por byte. Unicorn omite
  excepciones de precisión: antes de las cámaras, se restaura exclusivamente
  el estado medido por el fixture C independiente de trigonometría, después de
  verificar sus tres tablas completas contra la ejecución x86 aislada. No se
  obtiene ese estado del AOT. Tags x87 iniciales explícitamente vacíos.
- `out/f4-startup/camera-add-results-20261123-001.json`: 2496/2496 sumas
  coinciden entre fixture propio C i686, C x64 y Rust; PC24/53/64 y cuatro
  redondeos, cancelaciones, ceros con signo, empates y operandos reproducibles.
  Se comparan 80 bits y excepciones/C1 definidos, no bits indefinidos.
- `out/f4-startup/window-camera-tests-20261123-001.log`: 106 pruebas Rust
  aprobadas y una integración local ignorada. Esta corrida es anterior a la
  ampliación final de la prueba de preservación del entorno para add80.

## Reanudación: primera imagen leída

Regresiones pendientes resueltas: 106 Rust y 10 Python aprobadas, incluida la
prueba ampliada del entorno add80. Build fresco `visual-prefix-20261123-006`
y diferencial de cámaras004: 3/3. Los cambios posteriores del lector IMG
requieren usar su propio build y manifiesto, no atribuirlos al006.

El nuevo perfil independiente `image-decode` añade tres funciones agrupadas y
alcanza46AFDD, inmediatamente después de leer la imagen en46AF90, antes de
crear/subir texturas. `visual-prefix` y F3 conservan sus cortes anteriores.
Build válido: `out/f4-startup/image-decode-20261123-004` (307 funciones).

- `image-decode-differential-20261123-002/results.json`: 3/3 prefijos completos,
  incluida pila, CPU, memoria, servicios, cámaras y hash de píxeles.
- `startup-image-payload-20261123-001.json`: contraste independiente de la
  entrada UV_TEST.IMG del CG.PAC original con el lector nativo. Versión7,
  formato2,256×256 y262144 bytes; payload idéntico, sin exportar píxeles.
  Script reproducible: `scripts/compare_startup_image.py`.
- `image-reader-regression-20261123-001.log`/`image-reader-python-20261123-001.log`:
  106 Rust/10 Python pasan tras los cambios; una integración local ignorada.
- `source-integrity-image-20261123-001.json`: los183 archivos originales
  coinciden con el inventario final F3, sin cambios detectados.

Se conservan los fallos del lector001 (nombre de hash fuera de ámbito),002/003
(snapshot de formato/puntero invertido). Corregido el snapshot según el frame
fuente; el lector no se modificó para acomodar datos esperados. Sólo004 está
verificado. No se afirma que los fallos anteriores fueran builds válidos.

## Trabajo activo hasta primera prueba manual

El usuario pidió avanzar hasta necesitar sus pruebas manuales. Se continúa sin
pedir confirmación para pasos técnicos; las reservas de uso siguen vigentes.

- `texture-upload-20261123-004`: conversión y subida fuente, textura16bpp con
  pitch512 y readback nativo idéntico. Shadow7C comprobado, expiración al abortar.
- `uv-vertices-20261123-002` y diferencial002: 3/3, pila/vértices/FPU/colas
  iniciales coinciden. Helpers de suma/división/almacenamiento/comparación UV
  contrastados en720 casos SDK i686/x64; shifts8/16 en69632 casos.
- `uv-draw-20261123-004`: cuatro patrones UV originales dibujados mediante
  Scene/Clear/SetTexture/DrawIndexedPrimitive sobre target9 real, captura local
  `uv-frame.bmp` inspeccionada. No es título ni presentación en ventana.
- `uv-calibration-20261123-005` y diferencial001: 3/3 hasta439D47. Función
  original46AF90 completa,21 readbacks reales, clases2/2/2/2, resultado1;
  offsets guardados y recursos temporales liberados. Límite propio64 tras medir
  que16 era insuficiente; el bucle fuente600 no se cambia. No se normalizóX.
- RLE32 sin pérdida en trazas de grandes spans gráficos, con longitud/hash;
  el replay verifica identidad antes de usar los píxeles observados. No se
  afirma paridad deGPU7/9 por este replay; captura y fixtures son evidencia
  separada. BMP/píxeles y trazas permanecen sólo en out/.
- Source readback de superficie emparejada admite sólo uso sin modificar datos;
  se rechazan escrituras guest en Unlock. Renderizador cubre comando3/quad;
  otros comandos no se redirigen a esa ruta. Sin Present ni título todavía.
- Perfil `game-tables` extiende hasta439D54: carga/ejecución de GameDataTable.Fob
  y copia de arreglos. Primer build001 en preparación; no aceptarlo antes de
  comprobar retorno/datos contra referencia.

## Continuación

1. Completar y contrastar carga de tablas base44D900; luego4350D0/4356E0
   y recursos/escena inicial. Mantener los cortes ya aceptados y probar regresión.
2. Conectar presentación real del target principal y continuidad del arranque.
   No usar la calibración interna como sustituto de pantalla inicial.
3. Comprobar dibujo/presentación y sincronización del arranque antes de declarar
   título visible o entregar una prueba manual.
4. Avisar al usuario sólo cuando exista un build con imágenes/animación reales
   y proporcionar ruta, instrucciones de inicio y aspectos a revisar.

Las matrices o una ventana vacía no constituyen una prueba visual del juego.
La primera imagen se lee, se convierte y se dibuja en calibración interna;
todavía no hay título, Present en ventana ni jugabilidad.
F4 mantiene los pesos existentes: 5 título, 4 gráficos/animación, 3 audio/vídeo
 y 3 launcher. Ninguno se concede por funciones, archivos o pruebas numéricas.
OG permanece de sólo lectura para el asistente; no se ejecutó desde allí,
no se descargaron herramientas ni se publicó el repositorio.


## Checkpoint 2026-11-24 — detenido en la reserva de uso del usuario

La lectura real alcanzó una de las reservas vigentes. Se detiene el desarrollo;
no se publica el porcentaje de uso ni se modifica la métrica de entregables.
F3 sigue15/15; F4 sigue0/15; no hay prueba manual de arranque disponible.

- game-tables002 y diferencial001:3/3 hasta439D54, tablas originales copiadas.
- font-tables003 y diferencial001:3/3 hasta439D61. Cinco blobs FNT originales
  contrastados por tamaño/hash, métricas y servicios. No implica texto dibujado.
- audio-bootstrap004 NO completa439D6E: falla en caller0041729A por
  `Unsupported or inconsistent PCM secondary buffer`. Falta identificar el campo
  concreto del WAV/descriptor; no asumir un códec ni relajar comprobaciones.
- Se admite el descriptor de efectos observado0x180E0 además del streaming0x101E8;
  el host transmite las flags verificadas, sin reemplazarlas por las de streaming.
  Fixture propio effect-pcm-sdk-x86/x64: operaciones y liberación correctas para
  PCM mono22050Hz16bit/44100bytes. Esto no verifica todavía el WAV del juego.
- Las suites audio-flags-tests-20261124-001 y audio-bootstrap-tests-20261124-001
  terminan sin fallos. El contraste completo del nuevo perfil de sonido queda
  pendiente; el comparador todavía debe cubrir estos efectos y su ruta de formato.
- Imagen solicitada: out/f4-startup/uv-calibration-preview-20261124-001.png,
  exportación sin pérdida de la captura real UV640x480. Sólo calibración interna.

Al reanudar: diagnosticar el descriptor PCM rechazado, completar sonido y su
contraste, continuar recursos/escena y Present/bucle. Conservar los artefactos
válidos anteriores; no tratar audio-bootstrap004 como build funcional.
No se ejecutó el juego original ni se escribió en OG. La última auditoría global
registrada sigue siendo source-integrity-image-20261123-001.json; no se afirma
una auditoría nueva por haber guardado este checkpoint.


## Avance 2026-11-24 — preparación de sonidos del sistema contrastada

- Build audio-bootstrap-20261124-008 completa el corte439D6E.
  Se corrige rechazo PCM: Windows ignora cbSize en PCM; la frontera copia16bytes
  PCMWAVEFORMAT y construye18bytes con extensión0, sin cambiar datos guest.
-31búferes PCM crean/cargan datos mediante31Lock/Unlock; el efecto de inicio
  ejecuta stop/posición/volumen/play. No se afirma fidelidad audible o mezcla.
- audio-bootstrap-differential-20261124-003/results.json:3/3, instrucciones
  originales aisladas, CPU/ABI/memoria y servicios contrastados con observaciones
  nativas; flags coinciden sin máscara. No equivale a oráculo independiente deOS.
- Intento001 omitía perfil en data/config;002 omitía el corte nuevo en límites
  de ejecución/estado. Corregido en comparador; no se presentan como aprobados.
- Fixture propio con cbSize22074 en i686/x64 pasa;111pruebasRust sin fallos,
  una integración ignorada. No se ejecutó EXE/DLL original ni se borró nada.
- Siguiente:4305F0 y431260, tablas/recursos de escena inicial; después Present
  y continuidad del arranque. No hay todavía título visible ni prueba manual.


## Avance 2026-11-24 — récords y tablas de escena

- area-records001/differential001:3/3 hasta439D7B. Retorno0: conserva
  valores iniciales por archivo ausente/no válido; no afirmar récords cargados.
- scene-tables002/differential001:3/3 hasta439D80, rutas y arreglos de script
  contrastados. Módulos yarare_data/yarare_data2/SystemDataTable y tablas de
  sprites se preparan mediante instrucciones traducidas.
- Siguiente perfil system-messages001 en preparación hasta439D99.
  Luego falta selección de escena, recursos visuales, Present y bucle.
- Última medición antes scene-tables002:118.343GB lógicos. Se mide de nuevo
  antes de cada build; no se elimina nada. F4 permanece0/15 por entregables.


## Pausa solicitada por el usuario — 2026-11-24

Estado: PAUSADO. No iniciar nuevas pruebas ni implementación hasta reanudación.
No quedan compilaciones o probes nativos activos observados al guardar.
La compilación en curso terminó antes de aplicar la detención.

Evidencia aceptada dentro del alcance acotado:
- audio-bootstrap008 + differential003:3/3 hasta439D6E,31búferesPCM.
- area-records001 + differential001:3/3 hasta439D7B, retorno0, valores iniciales
  ante archivo de récords ausente/no válido. Sin escritura en la instalación.
- scene-tables002 + differential001:3/3 hasta439D80; tablas,32punteros y
  hash de rutasAE37EC/CB20bytes coinciden con referencia aislada.
-111pruebasRust sin fallos/1integración ignorada en regresión PCM;10Python
  pasan en scene-tables-python-20261124-001.log. No repetir como evidencia
  de una regresión completa posterior a todas las adiciones AOT.

Último build: out/f4-startup/system-messages-20261124-002.
Compila y completa el probe nativo hasta439D99; verification.json presente.
TODAVÍA SIN DIFERENCIAL DE ESTE PERFIL: no llamarlo equivalente ni aceptado.
SystemTimeMessage.fob, preparación del temporizador y mensajes se ejecutan.
Build001 falla por40D350 no traducida;002 añade403210,40D350,40D330,40E280
como cuatro intervalos, respetando sus saltos, sin rellenar el espacio intermedio.

Al reanudar:
1. Contrastar system-messages002 con compare_window_initialization.py. El script
   ya contiene perfil, corte439D99 y snapshots de mensajes; todavía no se ejecutó.
2. Continuar preparación de escena439220 desde el bucle439DF3; revisar46DAC0
   y ruta inicial. Falta dibujo de escena real, Present y continuidad del bucle.
3. Sólo solicitar pruebas del usuario cuando haya arranque/título real visible.

F3:15/15. F4:0/15 por entregables; global35/100, jugabilidad verificada0.
No se asignan puntos por tablas, funciones ni pruebas.
Última medición antes de system-messages002:120.204GB lógicos, techo150GB.
No es una medición posterior al build. Medir antes de la siguiente compilación.
Conservar TODOS los archivos hasta versión funcional; idioma actual, restaurar
idioma original después. OG de sólo lectura; sin EXE/DLL original ejecutada,
limpieza, descargas ni publicación. No informar porcentajes de uso de Codex.


## Pausa de mantenimiento — 2026-11-24

Limpieza clasificada autorizada después de la pausaF4. Recuperación y detalle
en MAINTENANCE_CHECKPOINT.md y out/maintenance/20261124-cleanup-001.
Se conservan todos los checkpoints/binarios históricos/semillas; desarrollo
F4 permanece pausado. Auditoría final de hashes pendiente por pausa explícita.


## Reanudación 2026-11-24 — pre-scene001

783archivos de checkpoints previos coinciden con hashes anteriores a limpieza.
Perfilpre-scene compila, pero el probe no completa: mensaje Windows registrado
C170,wparam1,lparam0 rechazado por marshalling. Identificar nombre/origen y
contrato antes de permitirlo; no omitirlo ni truncar punteros indiscriminadamente.
Sin prueba manual todavía. No se alteró OG; no se eliminó nada al reanudarF4.
