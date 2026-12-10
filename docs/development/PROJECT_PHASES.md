Estado vigente2026-11-30: F3 completa15/15; F4 acepta5/15 por título original
observado por usuario. Proyecto40/100; jugabilidad0. Navegación del menú y
estabilidad de ventana siguen pendientes. Evidencia: F4_ACCEPTANCE.md.

# RBO Native — Fases y avance hacia 1.0.0

Actualizado: 2026-11-30. Alcance: Windows 11 x86-64, base y Ex1/Ex2/Ex3,
idioma original, lógica fiel, EXE construido localmente desde la copia del usuario.
OG permanece de solo lectura. Visión vigente: [PROJECT_VISION.md](../PROJECT_VISION.md).
Linux, ARM64 y online quedan fuera de 1.0.0. Sistema de idiomas obligatorio;
mods cosméticos completos condicionados a viabilidad y aplazables.

## Relación entre fases y versiones

- v0.5.0: F4 y primera sección jugable de F5, con funciones necesarias de F6.
- v0.7.0: todo el contenido base accesible para alfa/beta y pruebas en distintos equipos.
- v1.0.0: cobertura base/expansiones, idiomas y aceptación funcional/estable F8.

La actualización cambia alcance futuro y redistribuye los 12 puntos pendientes de
F6 para incluir idiomas; no cambia pesos de fases ni concede progreso. El nuevo
alcance puede aumentar esfuerzo: los pesos son provisionales y no estiman tiempo.

## Cómo se calcula el porcentaje

**Avance actual estimado por hitos: 40/100 = 40 %.**
**Avance jugable verificado: 0 %. Título/menú visibles; navegación y partida pendientes.**

Es una medida de planificación, no una medición del código del juego traducido,
horas invertidas, tiempo restante o probabilidad de éxito. Los pesos son una
distribución provisional de entregables; la complejidad real sigue siendo incierta.
No se deduce porcentaje por número de documentos, funciones generadas o tests.

Los puntos de un entregable se conceden al cumplir su criterio y registrar evidencia.
Si aparece una regresión, el entregable puede reabrirse. Las revisiones de pesos o
alcance deben quedar en la bitácora; no se cambia el denominador silenciosamente.
El registro legible por herramientas es `PROJECT_PROGRESS.json`.

| Fase | Resultado | Peso | Puntos actuales | Estado |
|---|---|---:|---:|---|
| F0 | Fundación reproducible y protección de la fuente | 4 | 4 | Completa en ese alcance |
| F1 | Referencia, datos y arranque identificados | 6 | 6 | Completa en alcance de auditoría estática |
| F2 | Ruta de traducción viable y seleccionada | 10 | 10 | Completa en alcance de viabilidad acotada |
| F3 | Contexto de ejecución y servicios mínimos | 15 | 15 | Completa en alcance acotado; ver F3_ACCEPTANCE.md |
| F4 | Arranque del juego construido y título | 15 | 5 | Título observado; menú usable/estabilidad pendientes |
| F5 | Primera sección jugable y cobertura del juego base | 18 | 0 | Pendiente |
| F6 | Launcher, controles, persistencia e idiomas | 12 | 0 | Pendiente |
| F7 | Expansiones integradas y verificadas | 12 | 0 | Pendiente |
| F8 | Validación de fidelidad y estabilidad de 1.0.0 | 8 | 0 | Pendiente |
| **Total** | **Objetivo 1.0.0 en Windows** | **100** | **40** | **40 % estimado** |

Las fases tienen dependencias, pero no exigen trabajar todos los sistemas por turnos:
las pruebas acompañan cada cambio; la investigación F1 sigue durante F2; el primer
launcher y configuración aparecen en F4; entrada y guardados empiezan en F3–F5.
F6 exige cerrar y validar esos requisitos, no empezar a considerarlos recién allí.
Estas fases concretan los hitos generales de la especificación y no cambian ADR-0002.

## F0 — Fundación: 4/4

- [x] **1 punto:** alcance y dirección aprobados documentados en ADR-0002.
- [x] **1 punto:** Rust fijado, Cargo.lock y compilación local comprobados.
- [x] **1 punto:** harness con fixtures sintéticos; ocho pruebas Rust y dos Python pasan.
- [x] **1 punto:** separación de salidas/fuente, rechazo de destinos solapados e
  inventario que confirma integridad de OG.

Evidencia: ADR-0002, STATIC_RECOMP_EXPERIMENT.md, Cargo.lock, pruebas y bitácora 005–008.
Completar esta fase no significa licencia lista para publicación, CI remoto ejecutado
ni juego funcional. Esos elementos se comprueban en la fase de aceptación correspondiente.

## F1 — Auditoría de la referencia: 6/6 (100%)

- [x] **1 punto:** inventario de archivos, tamaños y SHA-256 reproducible.
- [x] **1 punto:** base y variantes de expansiones identificadas por hash de EXE.
- [x] **1 punto:** directorios de los 12 PAC contrastados en límites y continuidad.
- [x] **1 punto:** mapa de recursos originales/modificados por traducción y requisitos
  de datos de base frente a expansiones.
- [x] **1 punto:** mapa del inicio base: funciones, imports, callbacks, recursos y
  caminos necesarios hasta título, asociado al hash correcto.
- [x] **1 punto:** protocolo reproducible de comparación de referencia: condiciones,
  entradas, tiempos, imágenes, audio, estado y resultados esperados.

Evidencia: RESOURCE_LAYERS.md/JSON, REFERENCE_COMPARISON_PROTOCOL.md,
STARTUP_TO_TITLE.md, STARTUP_CONTRACTS.json y F1_ACCEPTANCE.md.
El mapa localiza estáticamente el camino hasta carga/dibujo de título; no lo ejecuta.
El mapa distingue procedencia conocida/incierta; no certifica autenticidad ni una
restauración japonesa. El protocolo está definido, aún sin capturas del juego.

No es necesario resolver todo DAT/FOB para cerrar esta fase; sí identificar los
desconocidos que afectan el experimento y arranque. Detectar nombres no prueba
autenticidad comercial, integridad de una edición ni compatibilidad.

## F2 — Viabilidad de traducción: 10/10 (100%)

- [x] **1 punto:** lectura del EXE base por hash → Rust generado → EXE nuevo,
  con retorno escalar comprobado y generación repetible.
- [x] **2 puntos:** Theseus y al menos una alternativa comparados con los mismos
  casos sintéticos; compilación, errores y límites registrados.
- [x] **2 puntos:** comparación independiente de registros, flags, memoria y pila
  para un subconjunto necesario, incluidos anchos y desbordamientos.
- [x] **2 puntos:** función real no trivial traducida con entradas/efectos conocidos
  y resultado contrastado, sin fallback a instrucciones originales en el runtime.
- [x] **1 punto:** mecanismo de indirectas, callbacks e imports comprobado para el
  primer camino objetivo y destinos desconocidos con fallo visible.
- [x] **1 punto:** contrato de FPU/temporización definido y brechas identificadas;
  no sustituir precisión o ritmo del original por suposiciones.
- [x] **1 punto:** decisión de herramienta/generación sustentada por resultados,
  reproducible y registrada en un ADR.

La comparación sintética está registrada en TRANSLATOR_COMPARISON.md: Theseus 6/10,
pcrecomp 10/10 frente a Unicorn; brecha AF pendiente. El experimento escalar y
la función real de 85 bytes (361/361 entradas) y esta comparación no verifican
la semántica completa de CPU, ABI ni el recompilador de todo RBO.

## F3 — Ejecución y servicios mínimos: 15/15

- [x] **5 puntos:** contexto de CPU/memoria del corte acotado de inicio, operaciones y ABI,
  con pruebas diferenciales y tratamiento explícito de lo no soportado.
  Alcance: [F3_CPU_ACCEPTANCE.md](F3_CPU_ACCEPTANCE.md).
- [x] **4/4 puntos:** mapa de funciones y despacho, imports/callbacks/COM necesarios,
  sin ejecutar bytes originales del juego ni ocultar rutas sin traducir.
- [x] **4/4 puntos:** archivos y resolución de recursos, reloj/hilos/sincronización y
  servicios requeridos para avanzar la inicialización.
- [x] **2 puntos:** proceso de generación/compilación local con manifiesto y diagnósticos,
  fuentes intactas, errores accionables y configuración separada.

Subhitos y evidencia: [F3_SERVICE_ACCEPTANCE.md](F3_SERVICE_ACCEPTANCE.md).
Cierre y alcance: [F3_ACCEPTANCE.md](F3_ACCEPTANCE.md). Se mantienen los pesos;
I4/S4 aceptados con evidencia de composición/fallos/vida, sin título o jugabilidad.

Aceptación: el programa construido recorre una inicialización acotada con efectos
verificados. Un loader que ejecuta el código original no satisface este criterio.

## F4 — Que el juego inicie: 5/15

- **5 puntos:** arranque hasta el título original mediante código traducido,
  omitiendo el aviso de actualización y conservando la secuencia acordada.
- **4 puntos:** gráficos/animación, paletas/transparencias y encuadre del camino
  de inicio comparados con la referencia.
- **3 puntos:** sonido, música y vídeo de esa secuencia, con sincronización comprobada.
- **3 puntos:** primer launcher: copia identificada, construcción local, resolución,
  asignación inicial de controles, inicio directo y cierre limpios.

Aceptación parcial actual: sólo5puntos de título, según [F4_ACCEPTANCE.md](F4_ACCEPTANCE.md).

Aceptación: el usuario ve y prueba el inicio real desde el EXE construido.
No cuentan solo una consola, ventana vacía, imagen estática o cliente del parche.
No se fuerza 60 Hz sin resolver la evidencia de 60 dibujo/120 cálculo.

## F5 — Entrega jugable y cobertura base: 0/18

- **6 puntos:** sección jugable del base: selección, carga, movimiento, enemigos,
  colisiones y combate, con controles utilizables. Objetivo v0.5.0.
- **5 puntos:** todos los personajes, escenarios, jefes y finales del base
  accesibles para pruebas. Objetivo v0.7.0 alfa/beta, no ausencia de errores.
- **4 puntos:** controles configurables y resolución seleccionable para sostener
  sesiones útiles, con contenido/perfil identificado. No exigir expansiones en v0.5.0.
- **3 puntos:** logs y grabaciones locales con audio, condiciones/entradas y build
  identificados para reproducir y comparar diferencias y glitches desde v0.5.0.

La jugabilidad fiel tiene prioridad; reproducir todos los glitches no es obligatorio.
Registrar diferencias y decisiones. No inventar lógica para aparentar jugabilidad.
El usuario prueba y aporta feedback. La publicación alrededor de v0.7.0 se considera,
pero requiere autorización explícita posterior y revisión de lo que se distribuye.

F5/F6 pueden intercalarse según funciones necesarias en cada versión. F5 completo
no equivale por sí solo a una versión estable final. Las expansiones se integran
progresivamente en F7 y son requisito de v1.0.0. Evidencia y límites:
[F5_PLAYABLE_VALIDATION.md](F5_PLAYABLE_VALIDATION.md).

## F6 — Funciones del producto e idiomas: 0/12

- **3 puntos:** launcher/configuración persistente, resolución y modos Windowed,
  Fullscreen exclusivo y Borderless Fullscreen, sin alterar reglas o temporización.
- **3 puntos:** tres jugadores y combinaciones teclado/mandos; asignación,
  reconexión y pausa automática ante desconexión, familias probadas explícitamente.
- **2 puntos:** guardar/cargar y replays funcionales; interoperabilidad original
  documentada según evidencia. Importar guardados originales es conveniente.
- **2 puntos:** japonés original y sistema nativo de idiomas/diálogos: modificar,
  agregar, importar/exportar; no exige otra traducción completa. Comprobar fuente
  original; evaluar otra si faltan caracteres, conservando estilo.
- **2 puntos:** recuperación de foco, errores/recursos ausentes y pruebas de usuario.
  Ajustes dentro del juego de controles/audio/gráficos son deseables, no obligatorios.

Mods por categorías de idiomas/gráficos/sonidos/interfaz son un objetivo condicionado
al juego funcional; el sistema completo puede aplazarse. No sustituye los dos puntos
obligatorios de idiomas. Sin cambios de código, hitboxes, daño, estadísticas, física,
IA o reglas. Si se incluyen, verificar aislamiento y documentar limitaciones.

## F7 — Expansiones: 0/12

- **3 puntos:** Ex1: datos, funciones, cambios de reglas y pruebas propias.
- **3 puntos:** Ex2, con dependencias y pruebas de regresión de lo anterior.
- **3 puntos:** Ex3, incluidas variantes/modificaciones identificadas y prueba de contenido.
- **3 puntos:** validar ambos perfiles Base / Base+Ex1+Ex2+Ex3 y su selector funcional; separación de builds,
  configuración, guardados/replays y comportamiento por versión.

No se obtiene crédito por encontrar los EXE o PAC: esos hallazgos pertenecen a F1.
No es requisito de v0.5.0. F7 exige cobertura y regresión de cada expansión para
v1.0.0; no basta con disponer de los archivos ni montar sus assets sobre el base.

## F8 — Aceptación estable 1.0.0: 0/8

- **4 puntos:** fidelidad investigada a partir de logs/vídeos con audio, diferencias
  resueltas y recorrido de contenido/matriz de regresión completados con el
  usuario; evidencia de fidelidad, estados/replays y presentación en el alcance fijado.
- **2 puntos:** estabilidad, arranque/cierre, audio/entrada, recuperación y rendimiento
  medidos en los equipos Windows de prueba; sin bloqueos nuevos conocidos pendientes.
- **2 puntos:** construcción local reproducible y paquete de herramientas desde
  entorno limpio, revisión de licencias/titular, dependencias y ausencia de contenido
  del juego en archivos o historial destinados a distribuirse.

La fidelidad se centra en jugabilidad; evaluar glitches individualmente, sin
exigir conservarlos todos ni aceptar fallos nuevos del port como si fueran nativos.
La publicación requiere autorización y revisión; no forma parte de una acción automática.

## Próxima unidad de trabajo

F1/F2 y F3 están cerradas en sus alcances documentados. Continuar F4
con imagen guest32/contexto, generación AOT y primer corte de inicialización
del mapa de inicio. ADR-0003 fija estrategia, riesgos y contratos pendientes.
El prototipo aún no recorre el arranque entero; el título visible pertenece a F4.

## Evidencia actual

- `docs/architecture/decisions/ADR-0002-static-recompilation.md`.
- `docs/reverse-engineering/INITIAL_AUDIT.md` y su inventario JSON.
- `docs/reverse-engineering/RECOMP_FORMAT_CHECKS.json`.
- `docs/reverse-engineering/EXECUTABLE_PROFILES.json`.
- `docs/development/STATIC_RECOMP_EXPERIMENT.md`.
- `docs/development/TRANSLATOR_COMPARISON.md` y su JSON de resultados.
- `docs/development/REAL_FUNCTION_EXPERIMENT.md` y su JSON de resultados.
- `docs/reverse-engineering/BASE_STARTUP_MAP.md` y su JSON de metadatos.
- `crates/rbo-recomp/` y `tests/unit/test_audit_installation.py`.
- `docs/development/CHANGELOG.md`, entradas 001–019.

Las pruebas y hashes citados son los resultados registrados durante la etapa anterior;
esta actualización de planificación no vuelve a ejecutar ni a modificar el juego.

F2: FPU_TIMING_CONTRACT.md documenta seis casos x87 (Theseus 1/6, pcrecomp
3/6 en observaciones completas) y 96/96 pruebas solo de referencia del helper
0x47010C. Ninguno constituye adopción de runtime ni arranque del juego.

Cierre posterior F2: F2_ACCEPTANCE.md y ADR-0003 registran 10/10 entregables,
692 casos del helper Rust con doble referencia y puente nativo acotado.
El tiempo/FPU completo y mensajes reales del juego siguen como trabajo de runtime.
