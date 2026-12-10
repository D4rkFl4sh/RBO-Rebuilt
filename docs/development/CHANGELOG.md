# Bitácora de desarrollo de RBO Native

Esta bitácora registra qué hace y crea el asistente en cada cambio. Las entradas
son acumulativas; las correcciones se documentan sin borrar el historial.
Fecha local de referencia: America/Santiago. No se inventan horas retrospectivas.

Cada entrada debe incluir: objetivo, acciones, archivos creados/modificados,
verificación y resultado, limitaciones y siguiente paso. Una funcionalidad se
identifica como planeada, en curso, implementada o verificada en un alcance concreto.

## 2026-11-16 — 001: integración y auditoría inicial

Registro retrospectivo basado en los archivos y resultados de esta conversación.

- **Objetivo:** preparar la base local e iniciar la investigación de la copia original.
- **Acciones:** revisión del paquete fundacional existente, inicialización de Git
  local en `main`, compilación de la demostración C++ y creación del inventario.
- **Creado:** `tools/audit_installation.py`,
  `tests/unit/test_audit_installation.py`,
  `docs/reverse-engineering/INITIAL_AUDIT.md` y
  `docs/reverse-engineering/installation-inventory-2026-11-16.json`.
- **Modificado:** `.gitignore` para excluir binarios/recursos y cachés,
  `.github/workflows/build.yml` para pruebas Python y `README.md` para uso del inspector.
- **Verificado:** configuración y compilación CMake/MSVC en Windows, ejecución del
  mensaje fundacional, dos pruebas sintéticas aprobadas; inventario de 183 archivos,
  2.869.708.558 bytes. No se ejecutó el juego.
- **Límites:** la demostración C++ no carga RBO. No hay repositorio remoto ni pruebas
  remotas de CI. La licencia conserva marcadores pendientes.

## 2026-11-16 — 002: análisis de documentación de Recomp

Registro retrospectivo; los detalles están en el informe enlazado desde README.

- **Objetivo:** aprovechar la investigación anterior y detectar errores antes de implementar.
- **Creado:** `docs/reverse-engineering/RECOMP_DOCUMENT_REVIEW.md`,
  `DOCUMENT_REGISTER.md`, `DOCUMENT_CATALOG.json` y `RECOMP_FORMAT_CHECKS.json`
  en esa misma carpeta.
- **Modificado:** `README.md` y `docs/reverse-engineering/INITIAL_AUDIT.md` para
  enlazar la revisión y registrar la decisión de posponer GitHub.
- **Intermedios locales:** extracción de texto, primera página PDF renderizada y
  scripts de revisión/comprobación en `build/`, ignorado por Git.
- **Verificado:** catálogo de 51 documentos/datasets y 13 logs; recuento completo
  de 168.340 eventos CSV; 12 índices PAC con 1.639 entradas; muestras de tres DAT.
  Los hashes de las 64 fuentes y el inventario OG completo no cambiaron.
- **Hallazgos:** errores de offset/longitud y tabla de punteros DAT; manual con
  distinción 60 dibujo/120 cálculo; cronología del wrapper posterior a los README.
- **Límites:** volcados revisados por estructura y puntos relevantes; no se auditó
  cada función ni todo el código histórico. No se ejecutó el juego ni se extrajeron assets.

## 2026-11-16 — 003: definición de recompilación y arranque del trabajo

- **Objetivo:** conservar lógica y menús originales mediante recompilación estática
  híbrida, empezar por el juego base y construir un EXE nuevo desde una copia identificada.
- **Decisiones del usuario:** Rust como dirección de trabajo; lenguaje final del
  código generado sujeto a experimentos; `unsafe` permitido de forma delimitada;
  instalación OG intacta; idioma original; Windows primero; expansiones progresivas;
  configuración moderna y tres jugadores; omitir aviso de actualización.
- **Acciones en curso:** inspección de herramientas, investigación de decodificación
  x86 y preparación de Rust local en `out/toolchain/`. El instalador oficial se
  inició con perfil mínimo, sin modificar PATH, usando carpetas Rust/Cargo locales.
- **Pendiente:** verificar instalación y registrar versión exacta, actualizar la
  especificación y construir el primer experimento. No se declara inicio de RBO.

## 2026-11-16 — 004: documentación continua de cambios

- **Objetivo:** cumplir la solicitud de explicar cada cambio y cada archivo creado.
- **Creado:** esta bitácora y `AGENTS.md`, que obliga a mantenerla durante el trabajo.
- **Modificado:** `README.md` y `docs/development/WORKFLOW.md` con enlaces y reglas de registro.
- **Verificación:** revisión de que las entradas separan antecedentes, trabajo en
  curso, resultados comprobados y límites. Los archivos del juego no se tocaron.
- **Siguiente paso:** continuar el experimento de recompilación y registrar sus resultados.

## 2026-11-16 — 005: primera herramienta Rust y experimento escalar

- **Objetivo:** comprobar traducción anticipada y compilación local desde el EXE base identificado.
- **Creado:** workspace `Cargo.toml`, `rust-toolchain.toml`, paquete
  `crates/rbo-recomp/` con inspector PE32, comprobación SHA-256 y generador de una
  prueba escalar acotada. `.gitignore` ahora excluye `target/`.
- **Herramientas:** Rust/Cargo 1.100.0 instalados y verificados en `out/toolchain/`,
  sin modificar PATH. Se leyó la descompilación de instrucciones del EXE base con
  LLVM objdump existente; salida local en `build/base-disassembly.local.txt`.
- **Diseño:** identifica cinco hashes de referencia; solo permite generar la prueba
  desde el hash base conocido. Rechaza destinos existentes o solapados con la
  instalación y operaciones no admitidas. No ejecuta bytes originales.
- **Dependencias:** iced-x86 para decodificación, object para PE, SHA-256 y
  serialización JSON. Pendiente de fijar lockfile y completar avisos de licencias.
- **Verificación:** pendiente de compilar y ejecutar pruebas; no se declara éxito todavía.
- **Límites:** traductor mínimo de retorno EAX, sin semántica ABI/flags/pila completa;
  no inicia el juego ni equivale a un recompilador completo.
- **Añadido durante la misma etapa:** `scripts/dev.ps1` para compilar, probar,
  inspeccionar y preparar/compilar/ejecutar la prueba; `tests/experiment.rs` en el
  paquete Rust con PE sintético, protección de destino y ejecución de Rust generado.
  `Cargo.lock` fija la resolución de dependencias. Las primeras cuatro pruebas unitarias pasaron.
- **Corrección de la etapa:** el primer inspector solo incluía imports con nombre;
  se amplió para conservar imports por ordinal y DLL asociadas (relevante para
  DirectSound), con un PE sintético como prueba de regresión. Se ajustaron avisos
  de mutabilidad del código generado, sin cambiar el cálculo.
- **Resultado verificado:** ocho pruebas Rust aprobadas; `inspect` identifica el
  EXE base; `out/base-scalar-verified/probe.exe` compilado desde Rust generado se
  ejecutó y devolvió 6. `out/base-scalar/` conserva la primera prueba anterior al
  ajuste de avisos. No se inició el juego. Falta el control final de integridad de OG.

## 2026-11-16 — 006: especificación vigente, arquitectura y reproducción

- **Objetivo:** reflejar las decisiones del usuario y explicar exactamente el alcance del experimento.
- **Creado:** `docs/architecture/decisions/ADR-0002-static-recompilation.md` y
  `docs/development/STATIC_RECOMP_EXPERIMENT.md`.
- **Modificado:** especificación a v0.2, arquitectura, estado de ADR-0001, README,
  CONTRIBUTING, política de contenido, matriz de compatibilidad y workflow de CI.
- **Decisiones reflejadas:** Rust/Cargo experimental, herramientas híbridas,
  traducción anticipada, EXE nuevo, OG de solo lectura, idioma original, controles,
  replays, expansiones progresivas, omisión del aviso y publicación pospuesta.
- **CI preparado:** compilar y probar Rust/Python con datos sintéticos en Windows.
  No se ha publicado ni ejecutado en GitHub.
- **Verificación:** documentación distingue experimento escalar, funcionamiento
  planeado y ausencia de arranque del juego. Licencias y comprobaciones finales pendientes.

## 2026-11-16 — 007: licencias y formato

- **Objetivo:** registrar las dependencias incorporadas y mantener el código uniforme.
- **Modificado/creado:** `THIRD_PARTY_NOTICES.md`, textos de licencias en
  `third_party/licenses/` para las dependencias fijadas por `Cargo.lock` y formato
  de los archivos Rust mediante rustfmt.
- **Herramientas:** se añadió rustfmt a la toolchain local 1.100.0 y se descargó
  la dependencia de otro sistema que aparecía en Cargo.lock para revisar su licencia.
  El texto MIT de iced-x86 procede del tag upstream v1.21.0, sin código de esa fuente.
- **Límites:** estos avisos no completan los marcadores de titular de la licencia
  del proyecto; no se ha creado ninguna distribución pública.

## 2026-11-16 — 008: perfiles e integridad final de la primera etapa

- **Objetivo:** cerrar la etapa con evidencia reproducible y sin afirmar arranque del juego.
- **Creado:** `docs/reverse-engineering/EXECUTABLE_PROFILES.json`, con metadatos
  de los cinco EXE de referencia (hash, perfil, tamaño, entrada e imports normales).
  Los informes detallados quedan en `build/`, no contienen copias de los binarios.
- **Modificado:** README y documentación del experimento para enlazar perfiles y
  registrar reproducción; esta bitácora con el estado final.
- **Verificado:** compilación Release del inspector Rust; ocho pruebas Rust y dos
  Python aprobadas. Imports normales incluyendo ordinales: base 143, Ex1 152,
  Ex2 153 y ambas variantes Ex3 153. No se resolvieron delay-load/cargas dinámicas.
- **Reproducción:** `out/base-scalar-reproduced/probe.exe` volvió a devolver 6;
  su fuente generada coincide byte por byte con `out/base-scalar-verified/probe.rs`.
  No se compararon binarios para afirmar reproducibilidad bit a bit del EXE.
- **Integridad:** un nuevo inventario en `build/og-after-static-experiment.json`
  coincide con el anterior para las 183 rutas, tamaños y hashes SHA-256 de OG.
- **Licencias:** se registraron 24 dependencias fijadas, incluidas transitivas y
  específicas de otras plataformas; no todas se enlazan en Windows.
- **Estado:** herramientas experimentales verificadas en Windows x86-64; juego,
  launcher gráfico, renderizado, controles y expansiones todavía no implementados.
  La documentación aprobada sustituye las decisiones incompatibles de v0.1.
- **Próximo trabajo:** contexto de memoria/CPU, ABI y flujo de control; evaluar
  herramientas de traducción más amplias y mapear el inicio real del juego base.
  No se hizo commit ni se creó/subió ningún repositorio remoto.

## 2026-11-16 — 009: investigación de recompilaciones DOS y Windows

- **Objetivo:** buscar precedentes reales y herramientas aplicables a RBO, con
  distinción entre traducción estática, decompilación, wrappers y ejecución mixta.
- **Creado:** `docs/reverse-engineering/PC_STATIC_RECOMPILATION_RESEARCH.md` y
  `PC_STATIC_RECOMPILATION_SOURCES.json` en esa misma carpeta; README enlaza el estudio.
- **Intermedios:** scripts, metadatos de GitHub, árboles y 51 archivos primarios
  seleccionados en `build/pc-static-research/`, ignorado por Git.
- **Método:** búsqueda web, lectura documental y selectiva de código; commits
  identificados de 18 repositorios. No se compilaron ni ejecutaron proyectos ajenos.
- **Hallazgos:** Theseus traduce DOS/Win32 a Rust, pero conserva límites de API,
  x87 y memoria; SR/SRW aporta perfiles DOS/Windows; pcrecomp ofrece lifters y
  hosts distintos, algunos con fallback a código original. Encarta es un caso de
  aplicación general; juegos de la época XP aportan otras rutas y tests acotados.
- **Límites:** los estados jugables y benchmarks siguen siendo declaraciones de
  upstream, no verificación nuestra. No se adoptó toolkit ni se cambió ADR-0002.
  OG no se leyó ni modificó durante esta investigación; no se descargaron juegos.
- **Verificado:** 18 snapshots de repositorios, hashes/tamaños de los 51 archivos
  primarios descargados y enlaces locales del informe. La caché está ignorada por Git.
  El estudio tiene unas 3.350 palabras y distingue declaraciones de upstream,
  observaciones de fuente y propuestas propias. No se requirieron pruebas de código
  del proyecto porque solo se modificaron documentación y el índice de fuentes.

## 2026-11-16 — 010: ejemplo wolf3d-x64 aportado por el usuario

- **Objetivo:** evaluar su mecanismo y lecciones para fidelidad de RBO.
- **Modificado:** informe de recompilaciones PC y registro de fuentes; ahora 19
  repositorios y 55 archivos primarios fijados por commit.
- **Revisado:** README, ADR de punto fijo/fidelidad, criterios de aceptación y CMake.
- **Hallazgo:** es un port desde fuentes originales publicadas, no un pipeline
  de traducción del ejecutable DOS. Aporta separación presentación/lógica,
  pruebas de demos con condiciones definidas y aceptación con límites explícitos.
- **Límites:** no se ejecutó el port ni se confirmó su fidelidad por pruebas propias;
  no se incorporó código, no se cambió arquitectura y OG permanece intacto.

## 2026-11-16 — 011: fases y porcentaje de avance

- **Objetivo:** dividir el proyecto en fases con aceptación comprobable e informar
  el avance sin confundir herramientas, generación y jugabilidad.
- **Creado:** `docs/development/PROJECT_PHASES.md` y `PROJECT_PROGRESS.json`.
- **Modificado:** README y especificación enlazan el plan operativo F0–F8.
- **Método:** ponderación provisional de entregables que suma 100 puntos;
  fundación 4/4, referencia 3/6, viabilidad 1/10, resto 0. Estimación: 8%.
  Jugabilidad verificada: 0%; el EXE construido no inicia el juego todavía.
- **Evidencia:** inventarios/perfiles, pruebas y experimento escalar ya registrados.
  No se conceden puntos por cantidad de documentos ni funciones sin validar.
- **Próximo trabajo:** comparación de traductores en casos sintéticos y mapa del
  inicio base, antes de traducir una función real no trivial.
- **Límites:** no es cobertura de código, calendario ni promesa de éxito. No se
  modificó código ni OG, no se ejecutaron proyectos externos ni se adoptó runtime.

## 2026-11-16 — 012: ubicación de herramientas y experimento comparativo (en curso)

- **Instrucción del usuario:** guardar herramientas descargadas en
  `C:\Decompiler\Projects\tools`.
- **Modificado:** `AGENTS.md` conserva la regla y `scripts/dev.ps1` busca primero
  Rust en `tools/rbo-native/rust`, manteniendo fallback para instalaciones anteriores.
- **Trabajo en curso:** trasladar la instalación Rust existente y preparar
  checkouts fijados de Theseus y pcrecomp, aislados en `tools/rbo-native`.
  Pruebas sintéticas antes de cualquier análisis de una copia de RBO.
- **Pendiente:** registrar ubicaciones/commits/adaptaciones, resultados de pruebas
  y nuevo estado de avance cuando haya evidencia. OG permanece de solo lectura.

## 2026-11-16 — 013: harness sintético de comparación (en curso)

- **Creado:** `scripts/evaluate_translators.py`: diez fixtures x86 originales,
  PE sintético, oráculo Unicorn y comparación de registros/flags/memoria/pila de
  código generado por Theseus y pcrecomp. No acepta rutas de juego.
- **Herramientas externas:** Python venv con Capstone 5.0.7, pefile 2024.8.26 y
  Unicorn 2.1.4; SDL3 3.4.20 VC para enlazar Theseus, todo bajo tools/rbo-native.
  Checkouts sparse excluyen ejemplos con ejecutables; solo se retiraron miembros
  out/ del workspace de evaluación de Theseus, sin editar su traductor.
- **Verificado hasta ahora:** Theseus runtime ocho pruebas aprobadas; tc compilado;
  selftest C de pcrecomp y selftest de emisión x87 terminan correctamente.
- **Pendiente:** ejecutar casos compartidos, registrar fallos y revisar el alcance.
  No se concede avance adicional hasta tener resultados.

## 2026-11-16 — 014: comparación ejecutada y herramientas fuera del proyecto

- **Completado:** traslado de Rust a `C:\Decompiler\Projects\tools\rbo-native\rust`;
  clones fijados y dependencias de evaluación bajo la misma raíz. Ninguna herramienta
  descargada se instaló en OG. `TOOLS.md` registra rutas, versiones, origen, digest
  SDL3 y adaptación del workspace sparse Theseus. Cierra el trabajo 012.
- **Creado:** `TRANSLATOR_COMPARISON.md` y `TRANSLATOR_COMPARISON_RESULTS.json` con
  observaciones reales de diez fixtures sintéticos compartidos y oráculo Unicorn.
- **Corregido:** llamada al inicializador de Theseus en nuestro harness: recibe
  registros, memoria y mappings, no Context. run-001 quedó registrado como fallo
  de integración; run-002 compila y ejecuta ambos candidatos. No se parcheó upstream.
- **Resultado:** pcrecomp 10/10; Theseus 6/10. Los cuatro desacuerdos son AF,
  respaldados por lectura del código local. Registros, ESP y palabra de memoria
  comparados coinciden en los diez casos. No equivale a cobertura completa de CPU.
- **Modificado:** README, especificación, plan/progreso, experimento y avisos para
  reflejar la ubicación de herramientas y evidencia nueva. Avance 8% → 10% al cerrar
  solo el entregable comparativo de dos puntos; aceptación diferencial pendiente.
- **Comprobado:** ocho pruebas Rust del proyecto pasan usando la ubicación nueva.
  Las dos pruebas Python del inventario también pasan.
  También se registraron ocho pruebas upstream Theseus, selftest C pcrecomp y
  selftest de emisión x87; este último no verifica fidelidad numérica.
- **Límites:** 0% jugabilidad; ningún runtime adoptado, juego no iniciado. No se
  accedió ni modificó OG en esta comparación; no hubo publicación ni commits.
- **Siguiente:** ampliar entradas/flags, función real no trivial y mapa de inicio;
  resolver contrato FPU/temporización antes de seleccionar el runtime.

## 2026-11-16 — 015: primera función real no trivial contrastada

- **Creado:** `scripts/evaluate_real_function.py`, harness reproducible que exige
  el hash del base y un destino nuevo bajo out, sin lanzar el EXE original.
- **Seleccionado:** VA 0x0045FF80, 85 bytes, 33 instrucciones; actualización de una
  estructura por modo, aritmética de 32 bits y límites con signo. Sus saltos quedan
  dentro del intervalo; no contiene llamadas ni dependencias de Windows/FPU.
  El papel concreto de esta rutina en el juego permanece sin identificar.
- **Ejecutado:** referencia aislada Unicorn, modelo matemático independiente,
  traducción pcrecomp fijada y nuevo EXE x64 de C compilado, sin fallback x86.
  Se probaron 105 casos límite y 256 entradas con semilla fija: 361/361 coinciden
  en registros, flags definidos, objeto y ausencia de escrituras fuera del objeto
  en la región de datos/pila de 256 KiB. AF indefinido tras XOR se excluye explícitamente.
- **Repetido:** dos generaciones/builds en carpetas distintas; ambas 361/361,
  C idéntico byte por byte. Segunda ejecución cubre las 33 instrucciones.
  El hash del EXE original permanece igual antes/después. Derivados bajo out
  comprobados como ignorados por Git; ningún archivo del juego se distribuye.
  Entrada de hash incorrecto rechazada sin crear destino; suma de puntos del
  registro de avance comprobada (12/100).
- **Documentado:** `REAL_FUNCTION_EXPERIMENT.md` y `REAL_FUNCTION_RESULTS.json`;
  README, especificación y plan/progreso reflejan el nuevo resultado.
- **Avance:** 10% → 12%, exclusivamente los dos puntos de F2 por función real
  no trivial; jugabilidad 0%. No se adoptó traductor ni lenguaje de generación final.
- **Límites:** entradas con puntero válido/flags iniciales fijos, una invocación;
  sin arranque, callbacks/imports, FPU, secuencias de frames ni cobertura exhaustiva.
  No se descargaron herramientas nuevas ni se modificó OG ni se publicó el proyecto.
- **Siguiente:** mapa del arranque base, función conectada a ese camino y contratos
  de FPU/tiempo, manteniendo pendiente la brecha AF de Theseus.

## 2026-11-16 — 016: funciones agrupadas/comentadas y mapa inicial del arranque

- **Instrucción incorporada:** AGENTS.md y `FUNCTION_ORGANIZATION.md` establecen
  grupos por responsabilidad, comentarios de contrato/evidencia y nombres por
  dirección; hipótesis expresamente señaladas y cuerpos derivados bajo out.
- **Generador modificado:** `evaluate_real_function.py` emite la función completa
  en `groups/state_updates/bounded_state_update.inc`, con comentario de argumentos,
  efectos y certeza. El C principal separa soporte y harness e incluye ese cuerpo.
  No se alteraron instrucciones traducidas ni se fragmentó el control de flujo.
- **Verificado:** recompilación agrupada pasa otra vez 361/361 entradas, 33
  instrucciones cubiertas y hash original igual. Salidas derivadas ignoradas.
- **Creado:** `scripts/map_base_startup.py`, análisis estático de CFG/llamadas por
  presupuesto, hash obligatorio, IAT, indirectas visibles y agrupación comentada.
  Primera exploración de 88 raíces; segunda, con inicializador y callbacks
  respaldados por revisión manual como semillas, de 243 raíces.
- **Resultado:** entrada 0x471502 → aplicación 0x46DBD0 → ventana → inicialización
  y bucle 0x439B60; WNDCLASS apunta a 0x46DD70, registro 0x46DD60 guarda 0x438D70
  y procedimiento de ventana lee/llama ese slot. Se observaron COM, DirectDraw,
  wrappers de archivos y contador de rendimiento. 227 raíces siguen sin clasificar
  y 166 sitios indirectos en los registros están sin resolver. No es ruta hasta título.
- **Documentado:** `BASE_STARTUP_MAP.md` y JSON de metadatos; comentarios/grupos
  locales del desensamblado permanecen ignorados. Plan/progreso y experimento
  enlazan evidencia nueva. No se atribuye MessageBoxA al aviso de actualización.
- **Pruebas:** tres tests sintéticos nuevos para el analizador (ramas/retornos,
  salto indirecto sin fallthrough inventado y presupuesto); cinco Python totales pasan.
  No se añadieron dependencias ni se descargaron herramientas.
- **Integridad y límites:** EXE base leído y hash antes/después igual; no se ejecutó
  el juego ni se escribió en OG. No hay commits ni publicación. Avance permanece
  12%, jugabilidad 0%; F1 mapa completo pendiente de callbacks/recursos/camino al título.
- **Siguiente:** resolver jump tables de callbacks, archivos/configuración y
  subsistemas inicializados; elegir un corte de arranque acotado para traducir.

## 2026-11-16 — 017: cuatro tablas de salto de callbacks verificadas

- **Modificado:** analizador de arranque con cuatro descriptores de switch revisados
  para el hash base; valida índices y destinos ejecutables, exige operando JMP
  esperado y recorre cada destino. Conserva límites/comentarios por grupos.
- **Contrastado:** 28+15+50+242 = 335 índices normalizados válidos coinciden con
  Unicorn en ejecución aislada de carga de byte y salto; no ejecuta handlers ni
  juego completo. Las cotas previas se revisaron estáticamente, no mediante esa prueba.
- **Resultado:** 247 raíces de recorrido (antes 243); 231 sin clasificación. Los
  dos callbacks ya no tienen jump tables pendientes en el recorrido; quedan diez
  llamadas indirectas en el procedimiento de ventana. Total de sitios indirectos
  sigue 166, pues las ramas nuevas también descubren llamadas antes no recorridas.
- **Configuración:** referencias NoBgmPlay.txt y _FCommand.Txt en 0x439ED0;
  patrón de prefijos/concatenación observado, formatos y efectos aún pendientes.
- **Pruebas:** dos tests sintéticos adicionales de índices inválidos y destinos
  compartidos; siete Python totales pasan. Hash del EXE original antes/después igual.
  No se descargaron herramientas ni se escribió en OG ni se publicó el proyecto.
- **Actualizado:** mapa Markdown/JSON y siguiente trabajo del registro de progreso;
  AGENTS.md recuerda informar los límites reales de uso Codex por separado, sin
  guardar identificadores de cuenta. La lectura se obtuvo de la aplicación.
- **Límites:** 12% planificación, 0% jugabilidad. F1 mapa completo permanece abierto:
  faltan llamadas/callbacks, recursos y contratos para alcanzar el título.

## 2026-11-16 — 018: F1 alcanza cinco de seis entregables (83%)

- **Objetivo del usuario:** trabajar en F1 hasta al menos 80% o una consulta necesaria.
  Se conserva el denominador de seis entregables; siguiente umbral real: 5/6, 83%.
- **Creado:** `scripts/audit_resource_layers.py`, `RESOURCE_LAYERS.md/JSON` y dos
  tests sintéticos del índice PAC. Auditoría de las 183 rutas, categorías y hashes;
  verifica otra vez inventario completo idéntico al inicial y doce directorios PAC.
- **Evidencia de traducción:** se leyeron readme/unpatch locales sin ejecutarlos;
  45 sueltos son objetivos de retirada, todos tienen candidatos de igual nombre
  empaquetados: 42 difieren de todos sus candidatos y tres coinciden con alguno.
  Dos EXE activos y dos respaldos J asociados a las instrucciones se identifican.
  No se certifica autenticidad comercial ni japonés restaurado a partir de nombres.
- **Dependencias:** matriz de literales PAC por base/expansión; adicionalmente se
  verifican en CFG las nueve llamadas de registro base en 0x438890 a 0x4238B0,
  IDs 0–8 y rutas. Ramas de BGM/SE condicionales; precedencia de búsqueda pendiente.
- **Protocolo creado:** `REFERENCE_COMPARISON_PROTOCOL.md` define entorno, aislamiento,
  hashes, entradas, repetición, tiempos, imagen, audio, estado, seis escenarios,
  evidencias y estados pending/pass/fail/inconclusive. Define criterios, no inventa
  ejecuciones; las capturas y aceptación del usuario siguen pendientes.
- **Aceptación F1:** se cierran mapa de recursos/capas auditado y protocolo definido.
  Queda abierto mapa completo de arranque hasta título. F1: 3/6 → 5/6 (83%);
  global: 12% → 14% por hitos; jugabilidad 0%. No se cambiaron pesos ni denominador.
- **Comprobado:** nueve tests Python pasan. Metadatos consistentes: 183 archivos,
  doce PAC/1.639 entradas y nueve registros base; suma global de puntos 14/100.
  Dos auditorías completas de recursos ejecutadas sin modificar la fuente.
- **Modificado:** plan, progreso, README y especificación reflejan los entregables.
  No se descargaron herramientas, ejecutó juego, extrajeron assets a disco ni
  publicaron archivos. OG intacto por comparación de las 183 rutas/tamaños/hashes.
- **Pendiente:** cargadores/precedencia, callbacks, recursos e inicialización
  hasta título; preparar referencia ejecutable solo en copia de trabajo y pruebas
  del usuario cuando corresponda. Se avisa al alcanzar el umbral solicitado.

## 2026-11-16 — 019: cierre de F1, mapa estático hasta título

- **Completado:** último entregable F1. Estado inicial 8 (logos/advertencias),
  transiciones a 9 (vídeo) o 2 (título), carga/actualización/dibujo del título y
  ramas de fallo localizados por CFG, datos, recursos y llamadas del hash base.
- **Analizador ampliado:** catorce switches revisados, 420/420 índices válidos
  normalizados contrastados con despacho x86 aislado; 1.098 raíces a profundidad 3,
  sin alcanzar presupuesto de 1.500 ni truncar raíces. Las 398 indirectas de la
  exploración amplia permanecen explícitas; no se afirma recuperar todo el binario.
- **Creado:** `build_startup_contracts.py`, `STARTUP_TO_TITLE.md`,
  `STARTUP_CONTRACTS.json` y `F1_ACCEPTANCE.md`. Verifica 17 llamadas directas,
  estado inicial y tres escrituras de transición; reúne 23 raíces acotadas,
  siete recursos por nombre, catorce fondos y metadatos PE de diálogo/icono.
- **Hallazgos:** aviso antiguo en DialogBoxParamA con recurso 109/callback 0x4243E0;
  texto por 0x424310. El lector 0x423AA0 intenta suelto y luego slots 8→0 del base.
  Fondos 001–008 en CG base, 009–014 en expansiones. No se mezclan en la enumeración.
  El update boot usa 0x45FF80, la función ya contrastada en 361 entradas.
- **Pruebas:** diez Python pasan; se añade caso de switch directo con normalización
  negativa. Contratos de llamadas/estados y recursos verificados por script; inventario
  completo posterior coincide en las 183 rutas/tamaños/SHA-256 con el inicial.
- **Actualizado:** mapa/capas y JSON, plan, progreso, README y especificación.
  F1 5/6→6/6 (100%), global 14%→15%; jugabilidad 0%. Mismos pesos/criterios.
- **Alcance del cierre:** auditoría del camino objetivo, no runtime implementado
  ni título observado. Las obligaciones Win32/COM, ABI, FPU/tiempo, decodificación
  y comparación visual permanecen asignadas a F2–F4; no se borran incertidumbres.
- **Integridad:** OG solo lectura; no se ejecutó juego, aplicó parche, descargó
  herramienta, distribuyó recurso ni publicó el repositorio. Sin consultas necesarias.
- **Siguiente:** F2, corte de inicialización traducible y contratos comprobados
  para seleccionar generador/runtime. Avance de uso Codex se informa aparte.

## 2026-11-16 — 020: F2 contrato FPU/tiempo y brechas numéricas reproducidas

- **Creado:** evaluate_fpu.py, seis casos sintéticos propios con expectativas
  matemáticas independientes, y FPU_TIMING_CONTRACT.md/ FPU_COMPARISON_RESULTS.json.
  Compilan ambos traductores sin alterar sus fuentes ni descargar herramientas.
- **Resultado:** Theseus 1/6 y pcrecomp 3/6 en comparación completa de estados
  observados. Ambos pierden el intermedio extendido de (2^53+1)-2^53 y no honran
  down/truncate en las conversiones probadas. Theseus además difiere en AF.
  Los seis casos no verifican todo x87; diferencias quedan preservadas.
- **Contrato:** precisión/control/status x87, restauración y operaciones observables;
  separar reloj/ticks/presentación y verificar la relación 60/120, sin asumirla.
  Los dos candidatos no quedan adoptados por haber pasado pruebas enteras.
- **Referencia real:** probe_conversion_contract.py comprueba el helper 0x47010C
  aislado en Unicorn: 96/96 combinaciones de valores/control inicial confirman
  truncamiento a int64, restauración CW, EBP y retorno/ESP. No es código traducido
  validado ni prueba de NaN/infinito/overflow. FPU_CONVERSION_REFERENCE.json conserva
  metadatos; no se copian bytes ni recursos a docs.
- **Avance:** F2 5/10→6/10 por el contrato y brechas identificadas; global
  15%→16%. Quedan aceptación diferencial amplia, bridge e imports/callbacks y ADR.
  Plan, progreso, README y especificación actualizados; jugabilidad 0%.
- **Integridad:** no se ejecutó el juego ni se modificó OG; hash base antes/después
  igual. Herramientas en la ubicación acordada y derivados ignorados bajo out.
- **Límite de sesión solicitado:** consultar uso real y detenerse al alcanzar 95%
  de 5 horas, o antes si hace falta consultar al usuario. Sin nueva decisión requerida.

## 2026-11-16 — 021: helper real traducido a Rust y doble referencia numérica

- **Retomado:** usuario pide continuar; lectura Codex 0% de 5 horas al reiniciarse.
- **pcrecomp real:** extensión --pcrecomp en probe_conversion_contract.py compila
  el helper sin modificar su cuerpo: 6/96 estados completos coinciden; control,
  flags y 24 enteros difieren. No se declara éxito del candidato.
- **Creado:** crate rbo-x87-experiment, contexto acotado seguro, flags/memoria y
  conversión software 80 bits; evaluate_rust_conversion.py emite Rust AOT por
  instrucciones admitidas del helper. No intérprete, emulador ni fallback del juego
  durante el EXE nuevo. Cuerpos generados agrupados/comentados solo bajo out.
- **Dependencias:** rustc_apfloat 0.2.3+llvm-462a31f5a5ab, bitflags 2.13.2 y
  smallvec 1.16.5 en caché externa; versiones/checksums fijados en Cargo.lock,
  licencias retenidas y avisos/TOOLS.md actualizados. No es selección de runtime final.
- **Observado:** primer run Rust coincide en estado entero/memoria/control, pero
  discrepa del status Unicorn en 603 casos. Una referencia C/asm propia en hardware
  x87 confirma esos bits y el entero del backend Rust: 692/692 observaciones
  combinadas coinciden. Se conservan informes originales y diferencias del oráculo.
  Restricciones de asm corregidas y prueba repetida antes de aceptar resultado.
- **Pruebas:** tres tests Rust nuevos (redondeo/precisión, inválidos/unmasked y
  memoria/flags), ocho previos pasan. Se actualizó lock offline tras retirar dos
  dependencias sin uso; formato Rust aplicado. Queda validar --locked final.
- **Documentado:** RUST_X87_CONVERSION.md y metadatos de comparación; límites:
  solo subconjunto de instrucciones, máscaras de excepción, no tags/pila x87 completa,
  no C1/FIP/FDP ni juego iniciado. Más investigación/bridge/ADR pendientes.
- **Corrección documental:** README, especificación y plan tenían mojibake de
  lecturas anteriores con encoding implícito; se repararon líneas a UTF-8 sin cambiar
  decisiones ni pesos. Las escrituras nuevas indican UTF-8 explícitamente.

## 2026-11-16 — 022: puente nativo y decisión de estrategia; cierre de F2

- **Creado:** crate privado rbo-bridge-experiment, ejemplo native_bridge,
  NATIVE_BRIDGE_EXPERIMENT.md/RESULTS.json, ADR-0003 y F2_ACCEPTANCE.md.
- **Probado:** GetModuleHandleA(NULL) de Windows real desde frame guest32, tabla
  de handles sin truncar punteros, callback nativo a función compilada, RET 16,
  suma 6912, LRESULT -5, errores visibles de import/destino/argumento ancho/token
  retirado. Ventana message-only destruida y clase desregistrada con resultado
  comprobado. No es WNDPROC de RBO ni soporte general de todos sus mensajes/COM.
- **Seguridad del alcance:** núcleo sin unsafe; FFI del ejemplo acotada/documentada,
  catches de panic/error antes de frontera ABI, sin archivos del juego ni UI visible.
  Callbacks desconocidos nunca saltan a bytes originales. Tres tests Rust de
  frame/handles/fallos pasan; catorce Rust totales pasan con --locked.
- **Dependencias:** windows-sys 0.61.2 y windows-link 0.2.1 fijadas en Cargo.lock,
  caché bajo tools; licencias retenidas y notices/TOOLS.md actualizados.
- **Decisión:** AOT Rust incremental, estado explícito y servicios host tipados;
  los candidatos sin cambios no satisfacen precisión/control observados. Mantener
  Python como harness y dirección Rust de herramientas/runtime. No significa
  traductor completo ni que el costo/performance de todo RBO esté ya resuelto.
- **Validación:** helper Rust formateado vuelve a pasar 692/692 con doble referencia;
  las discrepancias Unicorn/hardware quedan en informe. Dev helper admite bridge.
  Se completan los puntos de F2 por diferencial, puente y ADR, sin cambiar pesos.
- **Avance:** F2 10/10, global 20/100, F3 pendiente, jugabilidad 0%. Los contratos
  incompletos de runtime, lifecycle, COM, FPU y tiempo están enumerados para F3.
- **Integridad:** no se modificó/ejecutó OG ni publicó el repositorio. El uso real
  Codex se consulta aparte; se termina F2 antes de alcanzar el tope solicitado.
- **Cierre verificado:** diez Python pasan, formato y diff sin errores. Nueva
  auditoría completa coincide en las 183 rutas/tamaños/hashes. Run Rust final
  692/692 incluye hashes del generador, backend, código y lock; referencia nativa
  también comprueba preestado de excepción. Todos los paquetes nuevos tienen
  directorio de licencias retenidas. Tablas/progreso concuerdan en 20/100.

## 2026-11-16 — 023: F3, memoria/contexto y primer corte AOT Rust (en curso)

- **Instrucción:** avanzar F3 sin detenerse por bloques intermedios; parar al uso
  real 95% de 5 horas o consulta necesaria. Lectura inicial 23%, sin nueva decisión.
- **Creado:** rbo-runtime: regiones guest32 comprobadas, permisos, BSS, pila/TEB,
  CPU/flags, presupuesto, despacho a bloques compilados y servicios tipados.
  No decodificador ni mapeo de memoria ejecutable nativa.
- **En curso:** compilador AOT Rust/iced-x86 para inicialización de aplicación
  hasta antes de RegisterClassA: copia de command line y tabla de 2.000 punteros.
  Includes datos PE inertes por regiones y parches IAT a stubs virtuales propios.
  El CRT/entry completo, ciclo de ventana y juego siguen pendientes.
- **Límites:** heap acotado y operador new de éxito como servicio explícito; fallos
  complejos de asignación no se simulan como éxito. No sumar puntos hasta comparar
  ejecución con referencia aislada y verificar efectos/diagnósticos.

## 2026-11-16 — 024: primer tramo ejecutado y lector PAC traducido (F3 en curso)

- **Verificado:** AOT de aplicación hasta antes de RegisterClassA: 10/10 escenarios
  frente a referencia aislada, y 10/10 usando tres APIs Windows reales. Compara
  ocho registros, flags, copia de argumentos, tabla de 2.000 punteros, pila y llamadas.
  Las APIs de referencia son stubs de contratos explícitos; no arranca el juego.
- **Añadido:** rbo-host-win32 con handles opacos y llamadas tipadas, Reply con
  escrituras guest/LastError, servicios de archivos de solo lectura, QPC/QPF/timeGetTime.
  No pasa punteros guest a Windows; escritura a OG/CreateFile con write se rechaza.
- **Pipeline:** build_initialization.ps1 y acción init preparan con Rust/iced-x86,
  fijan resolución offline desde lock, formatean, compilan --locked y ejecutan
  una comprobación. Manifiesto binario congela hash de imagen; chunks protegidos
  por SHA-256 y regiones con permisos. Error de ruta Windows extendida corregido;
  run-001 fallido conservado, sin sobrescribirlo.
- **En curso:** perfil PAC del base traduce 0x4229E0 y wrappers de archivo:
  XOR/IMUL8/SHL/SBB, GlobalAlloc fijo y operaciones .data/pila/heap. Primera ejecución
  lee el directorio ETC.PAC con I/O real y produce metadatos; falta comparar los
  doce PAC y casos de error antes de conceder aceptación del lector.
- **Pruebas nuevas:** regiones/BSS/permisos/overflow, flags, archivo binario/seek/EOF/
  cierre y rechazo de escape de raíz. Fallos de nuevos servicios siguen visibles.
- **Límites:** CRT/entry completo, recursos gráficos, callbacks reales completos,
  eventos/hilos y sincronización de gates aún no integrados. Presupuesto se amplía
  a dos millones de operaciones por corte para el bucle de directorio. No F4.
- **Estado solicitado por el usuario:** se cierra solo el bloque del constructor,
  2/15 de F3 (~13%), global 22/100; contexto y servicios permanecen sin crédito
  hasta la aceptación de sus pruebas. F3_INITIALIZATION_STATUS.md registra límites.

## 2026-11-16 — 025: lector PAC contrastado y pausa solicitada

- **Resultado:** compare_pac_runtime.py compara AOT real y referencia x86 aislada
  con contratos de I/O/heap. 13/13 casos coinciden: doce PAC y ausencia de archivo;
  directorios/descriptor, ocho registros, flags, asignaciones y llamadas. No payloads.
- **Límites del oráculo:** usa seek(0,2) para tamaño; no altera resultado actual al
  retornar inmediatamente, pero debe cambiarse a fstat antes de reutilizarlo.
- **Pausa:** el usuario pide descanso e informe; se guarda F3_CHECKPOINT.md y se
  detiene la implementación. No se realizan cambios de runtime adicionales.
- **Estado:** F3 2/15 (13%), global 22/100. Nuevos servicios/lector aún no cierran
  bloques enteros de contexto/servicios; faltan callbacks reales, reloj, COM/hilos,
  pruebas y documentación finales. No hay arranque ni aceptación visual del juego.

## 2026-11-16 — 026: referencia Overbright aportada por el usuario

- **Revisado:** commit 021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f, once archivos:
  README, arquitectura/build, manifiesto, procedencia, paridad, desviaciones,
  fingerprint y dos módulos Rust. Solo lectura; no build, tests ni juego ejecutados.
- **Creado:** OVERBRIGHT_REFERENCE.md; registro/informe de investigación actualizado
  a veinte repositorios y 66 fuentes fijadas con SHA-256. Caché bajo tools/rbo-native.
- **Hallazgos:** reimplementación semántica Rust con anotaciones del binario;
  no se establece generación automática x86→Rust. Aprovechables el registro de
  hipótesis y la primera divergencia por escenario. Algunas herramientas/capturas
  referidas son privadas; cobertura upstream no se toma como verificación propia.
- **Límites:** no adoptar ticks/decisiones numéricas ni mejoras de otro juego;
  licencia declarada GPL-3.0-or-later, sin incorporar código ni cambiar ADR-0003.
  F3 permanece en pausa, 2/15, global 22%; no se modifica OG ni el runtime.

## 2026-11-16 — 027: reanudación F3, contratos enteros y relojes

- **Reanudación:** autorizada por el usuario. Se corrige GetFileSize del oráculo
  compare_pac_runtime.py a fstat, conservando la posición. Se añade esa condición
  al test de archivos del runtime. Trece comparaciones PAC siguen pasando en
  out/f3-init/pac-differential-002, sin modificación de la fuente.
- **Creado:** examples/cpu_contract.rs y compare_runtime_integer.py. 3.032 casos
  sintéticos comparan SBB 8/16/32, IMUL8 y SHL/SHR32 con Unicorn independiente;
  pasan todos los resultados y flags definidos. Flags indefinidos se excluyen.
  Informe local integer-resume-001; no es cobertura completa de CPU.
- **Creado:** rbo-host-win32/tests/clock_contract.rs: QPC/QPF/timeGetTime reales,
  escritura i64, guardas, ABI/stdcall, monotonía y rechazo previo de puntero inválido.
  Dos pruebas pasan; no se deduce frecuencia de simulación de estas observaciones.
- **Comprobaciones:** cargo test --workspace --locked pasa, 21 pruebas Rust;
  cargo fmt --all aplicado a fuentes existentes, sin cambio de comportamiento
  pretendido en esos ajustes de formato. No hay arranque ni ventana del juego.
- **Pendientes:** callbacks reales/reentrada, cortes ampliados, CRT/SEH, FPU,
  COM/hilos y sincronización. Puntuación formal conservada: F3 2/15, global 22%.

## 2026-11-16 — 028: procedimiento de ventana real y suspensión de servicios

- **Runtime:** Machine.advance devuelve servicios pendientes por valor y
  complete_service valida efectos antes de aplicarlos; permite liberar préstamos
  antes de entrar a Windows. begin/end_callback conserva estado interrumpido,
  comprueba limpieza stdcall y mantiene memoria/servicios/presupuesto compartidos.
- **Generador:** perfil window-procedure (0x46DD70–0x46E13A), CLI prepare-wndproc,
  window_runner.rs.txt y soporte wndproc en build_initialization.ps1. Los saltos
  indirectos resuelven únicamente bloques compilados por límites decodificados;
  destinos ausentes siguen fallando. Servicios DefWindowProc/ShowCursor/PostQuit
  con contratos explícitos. Cuerpos derivados solo en out/f3-init/wndproc-*.
- **Creado:** compare_window_procedure.py y callback_probe.rs. 1.131/1.131 casos
  concuerdan en efectos definidos, registros, memoria y servicios, slots vacíos;
  handler desconocido rechazado. Primer informe conservado: 45 diferencias AF;
  segundo conserva dichas diferencias pero excluye AF solo cuando su último
  escritor lo deja indefinido, siguiendo Capstone. WndProc no lee AF.
- **Windows real:** cinco mensajes escalares atraviesan SendMessageA → callback
  AOT real → DefWindowProcA, conservando estado interrumpido. Ventana message-only
  propia del probe, no creación de ventana RBO ni aceptación visual. Mensajes con
  punteros y ciclo de vida quedan rechazados por este probe. No truncar HWND x64.
- **Pruebas:** dos tests nuevos de callbacks anidados, errores, pila y validación
  conjunta de parches. Workspace --locked: 23 tests pasan. Artefacto wndproc-003
  compila y ejecuta probe; informe nativo en native-verification.json.
- **Límites:** callbacks registrados del juego aún no traducidos; COM/CRT/SEH,
  FPU del camino completo, estructuras de ventana y creación real pendientes.
  Sin cambios de arquitectura, recursos distribuidos ni modificaciones de OG.

## 2026-11-16 — 029: creación nativa desde el prefijo traducido

- **Ampliado:** perfil application-window desde 0x46DBD0 hasta 0x46DCDC,
  WndProc y registro de punteros. CLI prepare-window y perfil window del constructor.
  RegisterClass/CreateWindow usan snapshots tipados del layout x86; campos se
  convierten individualmente a estructuras x64 y handles de recursos por tipo.
- **Host:** sesión sin préstamos activos a través de APIs que reentran, árbol de
  callbacks con argumentos guest/depth/retorno y resultados del procedimiento
  predeterminado. HWND/HDC se representan por tokens, sin truncar punteros nativos.
  CREATESTRUCT/RECT/WINDOWPOS durante este corte se reenvían como referencias
  opacas no mapeadas: su lectura guest falla. No es marshaling general de estructuras.
- **Hallazgos:** window-001 falló visiblemente ante 0x281 y luego 0x282; se añadieron
  WM_IME_SETCONTEXT (flags escalares) y solo IMN_OPENSTATUSWINDOW (w=2,l=0)
  tras revisar Microsoft Learn. Otros comandos permanecen sin implementar.
- **Verificado:** window-002 se construye y crea/cierra la ventana con parámetros
  originales, deteniéndose antes del resto del arranque. compare_window_initialization.py
  pasa 3/3 casos: replay del árbol observado de callbacks en instrucciones x86
  aisladas, registros/flags/pila/tabla/argumentos/servicios coinciden. El OS no es
  referencia independiente: se reutilizan sus resultados y argumentos, declarado.
- **Límites:** no se alcanza bucle principal ni título; limpieza de este probe es
  host-only, no teardown del juego. Sin CRT/SEH/COM/handlers registrados/FPU completa.
  No se cambia OG, no se distribuyen derivados y no se concede cierre completo F3.

## 2026-11-16 — 030: referencias TH04/REA aportadas durante F3

- **Creado:** TH04_REA_REFERENCE.md; actualizado informe y registro de fuentes.
  TH04 main d21200a y port/modern-64 1ba7107, REA ddd0d6d (package 6.9.0).
  24 archivos documentales/fuentes selectivas en tools/rbo-native/references,
  identificados por commit/hash. Total 22 repositorios y 90 archivos fijados.
- **Hallazgos:** TH04 DOS PC-98 reconstruido y port C++17 se distinguen de PE32
  AOT Rust. Métricas de exactitud tienen denominadores acotados. REA aporta
  proveedores y evidencia, no traducción automática ni prueba universal de paridad.
  Su documentación atribuye también puentes históricos específicos de proyecto.
- **Aplicación:** hipótesis/obligaciones/dependencias explícitas y preparación local
  por hash; no importar relajaciones de fidelidad, invencibilidad ni permisos de
  otros proyectos. Windows/Ghidra P0 experimental tiene límites documentados.
- **Comprobaciones/límites:** lectura de fuentes primarias y snapshots con SHA-256;
  no se ejecutó/instaló REA ni TH04 ni se cambió MCP/arquitectura/licencia. Se
  mantiene el trabajo F3 autorizado y la instalación OG de solo lectura.

## 2026-11-16 — 031: comprobaciones de imagen y x87 acotado para gates

- **Imagen/callbacks:** test de chunk alterado, ruta que escapa e intervalo fuera
  de imagen; tres tests Windows de callback nativo, retorno negativo, error/limpieza
  y referencias opacas. Fuentes generadas explicitan entradas/efectos/certeza.
  Dos builds window-003/004 producen fuentes/imagen/lock idénticos; esto no prueba
  EXEs byte a byte reproducibles. Auditoría completa OG: 183 archivos idénticos.
- **Creado:** runtime/x87.rs, ejemplo timer_fpu_contract, fixture C propia de
  hardware y compare_timer_fpu.py. FILD i32 → FIDIV i32 → FSTP f32: división racional
  entera con redondeo PC24/53/64, RC4 y rango de exponente extendido; conversión
  de almacenamiento mediante rustc_apfloat. Sin intermediarios host f32/f64.
- **Comprobado:** 6.516/6.516 secuencias coinciden con x87 hardware: representación
  intermedia de 80 bits, resultado binary32, control y status/TOP/C1. Incluye cero,
  negativos, extremos i32, divisiones inexactas y excepciones enmascaradas.
  Referencia y resultados en out/f3-init/timer-fpu-001; no contiene código del juego.
- **Dependencias:** rustc_apfloat ya fijado/disponible pasa a dependencia directa
  del runtime; Cargo.lock actualizado offline, sin descarga nueva ni cambio de
  versión. cargo --locked rechazó primero el lock anterior como corresponde;
  actualización offline y pruebas del runtime posteriores pasan (9 pruebas).
- **Límites:** no es x87 completo; solo historial FILD i32/división única. Pila
  agotada/overflow, precisión reservada e historiales no implementados fallan.
  Excepciones no enmascaradas detienen el corte; no se entrega SEH Windows.
  Integración de instrucciones/gates y control efectivo del juego todavía pendiente.

## 2026-11-16 — 032: gates integrados y aceptación del contexto acotado

- **Integrado:** X87State por Machine y snapshots de callback con estado FPU;
  lowering FILD/FIDIV/FSTP más ADC/CDQ/MUL/IMUL32/DIV/IDIV/RCR. El estado
  interrumpido de FPU se comprueba también en callbacks anidados propios.
- **Creado:** perfil timer-gates, timer_runner.rs.txt, CLI prepare-timers y
  compare_timer_gates.py: doce funciones originales (inicializar/consultar gates
  QPC/fallback, comparadores de intervalo y helpers enteros de 64 bits).
- **Comprobado:** 49/49 casos con relojes inyectados y representación/estado FPU
  de hardware independiente; incluye fronteras, atraso, wrap firmado QPC y DWORD
  de timeGetTime, además de división FPU por cero enmascarada. No impone 120 Hz.
  8.400/8.400 vectores enteros, 6.516 FPU, 29 tests Rust y 10 Python pasan.
- **Regresión:** builds nuevos verified-005/pac-002/window-005/timers-002 y
  comparaciones 10+10, 13, 3 y 49 pasan. Los errores de ensamblado de perfiles
  faltantes se corrigieron antes de generar; un vector de test IDIV inicialmente
  excedía el cociente i32 y se corrigió la expectativa, no la operación.
- **Constructor:** conserva versiones del lock copiado usando resolución offline
  en vez de regenerarlo desde cero; manifiesto incluye hashes del código propio
  consumido además de fuentes generadas/imagen/lock. Avisos de licencias actualizados.
- **Aceptación:** F3_CPU_ACCEPTANCE.md cierra cinco puntos de contexto del corte
  acotado con errores explícitos; estado/plan/especificación actualizados: F3 7/15
  (47%), global 27%, jugable 0%. No se cierra F3 ni CRT/SEH/CPU/FPU completos.
- **Pendientes:** imports/COM/handlers, resolución de recursos, hilos/sincronización
  y avance pasado CreateWindow. OG intacto; sin descarga de herramientas nueva.

## 2026-11-16 — 033: mostrar/actualizar/foco y error síncrono de lectura

- **Ventana:** servicios tipados ShowWindow, UpdateWindow y SetFocus; perfil
  window-lifecycle hasta 0x46DD07, antes de ShowCursor/tiempo CRT. Cada API puede
  reentrar con préstamos liberados. Callback registra import propietario para
  reproducir árboles durante creación y también durante actualización/pintura.
- **Verificado:** lifecycle-002 y lifecycle-differential-001, 3/3 replays x86
  coinciden en registros/flags/pila/memoria/servicios; ahora incluyen WM_PAINT.
  HRGN/HDC nativos se reenvían mediante tokens. No se inicia el motor ni el juego.
- **Configuración:** se habilita el feature KeyboardAndMouse de windows-sys ya
  fijado para SetFocus; sin nueva versión ni instalación. Constructor/CLI/runner y
  comparación ampliados; no cambia el peso/progreso por este avance incremental.
- **Archivos:** fallo ReadFile ahora devuelve también contador de bytes cero,
  según contrato síncrono documentado por Microsoft; antes conservaba el contador
  anterior. Test de handle inválido, sin modificar destino. Pendiente pase posterior.
  Fuente: https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfile
- **Pendientes:** tiempo CRT/semilla, bombeo MSG guest32, handlers/COM y servicios
  restantes. F3 7/15, global 27%, jugable 0%. Original permanece de solo lectura.

## 2026-11-16 — 034: fecha/zona horaria y semilla CRT acotadas

- **Creado:** calendar.rs con GetLocalTime/GetSystemTime/GetTimeZoneInformation
  y WideCharToMultiByte tipados, estructuras serializadas campo a campo. Features
  SystemInformation/Time/Globalization de windows-sys existente, sin nueva versión.
- **Generador/runtime:** SAR32, MOVSX, IMUL de tres operandos y LEAVE; seis
  funciones del camino 0x46DBB0 → calendario/zona → 0x47141C. Perfil calendar-seed,
  CLI prepare-seed, runner y soporte seed en constructor.
- **Frontera CRT explícita:** 0x478E66 se vincula a EnvironmentLookup propio
  solo para observar ausencia de TZ; no es import original de DLL. Si TZ existe
  o se pide otra variable, falla en vez de inventar su semántica. Ramas DST por
  fallo del proveedor y CRT general siguen sin cobertura.
- **Comprobado:** seed-001 compila/ejecuta con APIs nativas. Nuevo
  compare_calendar_seed.py: 28/28 casos con salidas de APIs fijadas/nativas
  reproducidas contra instrucciones x86; registros/flags, semilla, caches de zona
  y pila coinciden. Incluye repetición, offsets/DST, años fuera de 1970..2038 y
  desbordamiento de segundos retenido. No es comparación OS independiente.
- **Límites:** no se modifica fecha/zona del sistema ni entorno del usuario. El
  perfil aún está separado del prefijo de ventana; falta composición y bombeo
  MSG guest32. No cambia puntuación: F3 7/15, global 27%, jugable 0%.

## 2026-11-16 — 035: prefijo compuesto hasta el motor y mensajes guest32

- **Creado:** perfil pre-engine hasta 0x46DD19, con ventana, foco, ShowCursor,
  calendario/semilla y bombeo 0x46DAC0. MSG se serializa como 28 bytes guest32;
  Peek/Translate/Dispatch usan una copia nativa retenida y verifican que la copia
  guest no haya cambiado. GetActiveWindow/Sleep/PostQuit tienen contratos tipados.
- **Windows moderno:** primer corte rechazó 0x31F (DWM); se añadió su contrato
  BOOL/LPARAM no usado tras consultar Microsoft Learn. Mensajes registrados con
  ambos parámetros NULL son seguros de reenviar; otros payloads siguen acotados.
  Mensajes de ventanas nativas auxiliares se reenvían sin interpretar su payload;
  el guest recibe referencias opacas, nunca punteros x64 truncados. Esto se limita
  al bombeo observado, que solo consulta ID y reenvía MSG sin modificarlo.
- **Reentrada:** llamadas host tienen identidad por invocación además de PC. La
  primera referencia confundía dos Dispatch del mismo stub; se corrigió el árbol
  de replay con owner_call, conservando orden de entrada/salida y respuestas.
- **Comprobado:** pre-engine-002 / pre-engine-differential-001, 3/3 casos coinciden
  con x86 en registros/flags/pila/tabla/argumentos/semilla/caches y servicios. No
  se entra todavía en 0x439B60 ni se renderiza el juego. Limpieza de prueba es host-side.
- **Correcciones:** LRESULT admite patrones i32 negativos y u32 positivos, rechaza
  valores fuera de guest32. Cursor restaura únicamente incrementos de este probe.
  Sleep usa Win32 real para conservar Sleep(0), con límite explícito del corte.
  Manifiesto declara la sustitución CRT de consulta TZ ausente como tal.
- **Tests:** 8.784/8.784 vectores enteros incluyen SAR. Pase workspace actual:
  32 pruebas Rust reales. Se auditó el recuento: los totales previos sumaban tres
  de más; entradas 027/028/032 y aceptación CPU corregidas a 21/23/29. Los casos
  pasaron; no cambiaron resultados ni puntuación por corregir el conteo.
- **Configuración:** feature Threading del windows-sys existente; sin nueva
  versión/descarga. Pendientes COM/handlers, resolución completa y hilos; F3 7/15.
  Fuente DWM: https://learn.microsoft.com/en-us/windows/win32/dwm/wm-dwmncrenderingchanged

## 2026-11-16 — 036: entrada del motor, COM y pausa solicitada

- **Implementado antes de la pausa:** CoInitialize/CoUninitialize tipados con
  HRESULT sin normalizar, contador de inicializaciones propias y limpieza del
  probe. Feature Com de windows-sys existente. Perfil engine-prefix hasta
  0x439B8E: entra en 0x439B60, limpia indicadores y guarda parámetros 120/60.
  Estos valores no demuestran por sí solos la cadencia efectiva del juego.
- **Comprobado:** engine-prefix-001 y engine-prefix-differential-001: 3/3 replays
  x86 coinciden, incluso con indicadores/parámetros inicialmente envenenados.
  Test propio en hilo nuevo conserva S_OK=0, S_FALSE=1 y limpieza stdcall/COM.
  Workspace --locked: 33 pruebas Rust reales pasan (workspace-com-tests.log).
- **Investigado, no implementado:** integración del lector SystemData.sav
  0x4318B0, helpers de transformación/defaults y data-root de sesión compuesta.
  Desensamblados derivados locales bajo out/f3-init; sin cambios en OG.
- **Pausa:** pedida expresamente por el usuario; se guarda checkpoint y estado.
  F3 7/15 (47%), global 27%, jugable 0%. No se continúa implementación.
  Quedan COM/objetos completos, handlers, recursos, hilos/sincronización y arranque.
  Formato final posterior a estas extensiones aún pendiente; no se declara pasado.

## 2026-11-16 — 037: reanudación del lector de configuración binaria

- Reanudación explícita autorizada; estado/checkpoint/plan vuelven a activos.
- Trabajo previsto: traducir lector SystemData.sav, defaults y helpers, probar
  archivos sintéticos frente a x86 y conectar data-root de solo lectura al arranque.
  Aún sin conceder puntos nuevos: F3 7/15, global 27%, jugable 0%.

## 2026-11-16 — 038: SystemData.sav aislado e integrado

- **Creado:** perfil system-data (doce funciones), system_runner.rs.txt,
  compare_system_data.py y perfil engine-system hasta 0x439B93. CLI/constructor
  y runner ampliados. Sesión nativa acepta data-root explícito y solo lectura.
- **Pruebas:** system-differential-001: 24/24 casos. Payloads sintéticos propios,
  codificados por instrucciones x86 de referencia, contrastan lectura AOT, datos,
  registros/flags, estado auxiliar, pila y servicios. Ausencia, tamaño 0/59/61,
  cabecera incorrecta, payload/checksum dañados, payloads válidos y estado previo
  envenenado. Archivos sintéticos intactos; no se distribuyen datos del juego.
- **Integración:** engine-system-001 alcanza después del lector. Tres replays
  con la copia original (archivo ausente) y tres con fixture válida coinciden
  con x86 en efectos definidos, incluyendo doce palabras decodificadas.
- **Archivos:** resolución distingue errores de política, errores OS y directorios;
  conserva código OS (p. ej. ruta ausente frente a archivo ausente), en lugar de
  convertir todo a 2. Test nuevo de propagación y directorio. La instalación fuente
  nunca se modifica; IO sigue limitado a lectura bajo la raíz elegida.
- **Límites:** semántica de cada campo aún no documentada; no se afirma soporte
  de guardados/progreso/jugabilidad por validar este lector. Pendiente configuración
  siguiente, objetos/handlers/COM completo y hilos. Sin puntos nuevos todavía.


## 2026-11-16 — 039: configuración y aplicación inicial de parámetros

- **Implementado:** perfil engine-config, primero hasta 0x439B9D (28 funciones),
  luego 0x439BCE (32). Generador aot.rs, CLI main.rs, init_runner.rs.txt y
  build_initialization.ps1 ampliados; sin dependencia nueva. Dos getters y dos
  setters descriptivos conservan direcciones originales. No se atribuyen nombres
  de símbolos originales ni significado de opciones sin evidencia.
- **Memoria:** machine.rs/services.rs/memory.rs implementan ReleaseAllocation en
  0x46FDE4 como frontera propia cdecl. NULL es no-op; solo acepta inicio de bloque
  vivo conocido; conserva retorno según contrato explícito. Bloque liberado deja
  de ser accesible. No reutiliza ni reproduce internamente CRT/UB; doble liberación
  y puntero interior fallan. Test comprueba vida de otros bloques y rechazos.
  Manifest declara límites; referencia aplica la misma frontera, no prueba CRT.
- **Pruebas nuevas:** compare_system_config.py genera exclusivamente palabras
  propias bajo out. Ausente, vacío, cabecera corta/incorrecta, payload corto,
  válido, bytes sobrantes, ceros y parámetro -1; estado limpio/envenenado.
  config-differential-001 pasa 16/16 hasta lector; config-differential-002 pasa
  18/18 hasta aplicación, comparando registros/flags/pila, datos y servicios con
  x86 aislado y replies nativos registrados. Datos esperados propios contrastan
  defaults/copias y parámetro de salida. El lector acepta bytes sobrantes; cero
  se conserva; -1 inicializa el parámetro a 60. No demuestra cadencia del juego.
- **Integración:** config-combined-differential-001: 3/3 con ambos archivos
  sintéticos válidos. compare_window_initialization.py ampliado para sus estados,
  raíz y frontera de liberación; no establece paridad independiente del OS.
- **Comprobaciones:** 35 pruebas Rust reales pasan en workspace-system-tests.log.
  Cargo fmt --all aplicado y --check correcto, incluyendo extensiones anteriores.
  Auditoría source-audit-config-001: 183 archivos/2.869.708.558 bytes idénticos al
  inventario inicial. Original nunca ejecutado ni modificado. Sin descargas.
- **Documentado:** checkpoint/status actualizados. Próximo tramo inspeccionado:
  0x46C770 y 0x46DD60, objeto y registro de handler; ramas/callbacks no soportados
  siguen pendientes. No se han integrado por inspeccionarlos. F3 7/15, global 27%,
  jugable 0%; sin puntos adicionales ni título.

- **Cierre de comprobaciones del corte:** workspace-config-tests.log confirma
  35 pruebas Rust y python-config-tests.log confirma las 10 Python; fmt correcto
  después de ampliar a 32 funciones. Nuevo SYSTEM_CONFIGURATION.md registra
  contratos por grupo/dirección, formatos, límites y siguiente frontera IME.
  Importante: +0x78 del objeto recibe la ventana antes de 0x46C770; no se puede
  ignorar IME suponiendo cero. Cinco imports identificados, todavía no implementados.
  Se consultó documentación primaria de Microsoft para vida/balance de HIMC;
  no se instaló herramienta ni cambió arquitectura.


## 2026-11-16 — 040: IME nativo y prefijo anterior al registro de handler

- **Implementado:** servicios tipados IMM32 GetContext/SetOpenStatus/
  AssociateContext/GetDefaultIMEWnd/ReleaseContext, y DestroyWindow restringido
  al HWND auxiliar IME observado. Nuevo ime_session.rs, integración en
  callback_probe.rs y services.rs. Feature Input_Ime del windows-sys ya fijado;
  sin nueva versión ni herramienta. Handles host completos detrás de tokens;
  referencias/deudas por contexto y ventana, sin préstamos vivos durante Win32.
- **Limpieza propia:** restaura asociación y estado abierto previos, balancea
  adquisiciones y después destruye ventanas de la sesión. No agrega esas llamadas
  al flujo guest. Solo asociación NULL soportada en el corte; otros contextos,
  ventanas y tokens inválidos fallan. Tokens de HWND auxiliar no se reutilizan.
- **AOT:** engine-config ampliado a 38 funciones, corte 0x439BEE, después de
  0x46C770 y antes de registrar 0x438D70. Cinco thunks IMM32 y función agrupados
  por responsabilidad. Runner/comparadores incluyen tres campos del objeto.
- **Verificación:** engine-ime-001/ime-differential-001 pasa 3/3 replays x86 con
  servicios nativos registrados. Se observó HIMC no NULL, cierre exitoso,
  desasociación, HWND auxiliar y DestroyWindow exitoso; no son valores simulados.
  config-ime-differential-001: 18/18. ime-combined-differential-001: 3/3 con
  ambos archivos sintéticos válidos. Test nativo en hilo/ventana propios valida
  tokens inválidos, desasociación/NULL y liberación; se amplía para comprobar
  restauración. Primer test no compiló por inicializar un tipo Drop mediante
  actualización de struct; corregido a inicialización mutable, nuevo pase correcto.
- **Límites:** todavía no se instala el handler del motor; no render/audio/título,
  composición de texto japonesa ni IME general. F3 7/15, global 27%, jugable 0%.
  El usuario cambió el límite a 98% usado de 5 horas (2% disponible); consulta real.


## 2026-11-16 — 041: handler del motor, registro y callbacks nativos acotados

- **AOT:** WINDOW_FUNCTIONS ahora incluye 0x438D70, getter 0x402FB0 y setter
  0x438D50. Función completa decodificada, pero los destinos aún no traducidos
  siguen fallando explícitamente; no se declara cobertura completa del handler.
  Ventana de prueba conserva flujo original 0x46DD70 y tabla indirecta.
- **Integración:** engine-config ampliado a 43 funciones y corte 0x439BF8,
  inmediatamente después de registrar 0x438D70. Añade 0x46DD60 y helper de
  liberación IME 0x46C7D0; runner y comparadores exponen primary_handler.
  engine-handler-001/handler-startup-differential-001: 3/3. Configuración después
  de registro config-handler-differential-001: 18/18. No se continúa a APIs nuevas
  después de dicho corte con un handler parcialmente cubierto.
- **Pruebas:** compare_window_procedure.py acepta --engine-handler: 72/72 casos
  para activación/estado/tres valores de opción y mensajes de ramas conocidas;
  compara también cuatro palabras de estado. Un destino desconocido sigue siendo
  rechazado. Regresión previa: 1.131/1.131, conservando diferencias AF indefinidas.
  Cinco callbacks nativos originales conservan CPU interrumpida.
- **Prueba nativa nueva:** window-handler-004 --native-engine-probe instala el
  handler en tabla y envía seis mensajes escalares a ventana propia; todos
  restauran CPU, flags de transición quedan [1,1]. WM_ACTIVATEAPP es escalar;
  no se habilita WM_MOVING con puntero RECT como mensaje escalar general.
  El probe inicializó directamente estado para aislar esta prueba, no arranca RBO.
- **Errores y correcciones:** window-handler-001 rechazó generación por un límite
  de función incorrecto introducido al editar metadatos. Restaurado 0x46E13A;
  window-handler-002 y siguientes compilan/verifican. No se ejecutó código fuente
  original como proceso ni se ocultó el rechazo. Build -003 queda anterior a la
  restricción final de mensajes; usar -004 para prueba nativa.
- **Comprobaciones:** workspace-handler-tests-001: 36 tests Rust correctos;
  python-handler-tests.log: 10 correctos. Formato aplicado/check correcto.
  source-audit-handler-001: 183 archivos y 2.869.708.558 bytes; comparación final
  con inventario pendiente de registrar al cerrar. Sin nuevas herramientas.
- **Siguiente recurso:** grupo icono 101, lenguaje 1041, refiere imagen icono 1.
  Confirmado en PE estático; wrapper 0x46C800 envía WM_SETICON (0x80).
  No cargar ese ID desde el módulo nativo vacío como si fuera el original.
  NativeHost rechaza explícitamente iconos del módulo fuente no reconstruidos;
  conserva la petición 32512 del prefijo, ausente también en el módulo fuente.
  Reconstrucción local del recurso y marshaling de HICON en SendMessage pendientes.
- **Límites:** cierre/reconfiguración de ventana, ramas F1/escape/audio/objetos y
  mensajes con punteros siguen pendientes. F3 7/15; global 27%; jugabilidad 0%.

- **Cierre de 041:** 37 tests Rust correctos, sin warnings, en
  workspace-handler-tests-final-002.log; formato correcto. La prueba de recurso
  conserva icono de sistema/ausencia original de 32512 y rechaza 101 pendiente.
  Corrección del test: Reply no implementa Debug, se usa err() en vez de
  unwrap_err(); eliminado patrón WM_ACTIVATEAPP duplicado. No son errores del juego.
  handler-differential-002 confirma 72/72 y fallo visible de F1 pendiente.
  Auditoría final idéntica al inventario inicial. Checkpoint/status/progreso y
  SYSTEM_CONFIGURATION.md actualizados; no se conceden nuevos puntos de fase.

- **Artefactos finales:** engine-handler-002 y window-handler-005 con fuentes
  finales formateadas. handler-final-differential-001: 3/3 con ambos archivos
  válidos; native-engine-handler-final.json: seis callbacks, estado restaurado y
  flags [1,1]. FUNCTION_ORGANIZATION.md actualizado con grupos/direcciones y
  separación del experimento C histórico. Status distingue estado vigente de
  cortes históricos; checkpoint deja procedimiento concreto para recursos/icono.

- **Preflight de recurso:** icon-preflight-001.json valida estructura del grupo
  101, referencia de imagen, tamaño declarado/real y cabecera DIB, con hashes
  locales. Solo lectura de recursos, todavía no carga nativa ni reconstrucción
  implementada; no se distribuye ningún payload.

- Documentada alternativa de creación del icono desde RT_ICON, contrastada con
  documentación de Microsoft: alineación DWORD y propiedad/destrucción explícitas.
  No implementada todavía ni declarada equivalente a LoadIconA por consultarla.

- **Detención solicitada por cuota:** lectura real 98% de cinco horas usado
  (2% disponible), 43% semanal. Se detiene desarrollo y guarda estado/checkpoint.
  No se almacenan identificadores de cuenta. F3 47%, global 27%, jugable 0%.


## 2026-11-17 — 042: reanudación y recursos de icono autenticados

- Reanudación explícita del usuario; cuota real de 5 horas reiniciada a 0%,
  semanal 43%. Se conserva el límite de detener desarrollo con 2% disponible.
- ImageManifest incorpora metadatos de iconos con compatibilidad de lectura para
  manifiestos anteriores; recursos siguen en los segmentos locales ignorados.
- Nuevos resources.rs en recomp/runtime: árbol PE leído en build, direcciones,
  idioma y hashes de grupo/imagen; validación antes de uso en runtime. Contrato
  limitado al icono DIB de 8 bits y grupo de una imagen de la copia identificada;
  formatos desconocidos fallan. No se ejecuta ni carga el EXE fuente en runtime.
- Pase inicial del workspace correcto; creación del HICON y mensajes Windows
  todavía en implementación. No se concede avance adicional por estos archivos.

- **Implementado en 042:** creación/cache de HICON desde RT_ICON validado,
  alineación DWORD, tamaño original igual a métricas por defecto; otros tamaños
  rechazan hasta definir escalado. Session libera ventanas/clases antes del host
  que posee iconos. NativeHost destruye solo HICON propios; stock/compartidos no.
- **WM_SETICON/GETICON:** marshaling por mensaje: LPARAM y LRESULT HICON se
  convierten por identidad en ambos sentidos, incluidos callback y DefWindowProc.
  No se truncan punteros x64. Mensajes/destinos sin esquema siguen rechazados.
  Probe de intercambio posterior al corte es diagnóstico host explícito, no flujo
  añadido a la lógica original; se está comprobando antes de declarar resultado.
- **Primer rechazo:** engine-icon-001 compiló pero paró en mensaje moderno 0xAE
  durante asignación de icono. Corregido con referencias opacas no mapeadas,
  guardando parámetros nativos íntegros en frame. No se supone esquema escalar.
  engine-icon-002 ya pasa 3/3 replays y 18/18 configuraciones. No título ni juego.
- **Fidelidad del recurso:** compare_source_icon.py, source_icon_probe.rs y
  icon_load_reference.c comparan raster/máscara con LoadIconA en DLL derivada
  cargada solo como datos. icon-pixel-differential-001 pasa: ambos hashes de
  píxeles coinciden y cache conserva identidad. Windres/GCC existentes, versiones
  en resultado local; sin descargas. La imagen RT_ICON no fue alterada por windres.
- **Dependencia de prueba:** serde_json =1.0.145 fijada como dev-dependency del
  host, ya presente. Cargo tree --offline actualiza solo grafo del lock existente.
  icon_diagnostics.rs normaliza color/máscara BGRA para comparación y libera sus
  bitmaps/DC; no exporta imágenes del juego al repositorio.
- **Tests nuevos:** autenticación/ID/longitud/formato/ambigüedad y rango de iconos;
  fixture gráfica propia comprueba cache, tipo de token y destrucción del HICON.
  No contiene datos del juego. Pendiente recuento/pase final al cerrar el corte.
  Fuentes: Microsoft Learn LoadIconA/CreateIconFromResourceEx/WM_SETICON;
  mensaje 0xAE identificado en código primario dotnet/winforms, parámetros opacos.

- **Identidad y callbacks:** el primer intercambio mostró colisión de token HICON
  con HWND 0x10004. Corregido: iconos en 0x16000000+, recursos adicionales fuera
  del rango reservado de ventanas; prueba comprueba que no son iguales. Esto
  conserva comparaciones del código original además de tipar el uso por API.
  Probe icon_exchange valida GET/retirar/poner/GET y CPU/FPU visible conservada;
  engine-icon-003 ejecutó esa prueba antes del ajuste de namespace, cuyo nuevo
  build y resultados se registrarán al siguiente cierre. No se oculta el alcance.
- **Pruebas actuales:** 40 tests Rust pasan en resources-tests-007.log. Nuevos
  tests cubren autenticación, límites, bitmap truncado, idioma ambiguo y vida del
  icono propio. Los píxeles originales siguen ignorados; no se distribuyen.
- **Estado:** corte hasta 0x439C18 después de WM_SETICON; funciones 44. Siguiente
  lector 0x439ED0 usa wsprintfA y helper de pila 0x46FF30, comprueba NoBgmPlay.txt
  y _FCommand.Txt en raíz y _LocalConfig. Esa traducción aún no está implementada.


## 2026-11-17 — 043: lector opcional, helper de pila y tokens de comandos

- **Traducido:** 0x439ED0 hasta 0x43AEE4 (lector con destinos aún no todos
  traducidos), 0x46FF30 (probe/reserva de pila de 8.344 bytes observada),
  0x45BD80 (flag de supresión de música), 0x45F370 (scanner de tokens).
  engine-local-config-002 alcanza 0x439C36, tras ambas ubicaciones opcionales;
  48 funciones. Conserva saltos/tablas por dirección y cuerpos solo bajo out.
- **Servicio:** wsprintfA restringido a %s%s y cdecl, bytes ANSI sin conversiones,
  hasta 1.024 bytes de destino. Valida memoria y rechaza formato/solapamiento no
  verificados; no reemplaza la API completa. Primer pase de compilación detectó
  nombre de método Reply incorrecto; corregido a with_bytes antes de construir.
- **Comprobado:** local-config-differential-001: 3/3 con copia original (archivos
  opcionales ausentes). local-command-differential-001: 20/20 fixtures propias,
  limpio/envenenado, ausencia/archivos vacíos/comentarios/tokens desconocidos,
  presencia de NoBgmPlay y prioridad raíz sobre _LocalConfig. Datos intactos.
  Incluye el recorrido por helper de pila y scanner x86, sin sustituirlos.
- **Fidelidad:** el lector conserva su comportamiento con archivo vacío (buf sin
  lectura efectiva), terminadores y decisión de no probar la ubicación alternativa
  cuando el archivo raíz existe/acepta. No se normaliza ni corrige ese camino.
  No demuestra reproducción de música ni todo el lenguaje de comandos.
- **Tests:** 41 pruebas Rust pasan en root-config-tests-002.log; un test nuevo
  contrasta el formateador acotado con wsprintfA nativo (incluye bytes multibyte,
  vacíos, % dentro del argumento, longitudes), y conserva guardas del destino.
- **Cierre de identidad del icono:** icon-exchange-namespace-001.json comprueba
  consultas/retirar/reponer con token en namespace de iconos; CPU conservada.
  Ya no coincide con HWND 0x10004. Sin título, render de juego ni puntos nuevos.


## 2026-11-17 — 044: consulta DirectDraw 7 con interfaz guest32 tipada

- **Implementado:** com32.rs propio define arena de identidades 0x76000000,
  vtable de datos y stubs de servicio. No contiene punteros nativos ni instrucciones
  del juego. Slot 12 GetDisplayMode y slot 2 Release; otros slots fallan con nombre.
  El generador añade estos imports propios solo al perfil que los necesita.
- **Plataforma:** ddraw_session.rs carga únicamente ddraw.dll de Windows vía
  LoadLibraryEx/GetProcAddress, IID_IDirectDraw7 y driver NULL, sin agregación.
  Guarda referencias nativas completas en registro del hilo; no mantiene préstamos
  RefCell durante las llamadas COM. Libera referencias propias y módulo antes de
  CoUninitialize. No cambia modo/cooperación ni crea superficies/renderizado.
- **ABI:** DDSURFACEDESC2 nativo x64 de 136 bytes se convierte explícitamente a
  x86 de 124; puntero de superficie debe ser NULL. Dos probes propios compilados
  i686/x64 con cabeceras MinGW confirman tamaños, offsets y slots. No se descargó
  herramienta. IID/entrada/descriptor/destinos validados antes de invocar nativo.
- **AOT:** 0x414330 y thunk 0x46E2C0 añadidos, total 50 funciones. Primer build
  engine-display-001 recorrió consulta pero no pudo detenerse a mitad de bloque
  en 0x439C4D y llegó al destino aún no traducido 0x4389E0. Corte corregido a
  0x439C4A y constructor valida que el stop sea frontera real o fin de intervalo;
  engine-display-002 pasa. No se ocultó el rechazo ni se añadió fallback.
- **Comprobado:** display-differential-002: 3/3 replays x86. Probes nativos
  independientes i686/x64 consultan sin cambiar pantalla. Resultado local:
  1920x1080/32 bits. display-native-x86-differential-002 compara los 124 bytes
  completos de descriptor guest con salida real de DirectDraw x86: coincide;
  HRESULT/refcount también. No se infiere soporte gráfico de esta consulta.
- **Corrección del oráculo:** primer informe comparaba orden width/height/bits,
  pero el caller empuja punteros en orden inverso; array por direcciones es
  bits/height/width/objeto/HRESULT. Se corrigió esa expectativa tras confirmar
  instrucciones; no cambiaron datos ni traducción para forzar el resultado.
- **Tests nuevos:** conversión conserva campos/rechaza puntero nativo; arena de
  objetos y vtable readonly, agotamiento explícito. Primer pase corrigió namespace
  de FreeLibrary del binding. Falta cerrar recuento/pase de integración y regresión.
  Referencias primarias: Microsoft Learn DirectDrawCreateEx/GetDisplayMode.
  F3 7/15, global 27%, jugable 0%; objetos/COM generales e hilos siguen pendientes.


## 2026-11-17 — 045: arrays de dispositivos, stores y reinicialización

- **AOT:** primera parte del siguiente stage entra en 0x4389E0 y llama arrays
  0x436A90/0x436AC0/0x436CB0, con wrapper 0x4703FF. Corte compuesto 0x4389E7,
  antes de crear/acoplar dispositivos. 55 funciones. No denominarlo renderizador:
  evidencia posterior vincula el stage a estados de dispositivos/controles.
- **Asignación:** 0x46FE25 es frontera propia de éxito con tamaño/política 0/1;
  wrapper real conserva pushes/pops y convención cdecl. No implementa CRT completo,
  new-handler, OOM ni reutilización; fallos del heap siguen siendo explícitos.
  Se registra en builtin_targets y se eliminó entrada duplicada de metadatos.
- **Stores:** soporte STOSB y REP/REPNE; STOSD comparte implementación por ancho.
  string_contract.rs / compare_runtime_strings.py: 504/504 casos contra Unicorn,
  ambos sentidos DF, ECX cero/no cero, stores sin repetir, flags y memoria completa.
- **Arrays:** perfil aislado device-arrays, runner propio y CLI/constructor nuevos
  para probar limpieza/reinicio sin crear dispositivos físicos. Añade 0x436DF0
  y wrapper 0x4703F4; los caminos con objetos de dispositivo no NULL siguen fuera
  del alcance. Inicializa counts 0..8 solo como experimento de datos, no jugadores
  adicionales soportados por el producto. Se contrasta heap envenenado y limpio.
- **Resultados:** device-array-differential-001: 3/3 del prefijo compuesto.
  device-sequences-differential-002: 32/32 invocaciones en secuencias de crear/
  reiniciar, incluyendo cambios de tamaño y cero. Registros/flags/pila, globals,
  historial de liberación y bytes de todas las asignaciones vivas coinciden bajo
  fronteras propias. No demuestra allocator CRT ni polling/mandos/reconexión.
- **Oráculo corregido:** primer informe 0/32 difería únicamente en hash de pila:
  faltaban tres argumentos iniciales del constructor del runtime en la referencia.
  Inicializados iguales antes de comparar; no se cambió traducción ni se excluyó
  la pila. El segundo informe conserva comparación completa y pasa.
- **Integración:** runner compuesto añade hashes de todas las asignaciones vivas;
  excluye liberadas porque accederlas está fuera de contrato. Falta build/pase final
  con estos nuevos hashes. Sin puntos nuevos: F3 7/15, global 27%, jugable 0%.


## 2026-11-17 — 046: condición de ejecución confirmada

- El usuario confirma detenerse con 20% semanal disponible (80% usado), separado
  del progreso de RBO. Sustituye la condición anterior de 2% disponible de 5 horas.
- Después de 01:00 America/Santiago pide expresamente no usar porcentaje de
  cinco horas como criterio de parada. Checkpoint actualizado; se consultan cuotas
  reales sin guardar identificadores de cuenta. Implementación F3 continúa.

- El usuario pide informe de avance de fase cada 30 minutos durante el trabajo:
  porcentaje por hitos, resultados nuevos y pendientes; separado de cuota Codex.

- Seguimiento de 30 minutos creado en este chat con herramienta de automatización
  y guía OpenAI Docs; solo informes. Checkpoint actualizado al corte de arrays
  con 55 funciones y sus límites, próximo DirectInput aún sin implementar.


## 2026-11-17 — 047: creación de interfaz DirectInput y condiciones byte

- **Native/guest:** DirectInput8Create para versión 0x800/IID_IDirectInput8A,
  módulo actual y sin agregación. dinput_session.rs carga solo DLL del sistema,
  conserva puntero completo fuera de memoria guest y libera referencias antes
  de CoUninitialize. IDs COM usan contador compartido con DirectDraw para impedir
  colisiones; vtable propia readonly separada. Métodos restantes fallan por nombre.
- **Módulo:** GetModuleHandleA(NULL) tipado, resultado de Win32 real recuperado
  como token del módulo propio; nombres de DLL no soportados no se adivinan.
- **AOT:** 0x436E40/0x415E70/0x415EA0/0x46E2C6 añadidas, total 59 funciones,
  corte 0x436ECD antes de crear dispositivos. Conserva la cadena SEH guest como
  datos FS:[0]; no implementa entrega/unwind de excepciones nativas.
- **CPU:** primer build rechazó SETGE CL. Soporte SETGE/SETNE byte por condición
  de flags y escritura parcial de registro; no modifica flags. Perfil diagnóstico
  condition-fragments conserva funciones productivas completas: solo prueba
  instrucciones aisladas reales de 0x415EC6 y 0x438D0A en otro build.
  condition-fragments/condition-fragments-differential: artefactos concretos abajo.
- **Pruebas:** conditions-001/condition-fragments-differential-001: 1.024/1.024
  combinaciones de flags aritméticos/DF y ECX, parte alta preservada. Alcance CL;
  no universalizar otros SETcc por añadir estas dos operaciones.
- **Integración:** engine-input-interface-003/input-interface-differential-002:
  3/3 replays x86, con manager e interfaz guest32, heap vivo y pila/flags/registros.
  input-native-interface-differential-001: creación/HRESULT y refcount de cleanup
  coinciden con programas propios C i686/x64. Solo interfaz; no se adquiere ni
  consulta teclado/mouse/mando y no se afirma compatibilidad física.
- **Oráculo FS:** referencia configura GDT y descriptor FS real hacia TEB guest,
  más segmentos planos DS/ES/SS de 32 bits. Primer intento con FS y SS por defecto
  falló en escritura de pila; corregido SS antes de comparar, no código fuente.
  TEB básico inicializado como runtime. Sintético FS:[0] devolvió patrón esperado.
- **ABI preflight:** DIDATAFORMAT 24/32, DIOBJECTDATAFORMAT 16/24,
  DIDEVICEOBJECTDATA 20/24 (x86/x64); DIDEVICEINSTANCEA 580 en ambos.
  Conversión de formatos/dispositivos aún pendiente. No se cambia la configuración
  ni se captura entrada física por crear la interfaz.
- **Pendiente:** teclado virtual del código fuente, CreateDevice/SetDataFormat,
  cooperación/adquisición y callbacks más adelante. Hilos/sincronización abiertos.
  F3 7/15 (47%), global 27%, juego no iniciado. Sin herramientas descargadas.

- Formato de informes corregido por el usuario: mostrar únicamente porcentaje
  de avance de la fase (por ejemplo F3: 47%), sin explicación ni cuota. El trabajo
  continúa y la consulta de cuota semanal se mantiene para respetar el límite.


## 2026-11-17 — 048: revisión explícita del indicador de F3

- Tras la pregunta del usuario, desglosados los bloques indivisibles 4+4 en
  ocho subhitos de un punto. Se conserva denominador F3=15 y proyecto=100.
  F3_SERVICE_ACCEPTANCE.md define criterios, pruebas, distinción de CPU y servicios
  y límites; no se concede avance por contar funciones o pruebas.
- Aceptados I1 (frontera real de imports/marshalling), S1 (lectura nativa) y
  S3 (backend de relojes). S1 incorpora file_contract.rs/compare_file_services.py:
  18/18 operaciones contra Win32 directo en fixture propia intacta. S3 distingue
  API host de aritmética x87 y de cadencia del juego aún no validada.
- Total F3 10/15 (67%), global 30/100, jugable 0%. Es reconocimiento más granular
  del trabajo acumulado, no una implementación instantánea ni relajación del
  cierre de F3. Callbacks completos, COM/dispositivos mínimos, composición final,
  resolución de recursos e hilos siguen abiertos.
- Actualizados PROJECT_PHASES.md/PROJECT_PROGRESS.json; los documentos históricos
  conservan sus recuentos de aceptación en sus fechas. No se publica repositorio.


## 2026-11-17 — 049: teclado fuente y conversión explícita de DIDATAFORMAT

- **Objetivo:** continuar la preparación de entrada conservando el formato real
  del ejecutable, sin adquirir ni consultar entrada física.
- **Modificado:** runtime/services.rs y com32.rs, host/dinput_session.rs y
  callback_probe.rs, recomp/aot.rs y condition_runner.rs.txt; harnesses
  compare_window_initialization.py, compare_input_interface.py y
  compare_condition_fragments.py, fixture dinput_interface_reference.c.
- **Implementado:** CreateDevice de teclado con identidades guest separadas;
  SetDataFormat slot 11 resuelve cabecera x86 24 y objetos 16 a estructuras nativas
  32/24, GUID y almacenamiento propio estable hasta Release. Límites explícitos
  de objetos/datos, memoria comprobada, HRESULT nativo; destinos desconocidos fallan.
- **AOT:** funciones 0x415ED0/0x4165B0/0x4162B0 de creación y
  0x416600/0x416360 de enlace. Nombres descriptivos inferidos, direcciones conservadas.
  Corte engine-keyboard-format-001: 64 funciones, parada 0x415F78.
- **Verificado:** keyboard-device-differential-001 y
  keyboard-format-differential-001: 3/3 cada uno; formato fuente de 256 objetos
  coincide campo por campo con c_dfDIKeyboard del SDK en programas propios C
  x86/x64, HRESULT cero y cleanup hijo/padre [0,0], informe
  keyboard-format-native-differential-001. No se sustituye el formato fuente
  por el del SDK. Workspace previo a ampliación diagnóstica pasa sus tests.
- **En curso:** ampliar prueba SETGE a DL, validación de formatos malformados y
  pase final de formato/tests. Primer intento conditions-002 rechazado por
  longitud declarada del array diagnóstico (2 frente a 3), corregida; no fallo
  de código original ni evidencia aprobada para ese build.
- **Límites:** sin cooperación/adquisición/polling, sin compatibilidad física
  ni arranque visual. Mantiene F3 10/15 (67%). Sin descargas ni publicación.


## 2026-11-17 — 050: preparación de cooperación de teclado

- **Objetivo:** continuar después de enlazar el teclado, antes de adquirir entrada.
- **Modificado:** services.rs/com32.rs, dinput_session.rs/callback_probe.rs,
  aot.rs, harness compare_window_initialization.py/compare_input_interface.py y
  fixture C dinput_interface_reference.c.
- **Implementado:** 0x4163C0..0x41641E traduce selección de flags original;
  SetCooperativeLevel slot13 resuelve HWND guest a ventana propia viva, solo
  camino nonexclusive/foreground flags6. Otros flags fallan explícitamente.
  Corte engine-keyboard-cooperation-001 0x436EF7, 65 funciones, build válido.
  No Acquire ni GetDeviceState.
- **Verificado previamente:** conditions-003 y condition-fragments-differential-002
  pasan 1.536/1.536 casos SETGE CL/DL y SETNE CL (flags/DF/registro alto).
  Workspace keyboard-format-tests-002 pasa tras añadir dos pruebas de memoria
  malformada/formato independiente y una de layout/almacenamiento host.
- **En curso:** contraste C x86/x64 con ventana propia para cooperación y replay
  de efectos fuente. No herramientas nuevas. Corregida recodificación accidental
  del historial de esta bitácora; se usa UTF-8 explícito al editar documentación.
- **Límites:** ninguna aceptación nueva de subhitos, F3 67%, sin juego iniciado.

- **Resultado cooperación:** build válido y C i686/x64 coinciden en HRESULT de
  SetCooperativeLevel foreground/nonexclusive y cleanup. Primer replay 0/3:
  única diferencia AF (598 frente a 582) después de XOR EAX,EAX 0x416417.
  AF está indefinido para XOR; fuente no lo consulta antes de SUB ESP 0x416500.
  Oráculo conserva valores brutos y documenta máscara 0x10 solo para este corte;
  no cambia runtime, instrucciones originales ni flags definidos. Revisión en curso.


## 2026-11-17 — 051: preparación del búfer de eventos de teclado

- **Objetivo:** preservar asignación fuente de eventos y DIPROP_BUFFERSIZE antes
  de Acquire. Función 0x416500, metadatos descriptivos por responsabilidad.
- **Modificado:** runtime services/com32, host dinput_session/callback_probe,
  recomp aot y harness de replay. Corte planeado 0x436F06, 66 funciones.
- **Implementado:** DIPROPDWORD 20 bytes/HEADER16, DIPH_DEVICE/objeto cero,
  identificador especial SDK DIPROP_BUFFERSIZE=1, cuenta acotada. Conversión
  explícita, no se dereferencia el pseudo-GUID. Otros tipos fallan.
- **Verificado previo:** cooperación teclado 3/3 replays con AF indefinido registrado
  separadamente; C x86/x64 native-differential-001 pasa. No cambios de flags runtime.
- **En curso:** build y contraste SDK del tamaño/SetProperty; pruebas negativas
  y cierre de documentación técnica. Sin Acquire, polling ni compatibilidad física.
- **Límites:** sin nuevo subhito completo; F3 67%, juego no iniciado, OG solo lectura.

- **Resultado búfer:** engine-keyboard-buffer-001 válido, replay 3/3. Referencia
  C x86/x64 coincide en formato/creación/cooperación/SetProperty, ABI 20 y lectura
  GetProperty=100; cleanup [0,0]. Añadida prueba negativa de cabecera/alcance/cota
  DIPROP y assertions layout host. Checkpoint/estado/progreso actualizados sin
  conceder puntos. Formato y pase final aún pendientes.


## 2026-11-17 — 052: adquisición acotada y liberación de teclado

- **Objetivo:** avanzar la inicialización sin consultar ni registrar teclas.
- **Modificado:** runtime services/com32, host dinput_session/callback_probe,
  recomp aot y compare_window_initialization.py. Función 0x416420..0x416454.
- **Implementado:** Acquire/Unacquire slots7/8 con HRESULT real y seguimiento de
  adquisición propia. Limpieza libera adquisición antes de Release, con formato
  vivo hasta finalizar. El flag fuente this+0x28 se conserva incluso si Acquire
  falla, según instrucciones originales; no se reemplaza un fallo por éxito.
- **En curso:** build compuesto 67 funciones, corte 0x436F13 antes del primer
  polling. Comparación x86 de efectos y oráculo Win32 propios pendientes.
- **Límites:** dispositivo no exclusivo de primer plano; sin lecturas de teclas,
  captura registrada, prueba de controles ni nuevo subhito aceptado. F3 67%.

- **Resultado adquisición:** engine-keyboard-acquire-001 válido y replay 3/3.
  Oráculo C i686/x64 devuelve 0x80070005 DIERR_OTHERAPPHASPRIO (sin primer plano),
  igual al código construido; Unacquire C devuelve DI_NOEFFECT=1. Primer harness
  exigía éxito indebidamente y fue corregido para contrastar el fallo observado
  con sus condiciones explícitas; informe native-differential-002 pasa. No se
  afirma adquisición exitosa ni controles verificados.

## 2026-11-17 — 053: primer recorrido de lectura de estado de teclado

- **Objetivo:** extender contratos de Poll/GetDeviceState y conservación de errores.
- **Modificado:** services/com32, dinput_session/callback_probe, aot, replay.
  0x4168E0 thunk y 0x416460..0x4164F2, corte previsto 0x436F1D (69 funciones).
- **Implementado:** Poll25 y GetDeviceState9 con búfer nativo DWORD alineado,
  inicializado desde bytes guest y tamaño igual al formato aceptado. Copia de
  efectos nativos incluso en fallos, sin ceros artificiales ni punteros cruzados.
  Adquisición perdida sigue los branches fuente; presupuesto limita bucles.
- **En curso:** build, referencia nativa y replay. Puede alcanzar llamada real de
  estado, no prueba de mapeos/jugabilidad; datos derivados solo bajo out ignorado.
- **Límites:** teclado solamente; mouse/mandos pendientes, F3 67%, sin juego iniciado.

- **Resultado primer polling:** engine-keyboard-state-002 válido, 3/3 replays.
  Primer build rechazó JMP de cola 0x4168E0→0x416460; generador ahora permite
  solo JMP incondicional a inicio de otra función explícitamente seleccionada.
  Mantiene frame/pila; conditional externo/destino desconocido sigue rechazado.
  C x86/x64 y runtime coinciden en Poll=0x8007000C (no adquirido), seguido de
  Acquire=0x80070005. GetDeviceState no se alcanza en este entorno: se declara
  pendiente de contraste integrado, aunque el servicio exista. Primer harness
  exigía una llamada de estado que fuente omite; corregido según branch real,
  sin cambiar fuente ni resultados; native-differential-002 pasa.

## 2026-11-17 — 054: creación y formato del mouse del sistema

- **Objetivo:** continuar la inicialización después del primer recorrido de teclado.
- **Modificado:** runtime services/com32, host dinput_session, recomp aot y replay.
- **Implementado:** GUID_SysMouse fuente 0x47B1F8 (distinto de teclado), factory
  0x415FA0, constructor 0x416690 y enlace 0x4166E0. Formato 0x47B6EC de 11 objetos
  y 20 bytes resuelto desde memoria autenticada; conversión común sin sustituir
  por SDK. Registro COM conserva ambas interfaces vivas en identidades distintas.
- **En curso:** build 72 funciones, corte 0x436F2F antes de cooperación/adquisición
  del mouse; contraste contra SDK c_dfDIMouse2 y replay pendientes.
- **Límites:** no movimiento de mouse ni controles/jugabilidad comprobados. F3 67%.

- **Resultado mouse:** engine-mouse-format-001 válido, 3/3 replays. Formato
  fuente coincide exactamente con c_dfDIMouse2 C x86/x64 (11 objetos/20 bytes),
  HRESULT de creación/formato cero y cleanup [0,0,0]. Interfaces teclado/mouse
  simultáneas distintas; mouse-format-native-differential-001 pasa.

## 2026-11-17 — 055: primer recorrido de mouse y coordenadas

- **Objetivo:** completar preparación del mouse antes de enumerar mandos.
- **Modificado:** services, host lib/callback_probe, aot, replay. Funciones
  0x416770/0x416740 de coordenadas y acumulación, nombres inferidos.
- **Implementado:** GetCursorPos y ScreenToClient mediante POINT nativo separado,
  inicializado con datos guest y copiado campo por campo; HWND de ventana propia,
  retorno y error GetCursorPos conservados. No se mueve el cursor. Formato,
  cooperación, adquisición y polling reutilizan contratos tipados anteriores.
- **En curso:** build 74 funciones, corte 0x436F5E antes del bucle de mandos;
  replay y contraste nativo de POINT/errores pendientes.
- **Límites:** hardware/mapeo de controles no aceptados, F3 67%, sin juego iniciado.


## 2026-11-17 — 056: avisos de F3 por hitos aceptados

- **Solicitud:** retirar los avisos cada 30 minutos y avisar al alcanzar 11/15,
  12/15, 13/15, 14/15 y 15/15.
- **Modificado:** F3_CHECKPOINT.md y seguimiento existente de este chat, renombrado
  «Hitos de F3 de RBO Native». Su comprobación interna no implica avisos periódicos.
- **Creado:** F3_NOTIFICATION_STATE.json con base 10/15 y lista de hitos avisados,
  inicialmente vacía, para evitar notificaciones duplicadas.
- **Criterio:** consultar PROJECT_PROGRESS.json y la aceptación de subhitos;
  permanecer silencioso sin un hito nuevo. El seguimiento no implementa código.
- **Verificación:** estado JSON válido y checkpoint actualizado. Resultado de la
  configuración del seguimiento se comprueba mediante la herramienta de la app.
- **Límites:** no cambia el progreso de F3 (10/15), los criterios ni el límite de
  desarrollo confirmado de 80% semanal usado. No se descargan herramientas.


## 2026-11-17 — 057: enumeración de mandos y límite de callbacks

- **Objetivo:** continuar F3 con EnumDevices y traducción del callback 0x416190.
- **Modificado:** runtime memory/services/com32, host dinput_session/callback_probe,
  recomp aot/init_runner y replay. Tres funciones nuevas por responsabilidad.
- **Implementado:** enumera gamecontrollers conectados (clase4/flags1) con API
  nativa; contextos host y guest separados, estructura DIDEVICEINSTANCEA 580
  sin punteros copiada a región guest de solo lectura durante el callback.
  Restauración CPU/FPU, presupuesto/profundidad, errores y pánicos capturados;
  final de callback retira la región y punteros guardados ya no se pueden leer.
  CreateDevice solo permite GUID del sistema o descubiertos en esta sesión.
- **Verificado previo:** mouse-state-001 replay 3/3. No se concede prueba física.
- **En curso:** workspace, build 77 funciones/corte 0x41611D y referencia nativa.
- **Límites:** mandos físicos aún sin comprobar; F3 permanece 10/15.

- **Resultado enumeración:** engine-enum-001 válido; replay 3/3. Oráculo SDK
  i686/x64 enum-native-differential-001 coincide en HRESULT y lista vacía.
  Workspace enum-tests-002 pasa, incluidos fixtures nativos BOOL0/1, restauración
  de CPU/FPU y errores con retiro de memoria. Esto no sustituye callback fuente.

## 2026-11-17 — 058: callback fuente aislado y limpieza de mandos ausentes

- **Creado:** input_callback_runner.rs.txt, compare_input_callback.py;
  perfil diagnóstico input-callback con función fuente 0x416190 completa.
- **Modificado:** main/aot/build_initialization, services/com32 (GetProperty15).
  Fixtures propios controlan resultados de CreateDevice/GetProperty/Release,
  sin cambiar el backend productivo. Preparadas comparaciones de branches,
  GUID copiado, índice, propiedad, pila y registros; AF indefinido se registra.
- **AOT compuesto:** 0x4167D0/0x4167F0/0x416300/0x4703F4 para destruir objetos
  sin dispositivo y conservar liberaciones originales. Corte planeado 0x436FD3.
- **En curso:** contraste diferencial callback y tres enumeraciones compuestas.
- **Límites:** bind/EnumObjects de mando presente sigue pendiente. F3 10/15.

- **Resultado callback fuente:** input-callback-002/input-callback-differential-002
  378/378 casos CPU/pila/memoria/servicios; ordinal, propiedad, fallos y Release.
  Primer oráculo dejó dos palabras del frame inicial sin copiar y falló solo
  en pila; corregida inicialización idéntica, sin exclusión de bytes. Discrepancias
  de AF se conservan por último escritor lógico, sin enmascarar flags definidos.

## 2026-11-17 — 059: cierre del recorrido de entrada sin mandos conectados

- **Modificado:** aot y replay. 0x437010/0x437250/0x4373D0 traducen asignación
  de dispositivos y máscaras de botones, sin modificar defaults fuente.
- **En curso:** corte compuesto de 84 funciones hasta 0x439C52, después de retornar
  del inicializador de entrada. enum-all-001 pasa 3/3 con tres enumeraciones vacías,
  destructores y liberaciones. No se reemplaza la enumeración por una lista vacía.
- **Límites:** ruta de mando presente y EnumObjects aún pendientes; F3 10/15.

- **Resultado aislado:** input-callback-002/input-callback-differential-002:
  378/378 casos de selector ordinal/ID, fallo/éxito CreateDevice y GetProperty,
  GUID, contadores, cleanup, pila/registros/flags definidos. Primer informe
  solo difería en bytes de argumentos iniciales no usados que faltaban en el
  oráculo; corregida inicialización del frame, no fuente ni runtime.

## 2026-11-17 — 059: preparación de joysticks y callback de ejes

- **Modificado:** services/com32, dinput_session/callback_probe, aot y fixture de
  callback. EnumObjects4 usa DIDEVICEOBJECTINSTANCEA316 frente a INSTANCEA580;
  memoria temporal solo lectura, límites/reentrada/restauración y vida común.
- **Implementado:** GetProperty DIPROP_JOYSTICKID15, DIPROPRANGE4/DIPH_BYID con
  campos explícitos, GetDeviceStatus5. Destinos desconocidos fallan.
- **AOT:** 0x416870 (formato fuente DIJOYSTATE2), 0x416800 (callback de rango),
  0x416280 y 0x4165A0 (estado/GUID). Cuerpos solo en artefactos locales.
- **En curso:** callback de eje añadido al perfil aislado, nuevo contraste y
  composición. Sin mando conectado no se declara integración física validada.
- **Límites:** F3 67%, sin título. No herramientas descargadas.

- **Resultado:** callback-003/input-callback-differential-003 pasa 398/398,
  incluidos 20 casos de ejes con IDs/rangos y resultados positivos/negativos.
  engine-joystick-001 pasa build y replay 3/3 sin mandos conectados. No se afirma
  que se ejecutó el camino de dispositivo físico presente.
- **Reentrada/oráculo:** registros de callbacks de ventana y entrada incluyen
  secuencia común; replay de entrada mapea instancia temporal, ejecuta callback
  x86, compara retorno/pila y retira memoria antes de restaurar CPU. Así no se
  pierden efectos ni orden cuando hay servicios/callbacks anidados.


## 2026-11-17 — 060: aceptación de callbacks de preparación, F3 11/15

- **Evidencia:** 398/398 casos fuente de selección/ejes; frontera nativa de ambos
  tamaños, BOOL, errores/restauración y punteros temporales; SDK i686/x64,
  enum vacío; prefijo completo de entrada 3/3 hasta 0x439C52.
- **Verificación:** 50 tests Rust, 10 Python y formato correcto. Eliminadas dos
  ramas duplicadas del registro COM. La evidencia no declara mandos presentes,
  adquisición exitosa, GetDeviceState integrado ni callbacks futuros.
- **Aceptado:** I2 de F3_SERVICE_ACCEPTANCE; I3/I4/S2/S4 continúan abiertos.
  F3 11/15 (73%), global 31/100, jugabilidad 0%.
- **Modificado:** aceptación, fases, JSON, estado/checkpoint y registro de aviso
  F3_NOTIFICATION_STATE para no duplicar el hito comunicado en el chat.


## 2026-11-17 — 061: búsqueda fuente de miembros PAC

- **Objetivo:** avanzar S2 más allá de listar índices de contenedores.
- **Creado:** perfil resource-lookup y runner propio de metadatos; traduce
  0x423990/0x4235F0/0x423640/0x470950/0x4709E0, conservando rutas Windows,
  comparación original y case mapping ANSI de Windows (CharUpperA real).
- **Modificado:** services/host, memoria fija GlobalAlloc/GlobalFree con vida
  comprobada y retorno NULL al liberar, STD/CLD en generador y configuración.
- **En curso:** build y contraste de búsquedas/caso/rutas/duplicados/fallos;
  payload/precedencia y S2 completo aún pendientes. F3 11/15.

- **Límite actualizado:** detenerse con 25% disponible en cinco horas (75% usado),
  según instrucción del usuario; sustituye excepción nocturna. Límite semanal
  80% permanece. Lectura real consultada, sin guardar identificadores.

- **Resultado búsqueda:** resource-lookup-differential-001 27/27 casos contra
  instrucciones x86 y CharUpperA nativo, incluidas rutas, mayúsculas, duplicados
  y ausentes. XCHG AL/AH implementado solo entre registros; no se finge atomicidad
  de XCHG en memoria. Primer build rechazó instrucción no soportada; quedó explícito.

## 2026-11-17 — 062: resolución y lectura de recursos sueltos/PAC

- **Creado:** resource_read_runner.rs.txt, compare_resource_read.py y
  compare_real_resource_read.py; perfil resource-read con resolver 0x423AA0 y
  reader 0x423C60/0x422C00, wrappers y descriptores fuente.
- **Comprobado:** 13/13 fixtures de prioridad suelto, orden inverso de PAC,
  fallo al reabrir sin fallback, rangos/EOF y decodificación; reader x86 original
  confirma bytes/cantidad de lectura de miembros. Informes fallidos conservados.
- **Hallazgo conservado:** lectura parcial de miembro codificado aplica XOR desde
  índice cero hasta posición+leído, no desde el inicio de esta lectura. Puede
  alterar bytes fuera de lo recién leído, incluso en EOF. Modelo inicial suponía
  buffer relativo y clave sin +3; corregida referencia tras inspección y contraste
  x86, sin corregir este comportamiento del juego.
- **Datos reales:** resource-read-006/real-resource-read-001 resuelve índices
  completos CG (88)/ETC (60) y primeros 256 bytes de cuatro recursos de inicio,
  con hash idéntico a lectura independiente. OG solo lectura; no se ejecutó.
- **Cambios:** runtime/host, perfiles/main/build, fixtures y documentación.
  Añadida prueba de vida GlobalAlloc/Free/doble liberación; pase final pendiente.
- **Límites:** no decodificación de IMG/audio ni validación visual; sin nuevo
  avance hasta completar revisión de aceptación. No herramientas nuevas.

- **Aceptación S2:** 27/27 búsqueda, 13/13 lectura, cuatro recursos reales y
  PE101, dentro de límites indicados en F3_SERVICE_ACCEPTANCE. F3 12/15 (80%),
  proyecto 32/100, jugable 0%. No equivale a decodificar/dibujar assets.
- **Pase:** 51 Rust pasan y fmt aplicado. Pendientes I3/I4/S4. Aviso 12/15
  registrado para evitar duplicados del seguimiento.


## 2026-11-17 — 063: servicios de eventos y espera

- **Creado:** sync.rs, registro de HANDLE nativo completo con identidad guest
  propia 0x18000000, CreateEventA/SetEvent/WaitForSingle/Multiple y cierre.
- **Modificado:** services y NativeHost. Nombres ANSI copiados, security attrs
  no soportados fallan, espera conserva retorno/timeout/error reales. No se
  exponen punteros nativos; límites de handles y listas. Drop cierra referencias.
- **En curso:** pruebas de señalización, autoreset/manual, lista y error/cierre;
  no se concede S4 por implementar eventos sin contextos de hilos.
- **Límites:** sin CreateThread del juego ni sincronización del motor verificada.


## 2026-11-17 — 064: frontera experimental de contextos de hilos

- **Creado:** threads.rs, Process compartido con CPU/FPU/FS/pila por contexto y
  memoria/heap únicos. Ejecución cede después de bloque AOT o servicio; solicitudes
  host se completan fuera del bloqueo. No copia memoria del juego por hilo.
- **Modificado:** Machine con avance por slices y caso Yielded, driver nativo.
- **En curso:** prueba de dos contextos sobre hilos OS y datos compartidos.
- **Límites:** no está conectado a CreateThread del juego; granularidad por bloque
  no garantiza carreras/intercalado x86. Sin puntuación S4 ni arquitectura final
  de concurrencia adoptada. Worker real identificado en 0x417F20 (audio).

- **Contextos:** threads-tests-005 comprueba heap/datos únicos y CPU/FPU/FS/pilas
  distintas, más espera host fuera del lock para que otro contexto pueda señalar.
  No se transforma en una afirmación de carreras fieles ni worker de audio listo.

## 2026-11-17 — 065: hilos nativos para contextos AOT experimentales

- **Creado:** host/threads.rs: CreateThread real con Box/contexto propio, entrada
  Rust compilada, GetExitCodeThread/WaitForSingle/Close y resultado/error visible.
  Tokens 0x19000000; punteros nativos íntegros solo en host, pánicos detenidos.
- **En curso:** ejecución de contexto propio y retorno DWORD de 32 bits;
  rechazo visible de destino no traducido y vida de handles.
- **Límites:** componente experimental, no conectado al import del juego. Falta
  compartir host/eventos y completar worker real 0x417F20 antes de conceder S4.


## 2026-11-17 — 066: eventos compartidos entre hosts de hilos

- **Modificado:** sync.rs usa registro Arc/Mutex; Wait libera el lock antes de
  bloquear en Windows. NativeHost.experimental_thread_host comparte solo eventos;
  no comparte archivos/COM y no puede tratarse como host del worker real completo.
- **Prueba nueva:** CreateThread real ejecuta bloque AOT propio, decodifica import
  WaitForSingleObject, main conserva GetExitCodeThread=STILL_ACTIVE y señala
  evento; worker termina y devuelve WAIT_OBJECT_0, handles se cierran.
- **En curso:** pase completo y comprobación de errores/vida de referencias.
- **Límites:** S4 permanece pendiente hasta integración/cobertura del worker real.


## 2026-11-17 — 067: camino terminal del worker original de audio

- **Creado:** audio_thread_runner.rs.txt, perfil audio-thread de 0x417F20 completo
  y compare_audio_thread.py. Contexto/objeto de prueba propio; evento terminal
  tercero, datos/pila/TEB guest y servicios nativos compartidos.
- **Modificado:** Request ExitThread interpretado como terminación del contexto
  por el driver nativo; no se llama ExitThread de Windows atravesando frames Rust,
  por lo que se conservan destructores y cleanup. No se retorna al caller fuente.
- **Build:** audio-thread-001 ejecuta worker fuente en CreateThread real;
  termina con código1 y estado fuente2. Comparación x86 terminal en curso.
- **Límites:** no reproduce buffers/DirectSound, no ejecuta ramas de streaming ni
  conecta aún el import CreateThread del motor. S4 sigue pendiente.
- **Vida de eventos:** waits conservan referencias HANDLE duplicadas durante la
  espera para proteger almacenamiento host; cierre concurrente fuente durante
  espera no tiene contrato de compatibilidad aceptado.

- **Resultado final del tramo:** 58 Rust y 10 Python pasan, fmt aplicado.
  engine-integration-001/integration-differential-001: 3/3. Auditoría completa OG
  idéntica al inventario inicial. Audio-thread-differential-001 confirma estado2
  y exit1 por evento terminal; playback/streaming no probados. Documentación de
  contexto compartido añadida y checkpoint actualizado. F3 permanece 12/15.

- **Caso adicional de espera:** lista con handle repetido comparada directamente
  con WaitForMultipleObjects de Windows (WaitAny/WaitAll, retorno y error).
  duplicate-wait-tests-001 pasa, total 59 pruebas Rust. Formato reaplicado.

- **Separación de respuestas:** thread-frame-tests-001 confirma que una respuesta
  de servicio de un contexto no puede reanudar la pila de otro; sin efectos en
  el contexto rechazado. Total 60 pruebas Rust pasan. Formato actualizado.

- **Cierre por cuota:** se detiene implementación cerca del límite nuevo de
  cinco horas, reservando el margen final para registrar/verificar el estado.
  Próxima reanudación desde el checkpoint; F3 12/15, global 32/100, sin juego
  iniciado. Los avisos permanecen exclusivamente por nuevos hitos aceptados.


## 2026-11-17 — 068: archivos compartidos para hilos y nuevo límite

- **Límite:** reanudación autorizada hasta 95% usado/5% disponible de cinco horas;
  sustituye el límite 75%. Límite semanal 80% sigue vigente. Lectura real consultada.
- **Modificado:** NativeHost mantiene archivos de solo lectura en Arc/Mutex y el
  host experimental de hilo comparte handles/cursor; no reabre una copia aislada.
- **Prueba:** hilo OS consume primera mitad de archivo propio, main continúa desde
  el mismo cursor tras destruir host worker, cierre y bytes intactos comprobados.
- **Límites:** COM/streaming de audio y conexión al CreateThread del motor siguen
  pendientes; F3 conserva 12/15. No modifica OG ni descarga herramientas.


## 2026-11-17 — 069: lectura de configuración de controles

- **Modificado:** aot y replay, funciones 0x438D00/0x438A50/0x437860 por
  responsabilidad. Corte 0x438B24 después de leer encabezado/datos de controles,
  antes de aplicar o intentar guardar cambios. No escribe configuración de OG.
- **En curso:** build y comparación x86; no se declara aceptación de controles.

- **Resultado del tramo:** shared-file-tests-001 y resume-tests-001 pasan,
  total 61 Rust. engine-control-config-002/control-config-cases-001: 8/8
  (ausente, header/longitud inválidos, válido y sobrantes) con 324 bytes del
  buffer de controles contrastados contra x86. Archivos de prueba intactos.
  control-config-differential-001 también pasó 3/3 con copia OG solo lectura.
- **Correcciones del harness:** extensión de observación del buffer inicialmente
  introdujo indentación incorrecta en Python; corregida antes de ejecutar casos.
  No se modificaron instrucciones fuente para lograr coincidencias.
- **Límites:** aplicación y guardado de bindings no alcanzados. Estado de F3
  sigue 12/15; no se concede compatibilidad física ni jugabilidad.

- **Corrección de verificación:** revisión del recuento detectó que la prueba de
  archivo compartido se había colocado bajo cfg no-Windows y no se ejecutó.
  Los pases anteriores eran 60, no 61. Movida a módulo Windows de pruebas;
  se ejecuta un nuevo pase antes de declarar este contrato comprobado.

- **Pase corregido:** resume-tests-002 ejecuta explícitamente thread_file_tests
  y pasa 61 Rust. Diez Python pasan. Formato aplicado. F3 conserva 12/15.
- **Pausa por cuota:** última lectura 94% usado de cinco horas; se reserva el
  margen final para registrar el cierre sin exceder 95% autorizado. Semanal 73%.


## 2026-11-17 — 070: F5 prioriza versión jugable y evidencia posterior

- **Decisión del usuario:** jugabilidad antes de precisión del 100% en F5,
  controles/resolución/selector Base o Base+expansiones; después logs y vídeos con
  audio para comparar fidelidad. Se conserva meta final de lógica/bugs fieles.
- **Modificado:** PROJECT_PHASES.md, PROJECT_SPECIFICATION.md y JSON de progreso.
  F5 adelanta requisitos mínimos de F6/F7; documentadas dependencias, aceptación
  de ambos perfiles jugables y ausencia de doble puntuación. F8 concentra fidelidad.
- **Creado:** F5_PLAYABLE_VALIDATION.md con protocolo de sesiones y evidencia local.
- **Verificación:** revisión documental/JSON; no cambios de código ni pruebas del
  juego. Corregida cabecera antigua del plan (30%) para coincidir con JSON (32%).
- **Límites:** F3 12/15 y global 32/100 sin cambios; no captura o selector implementados.


## 2026-11-17 — 071: eliminación de tarea periódica y reanudación

- **Solicitud:** retirar el mensaje programado que seguía apareciendo y continuar F3.
- **Realizado:** automation_update delete confirmó eliminación de la tarea
  avance-de-rbo-native-cada-30-minutos. No se crea sustituta recurrente.
- **Modificado:** checkpoint y estado activo. Los avisos de hitos quedan dentro
  del desarrollo activo. Lectura de cuota real, límites 95% cinco horas/80% semanal.
- **Siguiente:** configuración generada debe permanecer en build local; OG sigue
  estrictamente de solo lectura. No se concede avance por esta configuración.


## 2026-11-17 — 072: destino local de KeyConfig separado de OG

- **Creado:** host/configuration.rs, backend tipado para los 328 bytes emitidos
  por writer fuente 0x4378E0, bajo raíz local explícita fuera de la instalación.
- **Protección:** destino fijo; reemplazo de entrada local antes de create_new,
  evitando escritura a través de enlaces existentes hacia la copia fuente.
- **Prueba:** fixture propia con hardlink entre config local y archivo fuente;
  guardado local no cambia origen, raíz original rechazada, tamaño/header acotados.
- **Límites:** componente aún no enlazado a WriteFile fuente; no se declara que el
  juego aplique/guarde controles. F3 mantiene 12/15. Pruebas solo en out ignorado.


## 2026-11-17 — 073: adaptador de llamadas de configuración local

- **Modificado:** services, NativeHost/callback_probe, ReadOnlyFiles y runner.
  CreateFileA WRITE/CREATE_ALWAYS solo permite KeyConfig.cdt; WriteFile copia
  como máximo 328 bytes y valida contador guest. Sin raíz local explícita falla.
- **Local:** handles de escritura F2 y lectura local F3 separados de archivos
  fuente F1. Lecturas posteriores prefieren config local, resto de recursos
  continúa en raíz original de solo lectura. Hilos comparten el adaptador.
- **Semántica acotada:** contenido escrito se acumula y confirma al cerrar;
  errores parciales/visibilidad antes de Close aún no tienen equivalencia Win32
  aceptada. No se concede fidelidad general de escritura.
- **Runner:** parámetro opcional --config-root existente y validado fuera de OG;
  sin parámetro conserva contrato anterior. En curso integración y pruebas.


## 2026-11-17 — 074: aplicación y guardado de bindings en raíz local

- **AOT:** ocho helpers de binding/guardado añadidos, 99 funciones; corte propuesto
  0x439C5F tras 0x438D00. Fuente 0x4234F0 usa share-write2 y RANDOM_ACCESS;
  decoder de apertura corregido según instrucciones, no según suposición previa.
- **Builder:** engine-config crea local-config dentro del artefacto ya validado
  bajo out y pasa --config-root. OG solo lectura; ningún archivo generado allí.
- **En curso:** build compuesto y validación de datos guardados/fallos.

- **Bindings:** engine-bindings-001 válido; binding-application-001 2/2 casos con
  aplicación fuente, guardado local 328 bytes idéntico a WriteFile y origen intacto.
  No se afirma equivalencia de fallos de disco ni controles físicos.

## 2026-11-17 — 075: semillas previas al inicio de audio

- **AOT:** 0x438890/0x45F540/0x45F590 añadidas, 102 funciones. Corte 0x4388B5
  tras preparar tres semillas; antes de crear audio/registrar PAC.
- **Host:** GetTickCount devuelve DWORD real de Windows, sin imponer cadencia.
  Observación de siete palabras del estado RNG para comparar efectos fuente.
- **En curso:** build y replays; conserva variación de reloj, sin determinismo supuesto.

- **Resultado semillas:** engine-audio-prefix-001/audio-prefix-differential-001
  pasa 3/3 replays con ticks Windows registrados, estado RNG contrastado.

## 2026-11-17 — 076: temporizador y tablas antes de DirectSound

- **AOT:** compuesto ampliado con doce funciones de temporización ya contrastadas
  y siete helpers de audio; 121 funciones. Corte antes de DirectSoundCreate,
  0x417199. No se reproduce audio ni se afirma interfaz creada.
- **Propósito:** comprobar composición del reloj/heap/tablas con inicio ya existente.
- **En curso:** generación y replays. F3 sigue 12/15; no puntos por funciones.

- **Cortes anteriores:** 0x417199 rechazado por no ser frontera CFG; cambiado a
  entrada 0x417190. Replay 3/3 con APIs QPC añadidas al oráculo.
- **Observación adicional:** hashes de tres tablas y timer añadidos; primer
  build diagnóstico falló por paréntesis en json!, corregido. Después apareció
  WM_SYNCPAINT0x88 nativo: se conserva frame para DefWindowProc y solo identidad
  opaca no mapeada en guest, sin inventar estructura de parámetros reservados.


## 2026-11-17 — 077: discrepancia de guardados OG; detener pruebas con la fuente

- **Auditoría nueva:** source-audit-config-002 detecta dos hashes cambiados contra
  baseline: DATA/SaveData/ArenaInfo.rv4 (2812 bytes), SystemData.v4 (92 bytes).
  Ambos mtime 2026-11-17 20:58:05 UTC (17:58:05 Santiago). Los demás archivos
  coinciden. Última auditoría igual conocida: 16:48:36 UTC.
- **Corrección:** intento config-001 falló porque el nombre ya existía; lectura
  posterior de ese informe antiguo no era auditoría nueva. No usarla para afirmar
  integridad actual. config-002 sí es nueva y muestra esta discrepancia.
- **Usuario:** indica que no ejecutó ni modificó el juego. Causa no establecida;
  no se atribuye a terceros ni se afirma que el asistente esté descartado.
- **Revisión:** no se observó proceso RBO activo; backend fuente abre solo lectura,
  adaptador de escritura permite únicamente KeyConfig.cdt en raíz local separada.
  Esto no permite identificar históricamente al escritor de los dos guardados.
- **Acciones:** detener pruebas con OG; no restaurar/sobrescribir originales ni
  actualizar baseline. Informe con metadatos en out/f3-init/source-save-incident-001.
- **Antes del hallazgo:** sound-tables-005 pasa 3/3 con hashes de tablas/timer;
  local-config-final-tests-001 pasa 64 Rust, diez Python. F3 sigue 12/15.


## 2026-11-17 — 078: aclaración del incidente de guardados

- El usuario aclara que abrió RBO_Ex3J.exe desde OG para comprobar idioma,
  llegó al menú y cerró sin jugar. Esto es consistente con cambios de guardados
  de Ex3 durante inicialización/menú; no se capturó al proceso escritor, por
  lo que la atribución es probable, no una prueba forense concluyente.
- Actualizado informe local; baseline original conservado sin modificaciones.
  No se restauraron archivos ni se ejecutó el original por parte del asistente.
- La carpeta de trabajo nueva indicada está vacía; el proyecto existente sigue
  en C:/Decompiler/Projects/RBO-Native. No se copió/movió ni borró contenido.


## 2026-11-17 — 079: DirectSoundCreate del sistema

- **Límite semanal actualizado:** continuar hasta 85% usado/15% disponible,
  conservando 95% usado de cinco horas. No se crea automatización.
- **Creado:** dsound_session.rs y oráculo C/Python para SDK i686/x64.
- **Implementado:** DirectSoundCreate default/no aggregation desde System32,
  identidad guest propia/vtable de datos, HRESULT y referencia nativa completa,
  Release y SetCooperativeLevel NORMAL para ventana propia. Sin buffers/playback.
- **AOT:** thunk 0x46FDC0 añadido; corte 0x41719E tras fábrica, 122 funciones.
  En curso build/replay y contraste nativo. No implica audio funcionando.

- **Corrección de ABI detectada antes de aceptar:** IAT fuente DSOUND ordinal11
  es DirectSoundCreate8, no DirectSoundCreate. Verificado export de System32 y
  SysWOW64 locales; oráculo C pasa a Create8/IDirectSound8. Runtime resuelve solo
  este ordinal conocido, conservando metadato original sin nombre. Primer build
  falló explícitamente como ordinal no implementado; no se declaró éxito.

- **Resultado fábrica:** sound-factory-native-002 C i686/x64 y AOT coinciden en
  HRESULT0 y cleanup0. sound-factory-differential-002 pasa 3/3.
- **Siguiente corte:** 0x4171C2 después de SetCooperativeLevel NORMAL; se verifica
  con ventana propia y SDK nativo. Sin crear/reproducir buffers todavía.


## 2026-11-17 — 080: búfer primario y retorno del subsistema de sonido

- **Creado/ampliado:** contrato DSBUFFERDESC x86 36 bytes a descriptor nativo
  x64 40 bytes, COM IDirectSoundBuffer/Release y registro de vidas separado.
  Limpieza libera buffers antes de DirectSound y después descarga DLL del sistema.
- **Validación previa:** rechaza descriptor no verificado, agregación, memoria
  inválida y destino de solo lectura antes de invocar API. Una prueba nueva de
  frontera; sound-primary-tests-002 suma 65 Rust correctos, fmt aplicado.
- **Evidencia:** sound-primary-native-001 y sound-return-native-001 coinciden con
  SDK C i686/x64 en Create8/SetCooperativeLevel/CreateSoundBuffer/Release.
  sound-primary-differential-001 y sound-return-differential-001 pasan 3/3.
- **AOT:** fuente 0x416F40 y 0x416A20 añadidas a grupo audio_initialization;
  esta última es un retorno sin efectos, se conserva. Corte 0x45CBCF comprobado.
  Manifiesto expone métodos DirectSound8 [2,3,6] y buffer [2].
- **Siguiente:** integrar limpieza de tablas de política 0x45C2D0 y volver al
  llamador 0x4388C0. En verificación; no se declara reproducción/streaming.
- **Estado:** F3 12/15, proyecto 32/100; sin título ni jugabilidad. Incidente de
  guardados aclarado por usuario (078), trabajo activo con OG solo lectura.


## 2026-11-17 — 081: política de audio y preparación de recursos

- **Comprobado:** engine-audio-policy-001 vuelve de initialize_audio_state;
  audio-policy-differential-001 pasa 3/3, incluidos 80.000 bytes de tablas de
  política inicialmente sucias, sentinelas/estado, tablas y temporizador previos.
  audio-policy-native-001 coincide con SDK i686/x64, sin reproducción.
- **Añadido en curso:** rangos de canales música/efectos y preparación de nueve
  descriptores de recursos desde el caller original; funciones agrupadas y
  nombres descriptivos, sin exportar cuerpos derivados fuera de out.
- No se otorgan puntos hasta cumplir los criterios de aceptación restantes.


## 2026-11-17 — 082: registro compuesto de los nueve PAC del juego base

- **AOT:** inicialización de slots 9/9, ámbitos/banderas de búsqueda, rangos de
  audio y registro/lector original de PAC, hasta 0x43898C (135 funciones).
- **Creado:** compare_archive_registration.py; contrasta nombres/slots/estado,
  cantidad y hash de todos los bytes de índices descifrados con lector
  independiente. archive-registration-native-002 pasa 9/9, 800 entradas.
- **Comparado:** resource-slots-differential-001, archive-registration-differential-001
  y -002 pasan 3/3; último incluye descriptores y registros de todos los slots.
  GlobalAlloc guest fijo se modela explícitamente en referencia, no como API host.
- **En curso:** limpiar slots de ejecución de scripts y contexto callback antes
  de consultar GetVersion de Update01Info.Fob. Esto aún no ejecuta scripts ni
  muestra título; aviso de versión original sigue fuera del corte.
- **Documentación:** próxima frontera identificada; sin puntos extra por índices.


## 2026-11-17 — 083: preparación del estado de scripts

- initialize_script_callback_context y clear_script_execution_slots añadidos;
  engine-script-state-001 llega a 0x438993. script-state-differential-001 3/3
  compara tabla completa de 50 slots, preservación de bytes no escritos y
  contexto callback. No ejecución de bytecode/GetVersion todavía.
- script-state-archives-native-001 confirma nuevamente 9/9 índices completos.
  Diez Python pasan; se actualizan checkpoint y estado vigente sin nuevos puntos.
- Auditoría source-audit-sound-003: ningún cambio contra config-002, incluidos
  los dos guardados del incidente previamente aclarado. Baseline no reemplazado.


## 2026-11-17 — 084: búsqueda inicial del módulo de scripts

- engine-script-lookup-003 (140 funciones) llega a open_named_resource desde
  nombre normalizado por CharUpperA nativo y búsqueda de módulos. Replay
  script-lookup-differential-003 3/3; índices reales 9/9 conservados.
- Primer intento rechazado por intervalo incompleto de función; segundo por
  parada no incluida en límites compilados. Se inspeccionó CFG completo, ajustó
  final a 0x424CAA y añadió wrapper 0x424210. No se ocultaron errores/fallbacks.
- En curso conexión del resolver ya contrastado con nueve archivos registrados
  para abrir Update01Info.Fob. Aún sin leer/interpretar el bytecode del módulo.


## 2026-11-17 — 085: resolver compuesto y cabecera FOB

- engine-script-resource-002 abre Update01Info.Fob del PAC Update01 mediante
  rutas/precedencia originales. Replay 3/3 e índices 9/9.
- Eliminado duplicado de release_array detectado por warnings de primer build;
  generador ahora rechaza bloques duplicados antes de escribir archivos.
  Referencia distingue GlobalFree guest fijo de replies de servicios host.
- engine-script-header-002 (153 funciones) lee cabecera FOB; replay 3/3 y
  contraste independiente da DWORD1 en ambos. Datos y cuerpos solo bajo out.
- Separadas instantáneas de subsistemas en función propia del runner para evitar
  expansión excesiva de macro JSON; primer header build falló por ese límite.
- Corrección preventiva del comparador: nuevos cortes comparan todos los flags,
  sin heredar exclusión AF de cortes anteriores. Informes guardados muestran
  flags brutos idénticos en los cortes previos de esta reanudación.
- En curso lectura de tablas/cuerpo FOB antes de su análisis/ejecución.


## 2026-11-17 — 086: tablas y cuerpo FOB; cierre por cuota semanal

- **Comprobado:** engine-script-tables-001 para en 0x424C06, 153 funciones.
  script-tables-differential-001 pasa 3/3, sin máscara de flags, con frame
  profundo de loader y hashes de todas las asignaciones vivas.
- **Ampliado:** compare_archive_registration verifica además las cinco lecturas
  de Update01Info.Fob del archivo reabierto: 4+36+4+4+70=118 bytes; cada seek,
  cantidad/contenido y límites de entrada coinciden. script-tables-native-001:
  nueve índices completos y cinco lecturas correctas. No interpretación aún.
- **Verificación final:** 65 Rust y diez Python pasan; fmt aplicado. El primer
  intento de comparación de tablas se hizo antes de finalizar compilación y no
  encontró ejecutable; tras esperar finalización la comparación pasa.
- **Detención solicitada:** lectura real 85% semanal usado/15% disponible;
  cinco horas 67% usado/33% disponible. Sin identificadores de cuenta guardados.
  No continuar implementación por encima del límite; checkpoint actualizado.
- **Próximo:** wrapper 0x4242A0 y parser 0x424D40, luego entrada de script y
  aceptación pendiente I3/I4/S4. F3 permanece 12/15 y proyecto 32/100.


## 2026-11-22 — 087: referencia DDHM-Recomp

- Añadida sección 17 a PC_STATIC_RECOMPILATION_RESEARCH.md con revisión fija
  c86e41a50b425860ae9c05141ca0fe401a62ed98 y seis fuentes primarias.
- Documentadas aplicaciones a launcher/datos separados, pruebas por frame y
  regresión visual/audio; diferenciada reconstrucción C++ de traducción AOT Rust.
- Inspeccionados límites de CRC visual y escáner de contenido; no se confunden
  resultados declarados con pruebas ejecutadas ni con garantías de fidelidad.
- Solo documentación: sin instalaciones, ejecución de terceros, cambios en OG,
  reanudación de F3 ni nuevos puntos de avance.


## 2026-11-22 — 088: visión de producto y reanudación autorizada

- Creado docs/PROJECT_VISION.md con decisiones aclaradas: 0.5 sección base,
  0.7 alfa/beta con todo el base accesible, 1.0 base/tres expansiones completos;
  jugabilidad fiel sin obligación de todos los glitches; idiomas/diálogos mínimos
  obligatorios, mods cosméticos deseables/aplazables, fuente original primero.
- Sincronizados especificación, ADR-0002/0003, README, fases, protocolo F5 y
  contrato FPU. Modos de pantalla explícitos; publicación solo con autorización
  posterior. F5 ya no exige expansiones; F6 redistribuye sus 12 puntos pendientes
  para incluir idiomas. Pesos globales sin cambios; no se atribuye avance.
- Corregida tabla total obsoleta 27 a 32 y especificación; se conservan históricos.
- Usuario autoriza continuar F3 hasta 2% semanal disponible (98% usado), tras
  informar lectura real 92% usado. Cinco horas mantiene reserva de 5%.
- Progreso permanece F3 12/15 y proyecto 32/100; siguiente implementación según
  checkpoint: cierre de recurso 0x4242A0 y análisis de módulo 0x424D40.


## 2026-11-22 — 089: registro del módulo y preparación de entrada

- Auditoría source-audit-resume-20261122-001: 183 archivos, sin cambios frente
  a auditoría sound-003. El asistente no ejecuta ni modifica la instalación OG.
- Corregida interpretación previa: 0x424D40 libera módulos/ejecuciones anteriores,
  no analiza bytecode. Añadidos cierre de recurso, liberación, búsqueda y limpieza
  de contexto, agrupados/comentados. engine-script-loaded-20261122-001 (157)
  retorna del loader; script-loaded-differential-20261122-001 pasa 3/3 con registro
  de módulos y tabla completa. El módulo se publica en el slot63 según fuente.
- Se amplía en curso hasta preparar llamada GetVersion: activación de contexto,
  búsqueda de entrada y frame de llamada, aún sin despachar bytecode.
- F3 sigue 12/15. No equivale a un título visible ni al cierre de I3/I4/S4.


## 2026-11-22 — 090: primeras instrucciones del script GetVersion

- engine-script-entry-20261122-001 prepara contexto, entrada y frame; replay 3/3.
  script-entry-native-20261122-001 contrasta índices 9/9, lecturas FOB completas,
  tabla de métodos, código/terminadores y registro de módulo contra archivo fuente.
- Compilado el intérprete FOB como Rust nativo; no es interpretación de x86.
  Dispatcher entra mediante tablas de saltos de datos hacia bloques compilados.
  script-dispatch-differential-20261122-001 y script-operand-differential-20261122-001
  pasan 3/3; primer operando entero leído por el caller original.
- Dispatch de pila requiere destinos de cola explícitos: 28 operaciones incluidas
  sin conceder aceptación a caminos no recorridos. Primeros builds rechazaron
  SETE y SETLE faltantes; se extendió AOT para SETE/SETLE/SETL/SETG manteniendo flags.
- condition-comparisons-differential-20261122-002 pasa 3584/3584 (siete fragmentos,
  combinaciones de flags/DF y preservación de registros). No implica toda la CPU.
- engine-script-stack-20261122-003 llega al primer operador de pila: replay 3/3,
  resultado entero3 y PC20 documentados como estado intermedio, no retorno GetVersion.
- En curso ramas relativas del script y retorno completo al caller. F3 12/15.


## 2026-11-22 — 091: retorno de script y acceso después de liberar

- Añadidos despacho de llamadas/retornos FOB y helpers de rama relativa; builds
  script-run-001/002 fallan ante rutas no traducidas y script-run-003 incorpora
  direcciones guest de caller/SP al diagnóstico, sin punteros host ni fallback.
- script-restore-differential-20261122-001 pasa 3/3 hasta 0x424CDF: intenta
  restaurar módulo0 tras liberar módulo63; retorno global ya vale2.
- La presentación de diagnóstico tiene guardas de renderer sin inicializar.
  Se compilan sus funciones, sin declarar un renderer funcional. script-run-004
  avanza hasta lectura de código ya liberado: 0x428AEC, asignación de 72 bytes.
  El runtime mantiene rechazo de accesos después de liberar; no se desactiva.
- Ampliado oráculo con observación opcional de lecturas de asignaciones liberadas.
  script-release-observation-20261122-001 reproduce el mismo acceso con x86 aislado
  y replies Win32 grabados. No es ejecución del EXE original ni modelado completo
  del asignador CRT: no se afirma comportamiento nativo exacto de memoria liberada.
- Se consulta corrección explícita: terminar contexto FOB destruido conservando
  resultado2. No implementada ni aceptada mientras la decisión esté pendiente.
- Objetivo default vuelve al corte diagnóstico verificado 0x424CDF, no a un
  retorno completo que aún falla. F3 12/15, sin título ni jugabilidad.
- Verificación: 65 Rust, diez Python y 3584 casos SETcc; enlaces de visión y
  sumas de progreso comprobados. Sin puntos por funciones/documentación/tests.

- Corte final engine-script-diagnostic-20261122-005 pasa 3/3 en referencia x86.


## 2026-11-22 — 092: corrección autorizada de vida FOB y cierre por cuota

- Usuario autoriza terminar ejecución al destruirse el contexto de script,
  conservando resultado2. Creado ADR-0004-fob-context-lifetime.md.
- Creado compatibility.rs; guard tipado en bloque AOT0x428D2C. Solo contexto0
  (estado destruido, no ID fijo) señala salida; vivos no cambian. Índice/estado/
  destino inválidos fallan. Contador separado de CPU; protecciones siguen activas.
- Manifiesto identifica FOB_CONTEXT_DESTROYED. Comparador requiere opción
  --approved-fob-context-fix que incorpora la diferencia deliberada a referencia;
  no se etiqueta el resultado como equivalencia literal. Modo original conservado.
- engine-script-lifetime-20261122-001: resultado2, un ajuste, cero módulos cargados;
  replay3/3. engine-script-return-20261122-002 llega a0x4389CF, replay3/3.
- Añadido getter de resultado; no se impone valor constante ni altera el chequeo.
- 68 Rust y diez Python pasan. Contexto vivo, destruido, preservación CPU/retorno y
  fallos de memoria tienen pruebas propias; jugabilidad aún pendiente de F5.
- Límite real alcanzado: 98% semanal usado/2% disponible, cinco horas38% usado.
  Desarrollo detenido; checkpoint/progreso/estado actualizados sin puntos nuevos.


## 2026-11-23 — 093: reanudación y fondos del título

- Cuota semanal reiniciada, lectura real inicial0%; límites anteriores vigentes.
  Auditoría resume-20261123-001: 183 archivos sin cambios contra resume-20261122-001.
- engine-audio-resources-20261123-001 retorna al caller0x439C6C; replay3/3 con
  corrección FOB explícita. No se ejecuta aviso/renderer por ese corte.
- Añadidas funciones de enumeración/existencia de fondos y límite CRT tipado en
  0x46FED7: solo formato de nombre title_bg%03d e índices1..100; cdecl/retorno/bytes
  y destino comprobados. No es implementación general de sprintf. Otros formatos fallan.
- engine-title-backgrounds-20261123-001 encuentra ocho fondos base. En verificación
  diferencial; primer intento de oráculo rechazó el servicio nuevo por rama mal
  ubicada del comparador, corregida sin cambiar código traducido.
- 70 Rust pasan, incluidos formato nativo100 índices, canarios y rechazos previos
  de formato/índice/destino/solapamiento. Sin progreso adicional concedido.


## 2026-11-23 — 094: omisión de aviso y estado persistente local

- title-backgrounds-differential-20261123-001 pasa3/3, ocho fondos base.
- Aplicada excepción de ADR-0002 para omitir aviso antiguo: límite cdecl tipado
  SkipLegacyNotice retorna aceptación sin DialogBox/callback/lectura del aviso.
  Manifiesto y comparador exigen identificación explícita de esta diferencia.
  engine-notice-skip-20261123-001 y replay3/3 llegan a0x439C97.
- Creado ranking.rs: TARanking.sav local y acotado, sin abrir OG para escritura.
  Búfer/commit al cierre, desvinculación de entrada local antes de create_new,
  handles F4 separados, lecturas/posición/tamaño/escritura y límites explícitos.
  Semántica transaccional local, no equivalencia general de visibilidad/sharing Win32.
- Apertura de escritura solo con ruta/ABI fuente exactos; KeyConfig mantiene
  límite328 y ranking permite transferencias hasta8MiB, archivo hasta128MiB.
- Pruebas de sparse/EOF/tamaño frente a archivo nativo propio, hardlink original
  intacto, compartir/cerrar/seek inválidos y whitelist. 73 Rust pasan.
- En curso conectar apertura/recreación de ranking al prefijo; por caso se prepara
  configuración local independiente en informes del comparador. F3 sigue12/15.


## 2026-11-23 — 095: ranking completo y trazas acotadas

- ranking-open-differential-20261123-002 pasa3/3. Primer informe0/3 difiere solo
  en AF indefinido tras AND0x423720; máscara limitada al corte0x430F24, antes de
  ADD ESP que define AF. Se preservan flags brutos y el informe inicial.
- Transferencias WriteFile mayores de4096 se serializan como longitud/SHA256 en
  trazas; el backend recibe y escribe todos los bytes. Oráculo calcula el mismo
  resumen desde memoria x86, sin omitir comprobación del contenido.
- Primer intento de ampliar escritor rechazó bloque chkstk duplicado: ya estaba
  seleccionado. Eliminado duplicado; no se desactiva comprobación de generación.
- Segundo intento alcanza presupuesto2M durante cifrado. El perfil engine-config
  pasa a límite8M explícito en manifiesto, sin cambiar otros perfiles ni lógica.
- Tamaño fuente observado: 58 registros con imagen auxiliar por registro;
  146.696.852 bytes esperados. Tope de archivo local sube de128 a160MiB para
  admitirlo; transferencias individuales siguen acotadas a8MiB.
- Flush explícito del estado local en cierre correcto del probe, con errores
  propagados; el original mantiene handle abierto tras iniciar. No se declara
  visibilidad externa/sharing Win32 idénticos durante escritura transaccional.
- En curso ejecución completa. F3 permanece12/15; no se ejecuta OG como proceso.


## 2026-11-23 — 096: creación completa de TARanking local

- engine-ranking-init-20261123-003 termina en0x439C9C con EAX1 y3.332.280
  instrucciones observadas, dentro del límite8M del perfil. Ranking local mide
  146.696.852 bytes, igual a fórmula fuente: 0x47EE60C+58*(0x12C000+20).
- ranking-init-differential-20261123-003 pasa3/3, incluidos RNG, BSS, registros,
  flags definidos y todos los payloads de escritura por longitud/hash cuando grandes.
- Creado verify_ranking_storage.py; ranking-storage-validation-20261123-003
  verifica756 escrituras contra archivo realmente persistido, no solo trazas.
  Combinado con replay x86 permite comprobar traducción y almacenamiento.
- Reporte de verificación permanece acotado (~630KiB); datos binarios generados
  permanecen solo bajoout. Archivo OG no se abre nunca para escribir.
- 73 Rust pasan tras flush y serialización. Se añade fixture opcional por caso
  para comprobar arranque con ranking local existente; en curso comparación caliente.
- No es prueba de jugabilidad ni de replays/guardados completos; F3 sigue12/15.


## 2026-11-23 — 097: ranking existente y preparación gráfica

- Ranking caliente replay3/3 y hashes de salida conservados; versión inválida
  replay3/3 recrea archivo con lógica fuente. No se declara validación de partidas.
- engine-graphics-preparation-20261123-001:240 funciones, corte0x40DAD5.
  Tres comparaciones coinciden en tablas, registros y efectos de preparación.
  Incluye lectura de opciones y cursor con restauración host al salir.
- Sin superficies ni cambios de modo de pantalla; F3 conserva12/15.

## 2026-11-23 — 098: aritmética de tablas gráficas de 80 bits

- Creado rbo-numeric-x87: helper de aritmética fija compilada, unsafe aislado,
  FNSAVE/FRSTOR preservan entorno x87 host. No ejecuta código fuente x86.
  Solo operandos finitos acotados y excepciones enmascaradas; otros casos fallan.
- Runtime mantiene forbid(unsafe_code); estados/registros guest explícitos.
  Añadidos FMUL float32, duplicación/descarte ST0, FSIN/FCOS/FPTAN acotados.
  No se convierte a f64; control PC/RC del guest se aplica en la operación.
- Creados graphics_fpu_contract.rs y graphics_fpu_reference.c independientes.
  12 modos PC/RC,360 ángulos,3 operaciones:12.960 valores más control/status
  coinciden byte a byte entre Rust y C x86/x64 (51.888 bytes cada fixture).
- engine-graphics-math-20261123-001 alcanza0x412F57,242 funciones.
  Primeros replays fallan solo por FPCW inicial no configurado y status de
  precisión omitido por Unicorn. Se conservan fallos; no se ocultan excepciones.
- Comparador inicializa CW037F, exige referencia C explícita para status de
  tablas, comprueba hashes completos contra ejecución fuente aislada e incorpora
  las dos escrituras fuente que fuerzan entradas cardinales a cero.
  graphics-math-differential-20261123-004 pasa3/3. No es prueba de renderizado.
- En curso siguiente corte de factory DirectDraw; F3 sigue12/15 sin nuevos hitos.
- Modificados workspace/lock/runtime/AOT/runner/comparador y documentación.
  Sin descargas, sin cambios a OG, sin publicación ni automatización.


## 2026-11-23 — 099: dispositivo gráfico y enumeración de modos

- Añadidos GetDeviceIdentifier (slot27) y EnumDisplayModes (slot8), ABI tipada,
  buffers sin punteros nativos expuestos, callbacks fuente0x4151B0, descriptor
  temporal124 bytes solo lectura y retiro incluso ante errores de callback.
- SDK i686/x64 confirma DDDEVICEIDENTIFIER2 tamaño1072, versión1024,GUID1048,
  WHQL1064. Consulta propia C verifica todos los1072 bytes contra APIx64; fuera
  del nombre/ruta de DLL los bytes también coinciden con APIx86. Windows informa
  nvldumdx.dll frente a nvldumd.dll; se conserva identidad real, no se falsifica.
- Factory, identificación y enumeración tienen replays3/3. Engine modes246
  funciones, corte0x413282;20 callbacks nativos,5 modos elegidos por código fuente.
- Nuevos tests de callback comprueban CPU/FPU restauradas, memoria temporal RO,
  retiro, presupuesto, retorno noBOOL y destino no traducido.77 Rust pasan,
  incluida preservación del entorno/stack x87 nativo con valores vivos.
- Creados compare_graphics_identifier.py, compare_graphics_modes.py y fixtures
  C de SDK. Primer contraste de modos coincide en x64 pero falla en x86;
  repetición diagnóstica manual posterior coincide completa. Se conserva fallo,
  se guardan payloads de siguientes informes; no se concede equivalencia general.
- En curso configuración local de ventana y servicios de geometría/cooperación.
  F3 mantiene12/15; no superficies/render/audio/jugabilidad verificados.


## 2026-11-23 — 100: preparación de ventana sin cambio exclusivo de monitor

- Backend de configuración admite SystemConfig.cnf local explícito, nombres
  fijos/rutas comprobadas y máximo4096 bytes. Sin archivo local conserva fallback
  de lectura anterior; no importa/modifica guardados de OG.
- Constructor -WindowedProbe crea fixture propia de76 bytes: versión2, defaults
  fuente y primera palabra0. El código original sigue sus ramas hasta DDSCL_NORMAL8.
  No se parchea memoria ni se convierte a éxito un fallo de DirectDraw.
- Añadidos contratos SetRect/AdjustWindowRect/GetDesktopWindow/GetWindowRect,
  GWL_STYLE escalar, MoveWindow y métricas0/1. HWNDs son identidades propias;
  solo puede cambiar geometría/estilo de la ventana creada por la prueba.
  Notificaciones STYLECHANGING/CHANGED se reenvían a DefWindowProc con frame
  nativo y referencias guest opacas no desreferenciables, como las de creación.
- SetCooperativeLevel normal devuelveHRESULT nativo; exclusivo queda rechazado
  explícitamente antes de efectos, sin cambiar resolución del monitor.
- engine-graphics-windowed-20261123-001 llega0x41333D; replay3/3 con fixture
  local explícita, dos ajustes aprobados y referencia FPU C. Diez Python pasan.
- Resuelto diagnóstico de enumeración: x86 ofrece60 modos en primer arranque
  (20x32bpp,20x16bpp,20x8bpp); x64 ofrece20x32bpp. No eran bytes corruptos.
  Se conservan listas completas y fallos anteriores. Informe native003 verifica
  todos los bytes/orden x64 y todos los modos de profundidad común contra x86;
  registra40 modos adicionales emulados por x86. No se inventan en hostx64.
- Próximo: retorno de contexto gráfico y preparación Direct3D7/superficies.
  F3 sigue12/15 y proyecto32/100; no juego/título/audio reproducidos.


## 2026-11-23 — 101: límite real de Direct3D7x64 y adaptación de plataforma

- QueryInterface IID_IDirect3D7 devuelve80004002 en estehostx64. Su replay3/3
  anterior verificaba el fallo, no un objeto operativo. No se afirma lo contrario.
- Nuevo ensayo SDKpropio confirmaDD7+QI+EnumDevices en x86(3 dispositivos),
  y QI fallido en x64. D3D9 creaHAL+Clear en ventanaoculta en ambas arquitecturas.
  Descriptor7:236 bytes,GUIDoffset196,renderdepth116; caps9:304 bytes verificados.
- ADR-0005 registra sustitución experimental de plataforma dentro del alcance
  aprobado: fachada acotada sobreD3D9 real solo ante E_NOINTERFACE específico.
  No procesoauxiliarx86, códigooriginal ni éxito fingido de métodos ausentes.
- Creados d3d_callbacks.rs y d3d9_adapter.rs; objetos/punteros/librerías se poseen
  hasta limpieza; strings/descriptor se mapean temporalmenteRO. Cuatro argumentos,
  CPU/FPU/pila restaurados, errores/pánico retenidos, rollback de mapas propios.
- Adaptador anuncia soloHAL/TnL,32bpp verificados y dimensionesmáximas/GUID de
  clase. Campos no verificados quedan sin capacidades anunciadas. EnumeraunHAL.
  Diagnóstico conservaHRESULT nativo fallido y marcaadaptador; manifiestoexplicita
  D3D7_ENUMERATION_ON_D3D9. Device/surface/render aún no cubiertos por fachada.
- engine-d3d-devices-004 y d3d-selection-001 pasan3/3; fuente seleccionaíndice0,
  hardware1 y resultado1. verify_d3d9_projection.py contrasta236bytes selectores
  conSDK9 independiente, creación/Clear reales.79 Rust pasan,10Python anteriores.
- Primeros intentos001/002 fallaron en compilación(CRc prestado, Write noSerialize),
  003 alcanzó errorfuente414B00 sin fallback. Errores conservados, código corregido.
- Creadas fixturesSDK de consultaD3D7,dispositivoD3D9 y superficieDD7. Primaria
  con/sin3DDEVICE se crea en x86/x64 bajoDDSCL_NORMAL; sin cambios del monitor.
- En cursoCreateSurface/descriptor/Release tipados y corte posterior a creación.
  F3 conserva12/15; la adaptación no significa título/render/jugabilidad.


## 2026-11-23 — 102: superficie principal y contratos de píxel

- Añadidos CreateSurface, GetSurfaceDesc, Release y SetColorKey(DDCKEY_SRCBLT)
  sobre objetos DirectDraw7 reales. Vtable49 slots, namespace propio, vida de
  superficies antes de liberar padre/DLL. Métodos ausentes siguen rechazados.
- Marshaling DDSURFACEDESC2:124↔136 bytes, lpSurface necesariamenteNULL;
  destino y descriptor comprobados antes de efectos. Prueba de agregación,
  puntero extranjero y destino inválido añadida a runtime.
- engine-primary-surface-001 crea objeto nativo. Primer replay difiere soloAF
  indefinido deXOR0x41370A; se conservan flags crudos, se documenta lector siguiente
  y se excluye soloAF en ese corte. Replay002 pasa3/3; no se cambia CPU fuente.
- engine-primary-descriptor-001 alcanza0x41379D con color-key y consulta correctos;
  replay3/3. SDKx86/x64 confirma creación, color-key y los124 bytes completos del
  descriptor. No hayBlt/Lock/presentación ni título dibujado.
- Se amplía SHR8 para compilar rutina de máscaras:16.384 casos propios contra
  hardware pasan en resultado y flags definidos. AF/OF/CF indefinidos se conservan
  como datos crudos, fuera de comparación solo donde lo prescribe la arquitectura.
- En curso retorno completo de preparación primaria y clasificación de formato.
  La rama16bpp de máscaras aún no se declara validada por arrancar en escritorio32.
- Archivos: com32/services/machine/AOT/runner/comparador, draw_surfaces.rs,
  verify_primary_surface.py, fixtures SDK, byte_shift_contract.rs y referencia C.
  F3 conserva12/15; no se contabilizan funciones o tests como hitos.


## 2026-11-23 — 103: búfer de dibujo y recorte de ventana

- Preparación primaria completa y clasificación 32bpp regresan al caller 40DBC6;
  replay 3/3 sin máscara de flags. Rama 16bpp compilada, sin afirmar validación.
- Llenado negro solo offscreen: FX100 guest comprobado completamente y FX128
  host/offset Fill104 verificados con SDK. Otras operaciones Blt se rechazan.
- engine-render-buffer-001 llega a 40DBDD, búfer 640x480 y resultado1; replay3/3.
  verify_render_buffer.py compara descriptor completo con SDK x86/x64; referencia
  independiente lee 307.200 píxeles RGB negros por arquitectura y libera recursos.
- CreateClipper/SetHWnd/SetClipper/Release mantienen identidades propias y ventana
  propia. Superficies se liberan antes de referencias de clipper y padre.
- engine-window-clipper-001:259 funciones,40DC30, replay3/3 y SDK x86/x64 correctos.
  No renderizado ni título, sonido o jugabilidad; F3 sigue12/15.
- 80 Rust/10 Python pasan; SHR8 adicional16.384 casos y tablas x8712.960 valores.
  Auditoría graphics-20261123-001:183 originales sin cambios frente a inicio de sesión.
  No se ejecutó EXE original ni hubo descargas/publicación/automatización.
- README/checkpoint/estado/progreso/aceptación/hilos actualizados. Se normalizó
  UTF8 de secciones documentales que habían quedado en codificación mezclada.
  Próximo: formatos Z y dispositivo, composición y contexto compartido del worker.


## 2026-11-23 — 104: cierre reproducible por límite de cinco horas

- Build final engine-window-clipper-final-20261123-001 fija fuentes formateadas y
  manifiesto actual; verificación nativa correcta en40DC30. Sin cambio de lógica.
- Validación de sintaxis de seis harnesses y UTF8 de documentación correcta.
  80 pruebas Rust/10 Python y auditoría íntegra quedan registradas en103.
- Lectura real:95% de cinco horas usado(5% disponible),15% semanal usado.
  Se detiene desarrollo según límite confirmado. No nuevos puntos: F3 12/15.
- Estado/checkpoint/progreso actualizados; pendientes I3/I4/S4 y no título/juego.


## 2026-11-23 — 105: reserva autorizada de1% y verificación de formatoD16

- Usuario amplía límite de cinco horas a99% usado; checkpoint preparado antes
  de agotamiento. Lectura inicial98% usado/2% disponible, semanal15% usado.
- Referencia SDK D3D9 comprueba CheckDeviceFormat(D16,DEPTHSTENCIL,SURFACE)
  y CheckDepthStencilMatch(X8R8G8B8,D16) en x86/x64: ambosHRESULT0.
  Informe propio en out/f3-init/d3d9-depth-feasibility-20261123-001.
- Es preparación de la próxima frontera; runtime aún no implementa EnumZBufferFormats.
  No se modifica lógica traducida ni se anuncian capacidades nuevas al juego.
- Checkpoint/progreso actualizados; F3 mantiene12/15 y no hay título/jugabilidad.

- Cierre105 confirmado:99% de cinco horas usado/1% disponible; semanal15% usado.
  Desarrollo detenido y checkpoint guardado; sin nuevos puntos de F3.


## 2026-11-23 — 106: reanudación y enumeración de profundidad D16

- Usuario autoriza reanudar F3; cuota real inicial3% cinco horas usado/16% semanal.
  Se mantiene reserva1% de cinco horas y2% semanal. No automatización.
- Servicios tipados EnumZBufferFormats/slot6 y callback fuente40EE00 agregados.
  El adaptadorD3D9 comprueba CheckDeviceFormat y CheckDepthStencilMatch para
  D16; solo anuncia32 bytes DDPIXELFORMAT si ambos admiten el formato. GUID
  distinto del HAL anunciado se rechaza; errores nativos inesperados se conservan.
- Callback temporalRO, stdcall8, retornoBOOL, límites/nesting y restauración
  CPU/flags/FPU/limpieza incluso si falla; errores y colisión cubiertos por tests.
  RutaD3D7 nativa conserva su enumeración real cuando esa interfaz está disponible.
- AOT añade grupos por responsabilidad para callback40EE00 y selección40DEE0.
  Build engine-depth-formats-20261123-002:261 funciones, corte40DC84, probe correcto.
  Primer intento001 falló por tamaño de catálogo desactualizado; corregido sin
  omitir funciones. Se conserva registro del fallo.
- SDKx86/x64 confirma los32 bytes del formato, soporte/compatibilidad y creación
  real de superficieD16 640x480 en referencia propia. Runtime solo enumera:
  no crea aún superficieZ ni dispositivo3D. verify_depth_formats.py pasa ambas.
- Archivos: com32/services/AOT/runner/comparador/callback_probe/ddraw_session,
  d3d9_adapter.rs, nuevo d3d_depth.rs; fixtureD3D9 y verify_depth_formats.py.
  F3 mantiene12/15; validación diferencial del nuevo corte en curso.


## 2026-11-23 — 107: superficieZ DirectDraw y conexión al búfer

- Replay de formatosZ pasa3/3; callback40EE00 y selección40DEE0 producen tabla
  y selección fuente. No equivalencia de capacidadesD3D7/9 ni nuevo puntoF3.
- Referencia propia ddraw_depth_reference.c verifica creación/adjuntar/GetDesc
  de superficieD16 640x480 en SDKx86/x64; DLLSystem32/ventana propia ocultada.
- Puente tipado AddAttachedSurface valida identidades propias distintas,
  render3D/profundidad y dimensiones iguales; Windows conserva referencia de
  adjunto, separada de referencias de creación. Descriptor solicitado preservado.
- AOT compila40ECA0 por grupo superficies y40DE10 por inicialización. Primer
  corte intentado40DE3A no era inicio de bloque; generador lo rechazó sin ejecutar.
  Se usa entrada40DE10: engine-depth-surface-20261123-002,263 funciones, correcto.
  SuperficieZ real creada/adjuntadaHRESULT0; flagsfuente2. Replay pasa3/3 sin
  ampliar máscara de flags. Todavía antes de CreateDevice.
- 82 pruebasRust/10Python pasan. Auditoría source-audit-depth-20261123-001:
 183 archivos/2.869.708.558 bytes, hashes iguales al cierre gráfico anterior.
- Archivos: com32/services/callback_probe/ddraw_session/draw_surfaces/AOT/runner,
  comparador, fixture SDK; docscheckpoint/progreso/ADR y registro.
  Próximo: dispositivo nativoD3D9 para fachada y preservar rutaD3D7 cuando existe.


## 2026-11-23 — 108: creación real de dispositivoD3D9

- FachadaCreateDevice crea unHAL de64bits real en ventana propia, destino
  X8R8G8B8 640x480. GetRenderTarget/GetDesc nativos confirman los32 bytes
  del destino. Se conserva asociación explícita al búferDirectDraw del caller;
  transferencia/presentación de píxeles y superficieZ del dispositivo9 pendientes.
- GUID/dimensiones/tipo de superficie validados; punteros nativos solo en registro.
  RutaD3D7 nativa separada conservaCreateDevice cuando disponible. Release propio,
  limpieza de dispositivos antes de superficies/raíces/módulos. Rc de adaptador
  evita sostener préstamo de Session duranteCreateDevice reentrante.
- Nueva vtableDevice7/métodoRelease y destinos desconocidos fallan. Manifiesto/
  referencias guest enlazan identidades propias; diagnóstico informa backend y
  descriptor nativo. No se concede éxito a métodos todavía no implementados.
- engine-d3d-device-20261123-001 alcanza40DCBA,263 funciones, HRESULT0/result1.
  Replay3/3; verify_d3d_device.py compara descriptor completo conSDKx86/x64,
  comprueba slots16/38/12 y parámetros de presentación mediante cabeceras SDK.
- Archivos: d3d_devices.rs nuevo, d3d9_adapter/ddraw_session/callback_probe,
  com32/services/AOT/runner/comparador, fixtureD3D9/verify_d3d_device.py.
  Prueba de guardas de dimensiones yABI añadida; ejecución de suite pendiente.
- F3 conserva12/15. Próximo: EnumTextureFormats/40EFD0 y elección40DF50,
  estados iniciales, composición y contexto delworker. No juego/título dibujado.


## 2026-11-23 — 109: formatos de texturaRGB y selección fuente

- EnumTextureFormats verifica seis candidatos RGB/ARGB enHALD3D9 real mediante
  CheckDeviceFormat; solo enumera los admitidos. No formatos indexados/FourCC.
  RutaDevice7 nativa conservaSDKslot4. Callback40EFD0 usa32 bytesRO temporales,
  decisiónBOOL/cancelación y restauración del mismo puente de formatos.
- engine-texture-formats-20261123-002:266 funciones,40DCCB. Seis formatos en este
  equipo; callbackcalcula anchos por canal y selección40DF50 elige índice4.
  Replay3/3, flags crudos iguales/sin nueva máscara. SDKx86/x64 confirma los32
  bytes de cada formato y los44 bytes de cada registrofuente; crea/consulta seis
  texturas8x8. Runtime todavía no crea/carga/dibuja texturasD3D9.
- Primer intento001 encontró rama fuente16bpp: solicitud de juego16 aunque el
  escritorio/primaria sea32. No se fuerza a32 ni se omite rama: se detuvo antes
  del siguientehelper no traducido414460, luego se separó el corte verificable.
- Archivos: com32/services/callback_probe/ddraw_session/d3d_depth/d3d9_adapter,
  AOT/runner/comparador; d3d9_texture_reference.c y verify_texture_formats.py.
  Preparación de siguiente paso: GetCaps dispositivo yCMPSD para compararGUIDs
  antes de crear superficies temporales de conversión. Validación en curso.
  F3 sigue12/15, sin título/jugabilidad.


## 2026-11-23 — 110: comparaciónGUID y adaptación de texturaD3D9

- CMPSD/REPE añadido aCPU/AOT para comparacionesGUID fuente: DF0/1, ceroECX,
  parada por diferencia, memoria comprobada y presupuesto por iteración.
  Referenciahardware propia pasa648 casos/10.368bytes, todos los flags definidos
  incluidosAF y efectosESI/EDI/ECX. Test de fallo tras iteración completada añadido.
- GetCaps Device7 devuelve proyección conservadora ya declarada o consultaSDK7
  real cuando disponible. AOT añade414460/40E540/40E290 por responsabilidad.
- engine-conversion-probes-001 compila pero encuentraE_NOINTERFACE con salida
  noNULL enCreateSurface texture. Diagnóstico imprime HRESULT/caps/formato, sin
  reinterpretar puntero fallido como interfaz guest. No build aceptado.
- Referenciaindependiente ddraw_texture_reference.c confirma limitación local:
  x86 crea texturaA1R5G5B5 256x256 con/sinmanage; x64 falla80004002 en ambos.
  No se cambia formato fuente ni se quita rama16 solicitada por el motor.
- Nuevo draw_textures.rs crea recursoTexture9 real, consulta formato/dimensiones,
  mantiene identidadpropia y descriptorDDS explícito sin pitch/puntero no obtenido.
  Solo contratoRGB/un nivel/managed y límites comprobados; Release/limpieza antes
  de dispositivo. Lock/upload/dibujo no implementados. ADR-0005 ampliado.
- Archivos: machine/AOT/com32/services/device/callback_probe/ddraw_session,
  draw_surfaces/draw_textures/runner, cmps_contract.rs/cmps_reference.c yfixtureDD.
  Build002 y validación de nuevo corte en curso; F3 sigue12/15.


## 2026-11-23 — 111: pruebas de conversión16bpp y recursos reales

- engine-conversion-probes-20261123-002:269 funciones,40DD8F. Crea texturas9
  A1R5G5B5 yA4R4G4B4 reales256x256; GetDesc alimenta la rutina fuente4147F0
  de máscaras. Fuente libera ambas referencias conresultado0 y limpia slot2.
  Replay3/3 pasa: incluye las tablas completas de máscaras normales/alfa.
- SDKx86/x64 compara los32 bytes completos de los descriptoresTexture9 nativos,
  formatos y256x256; ambas creaciones/liberaciones delruntime se observan.
  La proyecciónDDS omite pitch/ptr sinLock y sigue declarada como adaptación.
- Guardas de descriptor comprueban tamaño, flags, caps, dimensiones, formato,
  ausencia de lpSurface/pitch/etapa/reservados; nuevo test de entradas inválidas.
- Suite previa84Rust/10Python pasa; nuevo test de descriptor pendiente del cierre.
  CMPSD648 casos pasa; evidencia independienteDDx86/x64 conserva fallo de64bits.
- ManifiestoCOM actualizado para reflejar slots realmente implementados, incluyendo
  distinción de textura propia frente a superficieDirectDraw. No más alcance.
- Archivos: draw_textures.rs, fixturetexturas9/verificador/AOT ydocs.
  F3 sigue12/15: faltan estados/transformaciones/viewport, composición yworker.


## 2026-11-23 — 112: matrices iniciales yviewport

- SetTransform/SetViewport tipados con valores propios, memoria/rangos/finito
  comprobados antes deAPI. WORLD7=1 se convierte aWORLD9=256; VIEW/PROJECTION
  mantienen2/3. No se hace conversión ciega de enumeraciones entre versiones.
- Setters nativos leen de vuelta64/24 bytes y fallan si no coinciden. SDKx86/x64
  independiente verifica slots44/45/47/48, matrices yviewport iniciales completos.
- engine-transform-viewport-20261123-001:271 funciones,40DDB8, replay3/3; sin
  nueva máscara de flags. Datos de máscaras16bpp/texturas/dispositivo anteriores
  forman parte del mismo recorrido. Fuente no inicia dibujo ni título.
- 86 pruebasRust y10Python pasan; CMPSD648 casos hardware, referencias gráficos
  y replays documentados. Nuevo test de punteros/selectores/NaN/rangoZ pasa.
- Archivos: com32/services/callback_probe/ddraw_session/d3d_devices/AOT/runner,
  comparador, d3d9_state_reference.c/verify_graphics_state.py y documentación.
- Se prepara build final con fuentes formateadas y checkpoint de continuación.
  F3 conserva12/15. Próximo:40F410/411380 y estados DX7/9 con lectura real, luego
  profundidad9, aceptación de fallos/vida/composición y conexión delworker.


## 2026-11-23 — 113: checkpoint reproducible de preparación gráfica

- engine-transform-viewport-final-20261123-001 fija fuentes formateadas y pasa
  su probe nativo en40DDB8, viewport640x480. No cambio de lógica desde replay3/3.
- Auditoría source-audit-viewport-20261123-001:183 archivos/2.869.708.558bytes;
  hashes sin cambios frente al cierregráfico de esta misma fecha. Se conserva
  distinción frente a los dos guardados históricos cambiados por uso del usuario.
- SintaxisPython yUTF8 documental comprobados;86Rust/10Python pasan. Referencias
  y cuerpos derivados se conservan ignorados bajoout/. Sin descargas/publicación.
- Documentación de aceptación/integración/checkpoint/progreso actualizada. F3
 12/15, proyecto32/100, jugabilidad0%. No hito nuevo ni aviso automático.
- Lectura de checkpoint34% cincohoras usado/21% semanal usado: no se alcanzó
  el límite1% disponible. Valores históricos; consultar cuota antes de continuar.
- Inspección siguiente:40F410/411380/411360/411250; matrices/viewport ya admitidos.
  Microsoft documenta BOTHSRCALPHA obsoleto y su sustitución porSRCALPHA y
  INVSRCALPHA en dos llamadas: https://learn.microsoft.com/en-us/windows/win32/direct3d9/d3dblend
  No se ha implementado ese mapeo niTEXTUREPERSPECTIVE/samplers todavía; no
  traducir selectores a9 por número. Mantener backend real y fallos visibles.


## 2026-11-23 — 114: continuidad yprofundidad nativa del dispositivo

- Reanudación autorizada; cuota inicial36% cincohoras usado/21% semanal usado.
  Se mantienen reservas1% cincohoras y2% semanal, sin automatización.
- Se conecta adjuntoZDirectDraw al dispositivo9: formato retenido por valor al
  adjuntar con éxito, comprobaciónD16/compatibilidad antes de crear y petición
  AutoDepthStencil. Sin adjuntofuente no se creaZ9; otros formatos fallan.
- GetDepthStencilSurface/GetDesc comprueban descriptor nativo completo deD16
  y640x480. Diagnóstico separado de referenciaDirectDraw; no se infiere éxito
  de testZ/dibujo por la existencia del recurso. Validación en curso.
- Archivos: draw_surfaces/d3d9_adapter/d3d_devices/ddraw_session/callback_probe,
  runner yADR-0005. F3 conserva12/15; estados/composición/worker pendientes.


## 2026-11-23 — 115: reinicio de estado gráfico inicial

- Profundidad9 real confirmada: GetDepthStencilSurface/GetDesc coincide en sus32
  bytes conSDKx86/x64; referencia independiente limpiaTARGET/Z sin error.
  Archivo de referencia/verificadorD3D9 ampliados. No dibujo/testZ de juego.
- Fuente411380/411360/411250/410F50/410FD0 ejecuta reinicio de contadores,
  stencilFALSE y texturaNULL. Solo estos contratos están implementados para
  SetRenderState/SetTexture; otros estados/etapas/objetos se rechazan.
- StencilAPI9slot57+readback58 y texturaAPI9slot65+readback64 comprobados con
  SDKx86/x64; ruta7 usa20/35. Ningún préstamoSession cruza llamadas nativas.
- engine-render-reset-20261123-001:277 funciones,40F427, replay3/3; estado fuente
  completo capturado. Los seis setters (matrices/viewport/stencil/textura) y sus
  readbacks pasan referenciaSDKx86/x64. F3 conserva12/15.
- Guardas nuevas rechazan stencilTRUE/otros estados y etapas/texturas noNULL.
  87Rust/10Python pasan. Build final formateado en preparación.
- Archivos: com32/services/callback_probe/ddraw_session/d3d_devices/AOT/runner,
  comparador, d3d9_state_reference.c/verify_graphics_state.py ydocumentación.
- Próximo: estadolegacy4 TEXTUREPERSPECTIVE en40F43C, mezcla ysamplers; no
  asociar enums7/9 solo por número. Continúan pendientesI3/I4/S4, sin título.


## 2026-11-23 — 116: checkpoint del reinicio de estado

- Build final engine-render-reset-final-20261123-001 verificado en40F427;
  manifiesto fija fuentes formateadas. Mismo corte ysemántica que replay3/3.
- Auditoría source-audit-render-reset-20261123-001:183 archivos, hashes iguales
  frente a source-audit-viewport-20261123-001. No ejecución ni cambios enOG.
- 87Rust/10Python pasan; sintaxis de los tres harnesses modificados correcta.
  Sin nuevo hito: F3 mantiene12/15 yno hay título/juego dibujado.
- Checkpoint/estado/aceptación/progreso actualizados; siguienteRS4perspectiva,
  luego mezcla ysamplers. No habilitar estados no comprobados ni éxito vacío.


## 2026-11-23 — 117: estados gráficos pendientes (en validación)

- Continuación autorizada hasta completarF3, con reservas de cuota vigentes.
  Lectura inicial43% cincohoras usado/22% semanal. No nuevos puntos.
- PruebaGPU propia d3d9_perspective_reference.c dibuja triánguloRHWvariable:
  resultado(8,22) coincide conperspectiva frente a(24,16)afín enSDKx86/x64.
  No assets/código original, noPresent ni captura del juego. SoporteHAL comprobado.
- Nuevo contrato puro graphics.rs valida valores y define mapeos explícitos:
  perspectiva1, BOTHSRCALPHA->SRC/DEST separados, ADDRESS->samplerU/V,
  filtros legacy->samplers9 y COLOR/ALPHA6estados. Lo desconocido falla.
- d3d_states.rs ejecuta APIs reales yreadback de cada estado; no hay enumcast
  general. Perspectiva es semántica fija9 comprobada, no llamada9 ficticia.
- Archivos: graphics/lib/services/com32, d3d_states/ddraw_session/callback_probe,
  AOT/runner/comparador, fixtureGPU yADR-0005. Nuevo corte40DDE9 en preparación.
  F3 mantiene12/15; prueba integrada/estadosSDK todavía pendiente.


## 2026-11-23 — 118: estados gráficos contrastados yretorno en preparación

- Corte40DDE9 completa40F410 conresultado1; replay3/3. La referenciaSDKx86/x64
  verifica setters/readbacks de estados revisados, mezclaalfa ysamplers, incluyendo
  operaciones compuestas. Perspectiva verificada aparte con texel nativoRHWvariable.
- No se cambian selectores/valores fuente ni se simulan métodos desconocidos.
  El generador mantiene la sustitución de plataforma declarada porADR-0005.
- Siguiente40E5E0 crea textura final enslot0x897. Se añade función agrupada y
  snapshot pararetorno gráfico0x439D13; build/aceptación todavía en curso.
- Archivos: AOT/runner/comparador yfixturesSDK/verificador deestados ampliados.
  F3 mantiene12/15; composición/fallos/recursos/hilos continúan pendientes.


## 2026-11-23 — 119: retorno gráfico y diagnóstico de fallos

- Retorno gráfico40DAB0 alcanza439D10 conresultado1; replay3/3, textura final
  creada. Intento de corte439D13 fue rechazado por no ser inicio de bloque;
  se conserva diagnóstico yse usa dirección real de retorno439D10.
- Resolver de errores414B00 traducido por grupo:179 casos comparados conx86.
  Primer informe128/179 falló solo porAF indefinido en caminosXOR/TEST; segundo
 179/179 rastrea escritores de flags por instrucción, conserva flags crudos yno
  omite bits definidos. Textos derivados solo bajoout/, no distribuidos.
- Modo aislado --probe-graphics-errors no ejecutaAPIs ni arranque del juego.
- Instrumentación deRelease registra referencias devueltas yvaciado de recursos
  en orden: texturas,dispositivos,superficies,clipper,raíces/módulos.
- Nuevo diagnóstico explícito --probe-graphics-fault permite fallos controlados
  en seis operaciones comprobadas. No se activa mediante entorno/configuración;
  reporta punto/número de inyecciones, separado del funcionamiento nativo normal.
  Sirve para validar callers/limpieza, no medir una avería real delhardware.
- Archivos: callback_probe/ddraw_session/d3d_devices/draw_textures/d3d9_adapter,
  nuevo graphics_fault.rs, AOT/runner/comparador/verify_graphics_errors.py.
  Pruebas integradas de fallo en curso; F3 conserva12/15.


## 2026-11-23 — 120: fallos controlados y referenciasCOM observables

- Build engine-graphics-faults-20261123-001 incluye errorresolver ydiagnóstico
  opt-in. Arranque normal retorna1; Release registra0 para textura/dispositivo,
  tres superficies,clipper,adaptador9 yDirectDraw7. Sin referencias propias diferidas.
- Caso render-buffer inyectaOOM antes deefecto: callerfuente retorna0, informa
  error conrutina AOT414B00 ylibera referencias previas (todasRelease0).
  Replay3/3 incluye hashes de ambosbuffers deerror, registros/pila/flags/servicios.
- Otros cinco puntos de fallo (primaria,Z,device,matriz,viewport) en validación;
  no se presentan como fallos reales deWindows/hardware. Probes están marcados
  mediantegraphics_platform.probe_fault ysolo se activan por opción explícita.
- No título/jugabilidad; hasta completar comprobacionesI3 sigue pendiente.


## 2026-11-23 — 121: aislamiento del contexto residente (en validación)

- Process.advance/complete antes dejabanCPU delworker instalada al desbloquear,
  de modo que el futuro callbackUI podía observar sus registros/pila/FPU/FS.
- Nuevo with_context guarda/restauraCPU residente ycapturaCPU delworker después
  delcorte, incluso error/pánico. Memoria/allocator/presupuesto compartidos se
  conservan; no se sostienen locks durante APIs/esperas nativas.
- Archivos: runtime/threads.rs yADR-0003; pruebas específicas en preparación.
  No se presenta como integración delworker real ni concedeS4.


## 2026-11-23 — 122: aceptación de dispositivos mínimos I3

- Comprobaciones completas: normal3/3, seis fallos controlados18/18, HRESULT
 179/179; SDKx86/x64 formatos/dispositivo/texturas/D16/37estados. Release propio0
  ennormal/fallos, input[0,0,0] ysonido[0]. Auditoría183originales intacta.
- Se aceptaI3 enel alcance mínimo documentado (ventana/host/copiaidentificada),
  sin simular compatibilidad completa ni puntuar funciones/tests. F3 **13/15**,
  proyecto **33/100**, jugabilidad0. I4/S4 pendientes. Aviso13/15 registrado.
- Dos pruebas deCPUresidente confirman aislamiento alceder/error/pánico y al
  completarservicios, sin rollback dememoria. 90Rust/10Python pasan. Primer
  intento de suite falló porDebug requerido porunwrap_err enfixture; se corrigió
  eltest, no se amplió API deproducción. No aceptaciónS4 por esos tests.
- Archivos: aceptación/progreso/fases/estado/checkpoint/avisos ythreads.rs.
  Siguiente: integración deworker real ycomposición antes del arranquevisual.


## 2026-11-23 — 123: propietario común deCPU/memoria (en validación)

- Nuevo SharedMachine comparteMachine entreSession yProcess sin ejecutarbytes
  originales. Serializa cadaacceso, espera a otrohilo yrechaza recursión local
  antes debloquear; extraerMachine exige propiedad única.
- Session sustituye solo elcontenedorCPU, manteniendoobjetosUI/COM en su hilo.
  Process conserva/restauraCPU residente como121. No se comparte Rc deventanas
  niCOM conthreads. API deProcess permite usar el mismo propietario deSession.
- Archivos: shared.rs/lib/threads/callback_probe/ddraw_session yADR-0003.
  Prueba de vida/recursión añadida; regresiónUI/COM en curso. No aceptaciónS4.


## 2026-11-23 — 124: ventana nativa e hilo fuente enun mismo propietario

- SharedMachine permite compartirVM entreSession yProcess conCPUresidente
  preservada. Guardas no cruzanAPIs; acceso recursivo falla, otrohilo espera.
  92Rust pasan, incluidosdos tests devida/contención ylos deCPUresidente.
  Primer intentocompiló runtime pero detectó dosfixtures deIME/input sinmigrar;
  se adaptaronfixtures. Buildnuevo conservaarranque gráfico279/280funciones.
- Nuevo probe_window_procedure_shared permite VMcompartida sin exigir extracción
  prematura. El API anterior conserva extracción única para sus callers.
- Modo diagnóstico --probe-window-audio-terminal: hiloAOT original417F20 en
  CreateThread real,3eventos,40callbacks deventana conhandlerRust propio, señal
  deparada, estado2/ExitThread1, callbackposterior observa2. CPUprincipal/FPU/FS
  intactos yhandles cerrados; SharedMachineextraíble después dejoin ydropProcess.
- Prueba shared-window-audio-terminal-001 pasa; regresión de arranque normal
  shared-machine-graphics-differential-001 pasa3/3. No reproducción deaudio,
  constructorfuente418080/streaming/COMaudio compartido ni aceptaciónS4.
- Archivos: callback_probe, shared/lib/threads,fixturesIME/input, AOT/runner,
  mapas locales delworker ydocumentación. Se refuerza cierre deldiagnóstico
  intentando stop/join/close incluso si falla lacreación deventana/callback.
- F3 sigue13/15; I4/S4 pendientes. No título/jugabilidad ni archivosOG modificados.


## 2026-11-23 — 125: fronteraCreateThread desde instrucciones fuente (en validación)

- Se añade petición tipadaCreateAotThread para destino417F20, stackdefault,
  seguridadNULL ycreación inmediata. Argumentoobjeto legible eIDout escribible
  comprobados antes deefectos; otrasvariantes fallan. Noejecución dex86 original.
- DriverSession creaProcess desdeel mismoSharedMachine, contexto/pila/TEB propios
  yNativeHost declonación limitada (eventos/archivos/configuración, noCOMaudio).
- Diagnóstico --probe-source-audio-create entra encola fuente4182D6 ydetiene
  en418351 después deCreateThread4182E9 ypublicación delhandle. Usa clase/eventos
  propios, hilo417F20 terminal ycallbacks nativos conhandlerRust. Constructor
  completo/buffers/streaming/errores/cierre fuente todavía pendientes deS4.
- Archivos: services/callback_probe ythread_creation_probe.rs, AOT/runner.
  Builder/ABI/rutina fuente envalidación; F3 sigue13/15, no título/sonido jugable.


## 2026-11-23 — 126: ABI deCreateThread yprerrequisitos deaudio

- source-thread-create-differential-001 pasa: argumentos originales6,stdcall24,
  registros/flags definidos,IDout yhandlepublicado; hilo1/estado2 y40callbacks
  compartenVM sin cambiarCPUresidente. Clase/eventos propios, no constructorcompleto.
- Nuevo test rechaza seguridad/stack/flags/destino/contexto/IDout noadmitidos.
 93Rust pasan. Fuente418080 completa traducida, pero solo colaCreateThread está
  validada; no se da por cubiertos buffers/codec/streaming por compilarla.
- Referencia dsound_stream_reference.c verifica secundariaPCM estéreo44100/16bit,
 58800bytes,flagsfuente101E8,QueryNotify,Lock/Unlock,volumenmínimo,Play/Stop yevento
  STOP. SDKx86/x64 pasa, todosHRESULT0,Wait0 yRelease0. Muestra propia silenciosa,
  sin usar músicadeljuego ni afirmar fidelidad dereproducción.
- Se añade diagnóstico de repetición opt-in1..50 traswarmup, conteos dehandles/
  GDI/USER delmismo proceso antes/después. Prueba de vida prolongada enpreparación.
- Archivos: thread_creation_probe/callback_probe/services/AOT/runner,
  verify_source_thread_creation.py ydsound_stream_reference.c. F3 sigue13/15.


## 2026-11-23 — 127: precisión deentrada delhilo yprueba devida

- Prueba repetida50ciclos traswarmup,2000callbacks: handles/GDI/USER iguales
  antes/después [114,0,1]. Cada ciclo usaVMnueva; no prueba reutilización de los
 16slots delmismoProcess ni streaming. No se conceden puntos por estostests.
- Nueva referencia thread_fp_reference.c sinCRTstartup mide12PC/RC padre en
  x86/x64, con/sinDLLsplataformaSystem32. HijoCW027F/MXCSR1F80 en48observaciones,
  padre conservaCW solicitado. Se guardan informes independientes001/002.
- Se corrige Process.create_context: usabaFNINIT037F/PC64; ahora inicializa
  Win32CW027F/PC53. No cambiaCWmain ni hereda su redondeo. Test específico añadido.
  Esto importa para futurocodec/audio, aunquecamino terminal no utilizaFPU.
- CreateThread comprueba además campos deestado/handle delobjeto fuente
  escribibles antes deefectos; test rechaza parámetro enmemoriaRO.
- Archivos: threads/services/runner, fixtures/thread_fp_reference.c yADR-0003.
  F3 mantiene13/15; validación final delcambioFP encurso, no reproducción deljuego.


## 2026-11-23 — 128: revisión decierre y pánico decallback

- Revisión deSharedMachine detecta que unpánicoAOT enUI podía envenenarMutex
  antes de restaurarCallbackFrame. Se captura dentro dedrive conguarda todavía
  viva fuera delunwind; end_callback conserva restauraciónCPU/FPU existente.
- Nuevo test deventana nativa conpánico comprueba CPUrestaurada ylock utilizable.
  No se oculta elerror ni se continúaejecución deljuego trasfallo. Envalidación.
- Archivos: callback_probe.rs. Se conservan límite1% ycheckpoint preparado;
  última lectura97% cincohoras usado/31%semanal. F3sigue13/15, I4/S4pendientes.


## 2026-11-23 — 129: detención con1% disponible ycheckpoint

- Lectura real99% cincohoras usado/1%disponible,31% semanal usado/69%disponible.
  Se detiene desarrollo porreserva confirmada; no se declaraF3completa.
- 95Rust/10Python pasan. Captura depánico deUI validada conventana real;
  CPU/FPU restauradas yMutex no envenenado. SourceCreateThread final yregresión
  gráfica3/3 correctos, controlCW027F validado porreferenciaSDK. Auditoría183
  originales sin cambios frente alhitoI3. No juego/título ni reproducción nativa.
- Checkpoint/progreso/estado actualizados: F3 **13/15**, proyecto33/100,
  jugabilidad0; I4/S4 pendientes. Build final281funciones439D10 en cierre.
  No más implementación después delumbral. No notificación13/15 duplicada.


## 2026-11-23 — 130: nuevas instrucciones de continuidad

- Usuario autoriza continuar hasta completarF3; nuevas reservas:5% cincohoras y
 10% semanal disponible. Se suprimen informes de porcentajes deuso deCodex.
- Lectura real permite reanudar. Política guardada enprogreso/checkpoint sin
  identificadores decuenta. No cambian los criterios ni puntos: F3 13/15.


## 2026-11-23 — 131: frontera de buffers PCM secundarios

- Se añade audio.rs para validar WAVEFORMATEX PCM y límites de tamaño antes de
  llamar al sistema. services.rs decodifica el descriptor x86 de 36 bytes del
  constructor 418080; sólo flags observados 0x101E8, sin agregación.
- dsound_session.rs crea un descriptor nativo con copia propia alineada del
  formato; consulta DSBCAPS antes de publicar la identidad comprobada. Se
  conserva el camino primario y callback_probe enruta la nueva petición.
- Validación en curso: formatos inconsistentes, memoria y creación real silenciosa.
  No se implementan aún streaming, codecs ni notificaciones. F3 sigue 13/15.


## 2026-11-23 — 132: consultas y cierre de hilos desde el motor

- services.rs valida la salida de GetExitCodeThread y conserva limpieza stdcall8.
  callback_probe y threads enrutan consultas, espera individual y CloseHandle
  hacia handles propios de hilo, separados de eventos y archivos.
- Buffers PCM: 97 pruebas Rust pasan y la comprobación explícita con dispositivo
  de audio local crea 58800 bytes, valida DSBCAPS y libera hijo/padre con cero
  referencias. No reproduce audio ni prueba aún constructor completo.
- Próxima validación: cola fuente de cierre y regresión del arranque. F3 13/15.


## 2026-11-23 — 133: cola fuente de consulta y cierre del worker

- aot.rs registra 418490; diagnóstico entra sólo en 4184D2 tras señalar y
  esperar el worker real. Reconstruye su frame de prueba, ejecuta consultas y
  cierre fuente, comprueba handle cero y restaura CPU residente con CallbackFrame.
- thread_creation_probe/init_runner exponen resultados de esa cola; el oráculo
  verify_source_thread_creation.py la compara con x86 aislado. No se afirma
  ejecutar Buffer.Stop ni las notificaciones/constructor completo. En validación.


## 2026-11-23 — 134: notificaciones de DirectSound con eventos retenidos

- com32/services/aot registran QueryInterface de Notify, SetNotificationPositions,
  Release, Stop y GetStatus con layouts guest32 y destinos comprobados.
- dsound_session convierte posiciones al ABI nativo y duplica eventos propios
  bajo lock; mantiene esas referencias hasta reemplazar notificaciones o liberar
  buffer/Notify. La liberación de un handle guest no invalida el callback nativo.
- sync/lib/callback_probe conectan esta frontera; sólo 1..3 posiciones revisadas.
  Validación en curso. No se conceden puntos ni soporte de streaming.


## 2026-11-23 — 135: pruebas de memoria y notificación STOP real

- Se añaden contratos de memoria/ABI para QueryInterface, notificaciones y
  GetExitCodeThread. GUID nativo se copia a almacenamiento alineado.
- La prueba de audio local configura STOP, cierra el evento guest, reproduce
  sólo PCM propio silencioso desde llamadas SDK de fixture y espera la señal
  mediante otro duplicado. Valida Stop/GetStatus y Release. Esto no implementa
  Lock/Unlock/Play del juego. Oráculo de creación y cola de cierre pasa.
- Archivos: services.rs y dsound_session.rs; comprobaciones nuevas en curso.

- Primera prueba de Play devolvió DSERR_PRIOLEVELNEEDED: la fixture no había
  establecido cooperación. Se añade ventana propia y llamada real con nivel
  normal usado por el arranque. No se cambia ni oculta el HRESULT del runtime.


## 2026-11-23 — 136: diagnóstico de Stop fuente con buffer silencioso propio

- Nueva opción --probe-source-audio-stop prepara PCM propio silenciado y sólo
  notificación STOP. Ejecuta 418490 completo: Stop nativo despierta 417F20, la
  fuente consulta ExitCode, cierra y borra el handle. Registra señalización y
  referencias liberadas. No usa original como proceso ni assets de audio.
- Archivos: dsound_session/thread_creation_probe/callback_probe/init_runner.
  Fixture no sustituye constructor 418080, refill 417C50 ni eventos de mitades;
  no se acepta aún S4/I4. Pruebas de notificación y memoria anteriores pasan.


## 2026-11-23 — 137: estado vigente de la continuación

- PROJECT_PROGRESS, F3_CHECKPOINT y F3_INITIALIZATION_STATUS actualizados para
  distinguir desarrollo activo de las detenciones históricas. F3 permanece 13/15.
- 98 pruebas Rust pasan y la prueba explícita STOP silencioso pasa, conservando
  el error previo de fixture en su informe. Build de Stop completo en curso.


## 2026-11-23 — 138: parada completa observada y oráculo

- Diagnóstico Stop pasa: worker fuente sale con 1/estado2, un Stop y un Close,
  handle cero, 40 callbacks y CPU residente intacta; Release [0,0,0].
- Se registra la secuencia real de ExitCode (STILL_ACTIVE hasta salida), se
  corrige el alcance del informe y la repetición para usar el modo seleccionado.
- Nuevo verify_source_audio_stop.py reproduce las respuestas observadas en x86
  aislado y compara registros, flags definidos, pila, llamadas y memoria.
  Validación del oráculo en curso; fuente de audio propia, no streaming del juego.


## 2026-11-23 — 139: mensaje de carácter durante verificación nativa

- La compilación engine-source-stop-002 terminó, pero su verificación rechazó
  WM_CHAR 0102 recibido por la ventana. El fallo queda conservado en su log.
- callback_probe trata WM_KEY/CHAR/SYS/DEAD 0100..0107 como bits escalares
  comprobados de 32 bits, sin traducir LPARAM a HWND por coincidencia numérica.
  Se añade prueba de signo, igualdad con HWND y rechazo de valores demasiado
  grandes. No supone controles jugables ni suprime mensajes del usuario.


## 2026-11-23 — 140: investigación de recursos tras ciclos de audio

- Build source-stop-003 verificado; oráculos de creación/cola y Stop completo
  pasan, incluyendo secuencia real de ExitCode, registros, flags y pila.
- Stress de 50 ciclos conserva GDI/USER pero handles pasan 191→193; el ensayo
  falla correctamente y no se declara ausencia de fugas. Se añaden muestras
  por ciclo al diagnóstico y al fixture C independiente para aislar la causa.
- Archivos: init_runner y dsound_stream_reference.c. No cambia aceptación F3.


## 2026-11-23 — 141: contrato de Lock/Unlock sin punteros nativos guest

- audio/memory/services/com32/callback_probe incorporan sombra temporal de PCM
  en memoria comprobada, outputs separados y copia propia antes de Unlock.
  El guest no recibe punteros del dispositivo. Sólo banderas observadas y
  tamaño máximo de 2 MiB. Implementación nativa y validación aún en curso.
- El fixture C SDK independiente también presenta variación de handles entre
  ciclos (175..193), sin crecimiento lineal. Esto impide atribuir por sí solo
  el delta previo a una fuga nuestra; se conserva el ensayo fallido y no se
  declara resuelto ni se cambian umbrales para aprobarlo. F3 mantiene 13/15.


## 2026-11-23 — 142: copia nativa de spans Lock/Unlock

- dsound_session retiene los spans nativos, publica sólo direcciones de una
  sombra guest comprobada y exige que Unlock coincida con el Lock propio.
  Copia PCM al buffer antes de Unlock; invalida la sombra al completarse.
- Rechaza locks simultáneos, rangos sin verificar y Release mientras Lock esté
  activo. Limpieza final devuelve spans antes de soltar interfaces. Pruebas
  nativas de spans normales y envueltos pendientes; todavía no COM de worker.


## 2026-11-23 — 143: verificación de spans PCM y memoria temporal

- Prueba nativa explícita cubre Lock contiguo (58800 bytes) y envuelto
  (800+800), escribe patrón propio y verifica bytes contra otro Lock SDK.
  Comprueba rechazo de Unlock incorrecto/doble, Release bloqueado e invalidación
  de la sombra tras Unlock. Nunca se reproduce el patrón; luego se borra a cero.
- services.rs prueba outputs solapados/RO, banderas, longitudes y copias propias;
  memory prueba alcance y vida de la sombra. Resultados nuevos en validación.


## 2026-11-23 — 144: dependencias del constructor de audio fuente

- Se registran refill 417C50, cierre de eventos 417B80, Play 418380, volumen
  4183F0 y seek/longitud de recurso; son nombres descriptivos por dirección.
- Puentes SetCurrentPosition/SetVolume/Play con métodos y argumentos revisados,
  sólo secundarios y loop observado. Se preparará fixture PCM propia para
  ejecutar 418080 completo; registrar una función no valida sus ramas.
- Lock contiguo/envuelto y sus bytes nativos pasan, sin punteros nativos guest.


## 2026-11-23 — 145: fixture del constructor PCM completo

- Nuevo stream_constructor_probe.rs y opción --probe-source-audio-constructor
  preparan lector enlazado y PCM silencioso propio en out. Ejecutan 418080,
  comprueban sus dos fills de 29400 bytes, después Play/Stop fuente y cierre
  de eventos 417B80. No se invoca el EXE original ni se usa audio del juego.
- Se comprueban estado final, pila/CPU y referencias; cleanup explícito antes
  de extraer VM. Todavía no valida refill continuo del worker ni PAC/fin de pista.
- Compilación y diagnóstico pendientes; F3 se mantiene 13/15.


## 2026-11-23 — 146: constructor PCM fuente ejecutado

- engine-audio-constructor-002 verifica el arranque normal y el nuevo diagnóstico:
  418080 retorna1, dos Lock/Unlock, 58800 bytes leídos, una creación/Stop/Close,
  estado2 y Release [0,0,0], CPU restaurada. 101 pruebas Rust pasan.
- Se incorporan snapshots previos a restaurar CPU y respuestas de APIs del
  constructor para compararlo con x86 aislado. Las mitades sólo se llenan en
  el hilo principal; sigue pendiente streaming continuo en worker y sus errores.


## 2026-11-23 — 147: oráculo del constructor y fills iniciales

- Nuevo verify_source_audio_constructor.py compara 418080 x86 aislado con
  respuestas nativas observadas: descriptor PCM, GUID, eventos/posiciones,
  Lock/Unlock y bytes, ReadFile, CreateThread, volumen, registros, flags, pila
  y estructuras completas. No es referencia independiente de Windows.
- Native snapshot añade registros y datos previos a restaurar el callback.
  Compilación del snapshot y primera comparación en curso.


## 2026-11-23 — 148: constructor contrastado y estado de continuidad

- El oráculo del constructor pasa todos sus criterios, incluido PCM leído y
  estructuras completas. Checkpoint/progreso identifican próximo trabajo de
  COM compartido/refill continuo; F3 permanece 13/15.
- Se documentan límites de sombra PCM y el ensayo de handles fallido, junto con
  la variación observada en la referencia SDK. No se concede estabilidad global.


## 2026-11-23 — 149: recursos de buffer compartidos con el worker

- Buffer nativo pasa a Arc/Mutex con propiedad de DLL y eventos duplicados;
  ThreadAudioHost recibe sólo el buffer ya publicado en su contexto y la VM.
  No recibe ventana, gráficos ni creación/liberación de interfaces.
- Operaciones de buffer se serializan y mantienen el objeto vivo durante APIs.
  Release rechaza referencias activas de worker. La DLL permanece cargada hasta
  el último dueño; se elimina la necesidad de transmitir Rc/RefCell entre hilos.
- sync/lib/callback_probe/dsound_session adaptados; refactor en validación.
  No se afirma todavía refill continuo ni se conceden puntos.


## 2026-11-23 — 150: diagnóstico de streaming fuente hasta EOF

- Nueva opción --probe-source-audio-streaming espera notificaciones reales de
  ambas mitades y relleno por el worker 417F20/417C50 hasta agotar PCM propio.
  Exige pares Lock/Unlock, fin de pista y Stop/cierre. Tiempo máximo comprobado
  de cuatro segundos; errores del hilo se propagan. No hay PCM del juego ni PAC.
- SharedAudio pasa 101 Rust y el ensayo local de PCM/STOP tras refactor.
  Nuevo modo continuo en compilación/validación, todavía sin punto S4.


## 2026-11-23 — 151: reutilización de contextos al terminar el hilo

- Process reserva slots libres de stack/TEB y NativeThreads los retira al
  terminar la entrada nativa, incluidos fallos de creación/ejecución. El cierre
  de un handle no libera memoria de un hilo todavía vivo. Se conservan límites
  de 16 simultáneos y tokens distintos; desaparece el límite de 16 históricos.
- Prueba de 50 workers consecutivos en una VM comprueba memoria de vuelta al
  nivel inicial y stack/TEB antiguos inaccesibles. Validación en curso.
- Streaming fuente anterior pasa hasta EOF: 9 pares Lock/Unlock, estado2 y
  Release [0,0,0]. Todavía no se concede S4 ni I4.


## 2026-11-23 — 152: presupuesto y propiedad del contexto antes de crear hilo

- Se retira el contexto reservado si el presupuesto de handles/identidades
  impide crear la entrada. El driver prepara el host antes de reservar stack,
  evitando dejar un slot ocupado cuando falla la preparación del buffer.
- La prueba local comprueba acceso real al buffer desde otro hilo y que Release
  no lo destruya mientras exista el lease. DLL y eventos siguen retenidos.
- 50 workers consecutivos en la misma VM pasan con memoria estable; próxima
  verificación integra estas correcciones en streaming fuente y sus fallos.


## 2026-11-23 — 153: bytes PCM reales al comienzo y fin de pista

- La fixture de streaming usa patrón propio no nulo y aplica volumen mínimo
  antes de Play; no reproduce audio perceptible. Readback del buffer nativo
  comprueba los 58800 bytes iniciales y que ambas mitades queden a cero en EOF.
- dsound_session añade readback diagnóstico mediante el puente comprobado;
  stream_constructor_probe/init_runner registran verificaciones de bytes.
  No se mezclan esos accesos propios con las llamadas fuente de los oráculos.
- Integración de slots reutilizables, bytes y streaming en validación.


## 2026-11-23 — 154: prueba rápida de I4 solicitada por el usuario

- Se ejecutó sobre el build actual: inicio normal3/3, fallo de dispositivo3/3,
  constructor de audio correcto contra x86 aislado. Referencias comprobadas de
  entrada/audio/gráficos todas0. Informes i4-quick-* en out/f3-init.
- F3_SERVICE_ACCEPTANCE registra resultado preliminar y alcance: no se concede
  I4 ni S4, ni se afirma título/jugabilidad o streaming en el recorrido principal.
- Se comunicaron los resultados al usuario; continúa el trabajo pendiente.


## 2026-11-23 — 155: traza acotada del worker para referencia

- ContextSnapshot y NativeThreads pueden registrar, sólo al activar diagnóstico,
  CPU inicial y peticiones/respuestas de APIs del worker. Límite 1024 registros,
  errores/ExitCode y extracción tras cierre. En ejecución habitual está apagado.
- El diagnóstico de constructor/streaming exporta esa traza para comparar el
  recorrido continuo y EOF con instrucciones x86 aisladas; referencia pendiente.
- Archivos: runtime/threads, host/threads, stream_constructor_probe e init_runner.
  No se cambia la puntuación F3 ni se habilita telemetría externa.


## 2026-11-23 — 156: referencia x86 del refill continuo y EOF

- verify_source_audio_streaming.py reproduce las respuestas nativas observadas
  del worker y contrasta Wait/Lock/Unlock/ReadFile/seek/ExitThread, bytes PCM
  escritos y campos de estado/lector. Usa snapshot del constructor y CW027F.
- El diagnóstico exporta campos finales del worker y lector para esa comparación.
  No se comparan tiempos de hardware ni audio perceptual; primera validación
  en curso. I4 preliminar anterior sigue correcto y F3 permanece 13/15.


## 2026-11-23 — 157: fallos controlados del constructor PCM

- Nuevo audio_fault.rs intercepta sólo diagnóstico explícito: buffer OOM,
  QueryInterface no disponible, notificaciones fallidas y CreateThread NULL.
  No usa entorno/configuración y no representa fallos reales del hardware.
- Se reutiliza preparación de fixture; el constructor fuente debe devolver0,
  cerrar eventos/interfaces, limpiar campos y restaurar CPU/memoria.
- Oráculo de constructor ampliado a las cuatro rutas y sus releases/CloseHandle.
  La referencia continua del worker ya pasa todas las comparaciones.
- Archivos: audio_fault/callback_probe/stream_constructor_probe/init_runner y
  verify_source_audio_constructor.py. Compilación y fallos nuevos en validación.


## 2026-11-23 — 158: cambios de pista fuente en una misma VM

- Diagnóstico --probe-source-audio-cycles ejecuta hasta50 constructor/Play/Stop
  usando la misma clase, archivo, raíz nativa y VM. El constructor fuente libera
  interfaces/eventos anteriores. Se exige memoria/CPU restauradas y tres slots
  COM máximos; no se oculta el problema usando VM nueva para cada pista.
- Se reciclan identidades COM de audio al Release final0 y en fallos de creación,
  con vtable sintética invalidada y protección contra duplicados. Otros objetos
  siguen sus contratos actuales; no supone capacidad ilimitada de gráficos.
- Cuatro fallos controlados del constructor pasan el oráculo x86 y su cleanup.
  Cambios de ciclo/identidades en validación; F3 todavía13/15.


## 2026-11-23 — 159: cierre de eventos e hilos en ciclos fuente

- El ensayo de misma VM pasa50 ciclos con tres slots COM, CPU/memoria
  restauradas y98 releases de interfaces anteriores más cleanup final [0,0,0].
- Se añade exigencia explícita de150 eventos y50 handles de hilo cerrados con
  resultado nativo1. Así se verifica propiedad concreta, separada del contador
  global variable de Windows. Nueva compilación/comprobación en curso.
- Oráculos finales de constructor normal, cuatro fallos, streaming, creación y
  Stop pasan; arranque integrado3/3. Auditoría183 originales coincide con el
  checkpoint anterior y diez pruebas Python pasan.


## 2026-11-23 — 160: aceptación S4 y aviso14/15

- Se acepta S4 por los criterios originales, documentando evidencia y límites:
  worker real/EOF, ABI x86, fallos, propiedad de interfaces/eventos y50 ciclos
  fuente en una VM con CPU/memoria restauradas. No audio completo del juego.
- Progreso F3 14/15/proyecto34/100; I4 permanece pendiente. Actualizados
  aceptación, checkpoint, estado, fases y progreso; notificación14 registrada.
- Continúa I4: composición simultánea y limpieza; no título ni jugabilidad.


## 2026-11-23 — 161: composición I4 en sesión de arranque real

- callback_probe incorpora un gancho diagnóstico posterior al prefijo, antes
  de limpiar ventana/dispositivos. stream_constructor_probe usa la raíz de audio
  real del prefijo y callbacks WM_NULL del WndProc fuente mientras su worker
  rellena PCM propio hasta EOF; verifica CPU, raíces, gráficos y vidas conjuntas.
- NativeHost mantiene archivo diagnóstico F5000001 separado de originales y
  configuración, compartido con el worker. ReadOnlyFiles reconoce ese namespace
  reservado; no se cambia OpenRead normal ni se reemplazan sus tablas.
- ADR0003 documenta alcance y región de fixture. Prueba aún no conectada a CLI
  ni validada; I4 continúa pendiente. S4 ya aceptado/F3 14/15.


## 2026-11-23 — 162: CLI I4 y separación de archivos comprobable

- --probe-initialization-composition y --probe-composition-audio-fault conectan
  el gancho de misma sesión; requieren configuración local/raíz original
  explícitas. Informan callbacks fuente, bytes, CPU/raíces/dispositivos y vidas.
- Nuevo test abre archivos homónimos en raíz de referencia y fixture, prueba
  namespaces F100/F500 y lectura desde worker, y confirma datos de referencia
  intactos. No redirige OpenRead habitual. Archivos: init_runner y host/lib.
- Implementación I4 en validación; aún no se concede el último punto.


## 2026-11-23 — 163: primera composición real y referencia del prefijo

- La prueba de misma sesión pasa:114 callbacks del WndProc fuente mientras
  el worker completa9 fills, EOF y silencio nativo. CPU y dispositivos
  conservados; hijos de audio [0,0], raíz/entrada/gráficos liberados con0.
- Se conserva snapshot de pila al corte y se comprueba aparte la parte viva
  tras el subprograma. No se exige conservar bytes muertos bajo SP.
- compare_window_initialization añade modo de composición y fallos de audio:
  compara el prefijo registrado antes del diagnóstico con x86 y verifica por
  separado coexistencia, bytes, callbacks y limpieza posterior. Validación
  completa pendiente; I4 aún sin punto. Archivos: runner/probe/comparador.


## 2026-11-23 — 164: fallo real de CreateThread devuelto al caller fuente

- Revisión final detectó que NativeThreads devolvía Err interno ante fallo
  Win32 y el caller no podía recorrer su limpieza. create_api distingue fallo
  de API de fallo de traducción: devuelve NULL/LastError real, capturado antes
  de Drop, sin escribir ID indeterminado. El contexto no iniciado se retira.
- Agotamiento de slots/identidades se devuelve como recurso insuficiente8.
  Nuevo test comprueba fallo API y memoria restaurada sin iniciar hilo.
- I4 compuesto15/15 casos y fallos gráficos18/18 pasan en el build previo;
  esta corrección se verificará antes de aceptar F3. Archivos: threads y driver.


## 2026-11-23 — 165: cierre I4/F3 y entrega del checkpoint

- I4 aceptado por composición normal/fallos/cleanup verificados. F3 completa
  **15/15**, proyecto35/100 por hitos, jugabilidad0; no se inicia F4 en este encargo.
- Creados F3_ACCEPTANCE.md y F3_ACCEPTANCE_RESULTS.json; actualizados progreso,
  fases, servicios, checkpoint/estado y registro del aviso15. Evidencia33 casos
  y rechecks3+3,104 Rust/10 Python, audio local y auditoría183 originales.
- Se conserva alcance: corte439D10 y PCM propio silenciado, sin título, dibujo
  del juego o audio perceptual. Fuente intacta frente al checkpoint anterior,
  sin ejecutar EXE original ni publicar/descargar herramientas.
- Próximo objetivo F4: inicio real/título, secuencia visual/audio y launcher.
  El checkpoint detalla los límites y rutas para continuar sin rehacer F3.


## 2026-11-23 — 166: comienzo autorizado de F4

- Perfil visual-prefix conserva F3 y añade posición/centrado de ventana y
  matrices CPU hasta439D42. Funciones agrupadas por responsabilidad/dirección;
  mapas derivados sólo en out/f4-startup. Archivos: aot/main/runner/build script.
- services/callback_probe/window_geometry añaden SetWindowPos limitado a los
  argumentos fuente observados, con HWND propio y reentrada sin guardas vivas.
- Progreso y F4_CHECKPOINT marcan F4 activa0/15 y pruebas del usuario no listas.
  Se avisará al existir secuencia visual real; compilación/validación pendientes.


## 2026-11-23 — 167: operaciones x87 de matrices de cámara

- La generación inicial se detuvo correctamente en FLD m32 no soportado en
  4108DB; no ejecutó una aproximación. Se añaden carga f32 exacta, FCHS y
  FADDP ST1 con pila comprobada, sin conversión intermedia a f64.
- Suma extendida en helper compilado aislado, preservando entorno x87 del host;
  sólo operandos finitos y control revisado. aot/runtime x87/numeric adaptados.
- Prueba de pila/signo y rechazo incluida; contraste numérico y matrices
  independientes pendiente. No se concede ningún punto F4 ni prueba visual.


## 2026-11-23 — 168: callbacks de posición y referencia de cámaras

- El nuevo recorrido recibió WM_GETOBJECT al posicionar la ventana. Se admite
  su ID de objeto escalar32, manteniendo argumentos nativos en el frame para
  DefWindowProc; prueba con OBJID_CLIENT positivo/sign-extended incluida.
- Runner/comparador incorporan el corte439D42 y snapshots de ocho matrices/
  ángulos/FPU. Comparación de SetWindowPos stdcall28 y perfil visual separado.
- Primer recurso visual posterior identificado como Data/CG/UVtest/uv_test.img,
  seguido de GameDataTable.Fob; aún no se carga ni se dibuja. En validación.


## 2026-11-23 — 169: primer prefijo F4 contrastado y checkpoint

- `dinput_session.rs`: contrato no exclusivo flags6/10 sobre HWND propio,
  confirmado en fuente4163C0 y SDK. Error incluye valores para diagnóstico.
  Build005 alcanza439D42; 003/004 preservados como fallos, no aceptados.
- `compare_window_initialization.py`: EnumObjects fuente, tags x87 inicialmente
  vacíos y compensación explícita de estado Unicorn mediante fixture C previo
  independiente, después de validar tablas completas; 3/3 prefijos coinciden.
- Creados `tests/fixtures/camera_add_reference.c` y ejemplo numérico Rust
  `crates/rbo-numeric-x87/examples/camera_add.rs`; compilados C i686/x64 y Rust:
  2496/2496 valores80/status definidos coinciden en12 controles PC/RC.
  Ampliada prueba de preservación de entorno para add80, aún sin nueva corrida.
- `F4_CHECKPOINT.md`/`PROJECT_PROGRESS.json` registran evidencia, fuentes
  cambiadas tras build005, regresión/build fresco pendientes y pausa por reserva.
  F4 continúa0/15, usuario sin prueba visual todavía; no se infiere jugabilidad.


## 2026-11-23 — 170: reanudación F4 y lector IMG aislado

- Regresión pendiente:106 Rust/10 Python aprobadas; build visual-prefix006
  reproducido y contraste de cámaras004 en3/3. Prueba add80 del entorno incluida.
- aot/main/runner/build script añaden perfil separado image-decode,307 funciones
  y corte46AFDD antes de crear texturas. Nuevas funciones agrupadas por lectura
  de versión, formato/dimensiones/píxeles y fragmento inicial de prueba UV.
- Snapshot/comparador contrastan metadatos y hash, sin exportar píxeles. Primer
  build rechazó nombre de hash fuera de ámbito; corregido al helper existente.
  Verificación del lector en curso; no hay título ni prueba visual del usuario.


## 2026-11-23 — 171: lector IMG contrastado, fuente intacta

- Builds image-decode002/003 detectaron snapshot con puntero/formato invertidos;
  corregidos offsets según ABI fuente. Build004 válido:307 funciones hasta46AFDD.
  Diferencial image-decode002 aprueba3/3 sin parches de píxeles al lector.
- Nuevo scripts/compare_startup_image.py: lectura independiente de índice/payload
  CG.PAC y comparación con metadatos/hash nativos;256×256/formato2/262144 bytes
  idénticos. No extrae recursos ni inicia el EXE original.
- Regresión final106 Rust/10 Python, una integración local ignorada. Auditoría
  completa183 archivos idénticos al checkpoint F3; informes bajo out/f4-startup.
- F4_CHECKPOINT, PROJECT_PROGRESS y PROJECT_PHASES actualizan avance técnico y
  continuación. F4 sigue0/15 por hitos; no hay subida/dibujo/título visible.
- F4_TEXTURE_UPLOAD.md registra contrato fuente/SDK para el siguiente puente:
  Lock4800=NOSYSLOCK|DONOTWAIT, no WRITEONLY/DISCARD; evita inferencias erróneas.


## 2026-11-23 — 172: puente de textura Lock/Unlock y subida fuente

- Fixture propio d3d9_texture_lock_reference.c:12 roundtrips por arquitectura
  i686/x64, seis formatos y flags0/4800; pitch con padding y readback coinciden.
- runtime memory/services/com32 y host draw_textures/ddraw/callback_probe:
  Lock25/Unlock32 tipados, shadow7C000000 máximo8MiB, pitch nativo, punteros64
  sólo host, mapeo temporal y limpieza al abortar; Release guest bloqueado si
  hay Lock vivo. No se inventa éxito ante HRESULT nativo fallido.
- Pruebas nativas verifican subida, readback, padding, dobleLock, Release bloqueado
  y expiración del shadow al abortar. Añadida prueba de memoria separada de audio.
- Perfil texture-upload313 funciones hasta46B034 preserva cortes anteriores,
  con412610/412710,4141B0/414240/414590 y fragmento explícitamente incompleto
  de fallo UV. Build002 válido normal; no se acepta todo el manejo de errores.
- Generador encontró SHL8 ausente; añadido shift8/16 definido, sin tocar flags
  indefinidos. Fixture narrow_shift_reference.c i686/x64 y ejemplo Rust:
  69632/69632 valores/flags definidos coinciden. Primer build001 rechazado.
- Comparador amplía shadow temporal y digest de Unlock; contraste de subida
  en curso. El primer intento agotó el límite local de instrucciones Unicorn;
  ampliado sólo para este recorrido, con presupuesto acotado. No hay dibujo.


## 2026-11-23 — 173: readback de textura, operaciones UV y destino nativo

- El prefijo de subida coincide3/3 en datos/CPU; corte46B07B sólo difiere en AF
  indefinido por TEST. Comparador lo documenta y excluye exclusivamente ese bit.
- Probe host lee nuevamente textura9 y contrasta hash con Unlock; build004
  obtiene coincidencia de128KiB/pitch512 después de la conversión fuente16bpp.
  Callback/result/runner incluyen diagnóstico separado sin cambiar lógica guest.
- X87/machine/aot: FADDm32, FST sin pop, FLDST1, FCOMPm32, FNSTSWAX y FDIVm32
  finito no cero. Fixture propio720 casos PC/RC i686/x64 detectó seis OE omitidos
  por conversión dirigida de rustc_apfloat; se conserva OE para magnitud>=2^128.
  Corrección validada720/720; prueba de pila/estado UV incluida.
- Perfil uv-vertices321 funciones hasta46AB19, antes de enviar geometría. Primer
  build001 falla en40F290 ausente; añadida función y frontera SetRenderTarget8.
- Nuevo host d3d_targets.rs: asociación offscreen RGB32 del mismo tamaño,
  guardado/restauración del target inicial, SetRenderTarget9 real y réplica de
  clear negro fuente al target enlazado. Sin punteros nativos en guest ni dibujo.
- Fixture d3d9_offscreen_reference.c i686/x64: create/bind/clear/readback/Lock/
  UpdateSurface/restore reales S_OK, píxeles RGB coinciden y releases finales0.
  Build uv-vertices002 ejecuta el corte; diferencial y regresión final pendientes.


## 2026-11-23 — 174: primer dibujo nativo de la calibración UV

- d3d_draw.rs y servicios/COM/callback/dispatch: Begin/EndScene, Clear acotado,
  stage0 con textura propia y DrawIndexedPrimitive de cuatro vértices FVF1C4,
  índices0/1/2/3. Setters y FVF se consultan de vuelta; native9 errores visibles.
- Fixture d3d9_quad_reference.c SDK i686/x64:32 bytes/vértice, strip indexado,
  píxel esperado(24,16), Clear/Begin/Draw/End/readback S_OK en ambas arquitecturas.
- Generación admite saltos condicionales sólo a fragmentos registrados; cola de
  dibujo selecciona fragmentos fuente normales de comando3, sin redirigir otros
  tipos al quad. Destinos no traducidos fallan. Helpers duplicados detectados y
  eliminados antes de aceptar build; no se declara renderizador completo.
- RenderPlan acepta SRCALPHA5/INVSRCALPHA6 explícitos observados, ya medidos en
  la expansión BOTHSRCALPHA. Build uv-draw003 finaliza envío fuente sin fallo.
- Captura host de target9 real mediante staging/readback y BMP local; build004
  dibuja los cuatro patrones originales UV en640×480. Artefacto ignorado local
  uv-frame.bmp inspeccionado. No es título, presentación en ventana o jugabilidad.
- Nuevo puente readback de superficie emparejada, sólo lecturas sin cambios;
  guest writes se rechazan en Unlock. Recursos temporales y shadow comprobados;
  límite experimental16 lecturas para no acumular trazas enormes sin converger.
- Perfil uv-calibration selecciona función46AF90 completa y helpers de muestreo/
  ajuste/restauración, FSUBm32 finito, corte439D47 tras retornar. En validación;
  no se concede puntuación F4 ni se pide prueba manual por el patrón interno.


## 2026-11-23 — 175: calibración original completa en21 lecturas

- Los16 readbacks iniciales eran un límite del probe, no del juego. Se midió
  progreso real y se amplió a64 sin cambiar el bucle original600. Build003
  rechazó visibilidad privada de diagnóstico; corregida antes de build004.
- uv-calibration004 alcanza439D47, devuelve1, converge clases2/2/2/2 en21
  lecturas reales, guarda cuatro offsets y libera textura/superficie temporales.
  No se simuló convergencia ni se alteraron píxeles para conseguirla.
- Fixtures propios de píxel negro verifican Direct3D7 x86 y Direct3D9 x64:
  interior/exteriorDWORD0 y formatoRGB32 sin máscara alfa. Se descartó hipótesis
  de normalizarX; el backend conserva los píxeles nativos tal como se capturan.
- Observaciones UV corrigen offsets de diagnóstico y se reportan separadas de
  criterios de aceptación. Readback001 permite inspeccionar primera clasificación.
- Runner codifica sin pérdida las grandes escrituras gráficas del trace enRLE32
  con longitud/hash; memoria y escrituras guest no cambian. Comparador verifica
  identidad antes de expandir; evita JSON de cientos deMB por calibración.
- Ampliados replay de Begin/End/Clear/textura/quad y snapshot de calibración;
  contraste completo con referencia y build fresco en curso. Siguiente recurso
  GameDataTable.Fob, después del retorno de la calibración. Usuario aún sin título.


## 2026-11-23 — 176: contraste completo UV y continuación de datos base

- uv-calibration005/differential001:3/3 CPU/ABI/memoria/servicios y ajustes
  coinciden conx86 aislado usando observaciones nativas, incluidos21 readbacks.
  Trazas exactas RLE32 reducen el primer informe nativo a1.6MB sin perder bytes.
- ADR0005, F4_CHECKPOINT y contrato de subida registran alcance actual, staging
  síncrono, límites y diferencias frente aAPI legacy; no se afirma paridadGPU
  ni se presenta el patrón interno como título/prueba manual.
- Perfil game-tables:44D900 copia los arreglos de GameDataTable.Fob. Build001
  detecta428270 no seleccionado. Se añaden dispatch/helpers FOB de preparación
  por direcciones y roles descriptivos; build002 en verificación.
- Se conserva métricaF4 por hitos0/15 y aviso manual pendiente. No se ejecutó
  EXE/DLL del juego original, no se descargaron herramientas ni se publicó nada.


## 2026-11-24 — 177: datos base contrastados y carga de fuentes originales

- game-tables002 y diferencial001 completan3/3 hasta439D54: copia de tablas,
  memoria, ABI y servicios coinciden. Los nuevos dispatch/helpersFOB permiten
  ejecutar la preparación real, sin sustituir arreglos por datos fabricados.
- Perfil font-tables incorpora4350D0/434F00/434FE0/435070 y corte439D61.
  Lee cinco FNT originales desdeETC.PAC; no genera ni distribuye fuentes.
  Snapshot por slot/tamaño/hash y comprobación del loader en curso.
- Artefactos desde esta entrada usan fecha20261124. Se conserva historial y
  builds23; trabajo activo hasta prueba manual o reservas de uso del usuario.


## 2026-11-24 — 178: cinco fuentes verificadas y preparación de sonido

- Font001 detectó getter424290 ausente; se seleccionó. Font002 detectó error
  del snapshot: los dosWORD del slot son métricas, no longitud. Corregido usando
  tamaño de la asignación real, sin cambiar el lector del juego. Font003 y
  diferencial001 pasan3/3 para cinco blobs, encabezados, ABI, datos y servicios.
- services/host implementan únicamente wsprintf de ruta GameSystem/%s.wav,
 260 bytes y ANSI preservado, sin varargs guest hacia64 bits ni formatos amplios.
  Prueba contraAPI nativa incluida. Perfil audio-bootstrap selecciona preparación
  de grupos/recursos y callbacksFOB hasta439D6E; validación pendiente.
- Imagen solicitada enviada: PNG sin alterar píxeles de la capturaBMP real UV.
  System.Drawing del sistema usado para exportar; no se instaló Pillow ni otra
  herramienta. Archivo local ignorado uv-calibration-preview-20261124-001.png.


## 2026-11-24 — 179: contrato de efectos PCM y checkpoint en reserva

- Modificados services.rs, dsound_session.rs y verify_source_audio_constructor.py:
  propagación explícita de flags0x180E0/0x101E8 para búferes secundarios;
  se mantienen controles de formato, longitud y memoria.
- Creado tests/fixtures/dsound_effect_reference.c. Ejecuciones propias i686/x64
  con PCM mono22050Hz16bit44100bytes: creación, Lock/Unlock, controles,
  reproducción/parada/estado y liberación correctos. No usa WAV ni EXE original.
- Suites Rust audio-flags y audio-bootstrap registradas en out/f4-startup
  completadas sin fallos. Build audio-bootstrap004 compila pero no completa:
  descriptor PCM rechazado en0041729A. No se afirma audio del juego verificado.
- Actualizados F4_CHECKPOINT.md y PROJECT_PROGRESS.json para detener trabajo
  al alcanzar una reserva real del usuario. No se alteran puntos ni planificación.
  Pendiente diagnosticar formato real, contraste de sonido, escena y Present.
- Imagen real UV disponible en PNG local; no es título ni juego arrancado.
  Sin herramientas nuevas, publicación remota ni cambios en la copia original.


## 2026-11-24 — 180: diagnóstico PCM y techo de almacenamiento

- Usuario autoriza continuar F4 sin eliminar archivos hasta una versión funcional;
  techo de150GB. PROJECT_PROGRESS.json registra política y continuación.
- audio.rs añade campos al error PCM, sin relajar validación. Build audio-bootstrap005
  compila y reproduce el bloqueo:44100bytes, PCM1, mono22050Hz,44100B/s,
  align2,bits16,extra_bytes22074. Falta comprobar tamaño del chunk fmt y
  si ese campo existe en los datos originales; no se afirma formato corrupto.
- No se eliminaron archivos ni se modificó la instalación original. F4 sin
  nuevos puntos; arranque visual y pruebas manuales todavía pendientes.


## 2026-11-24 — 181: encabezado PCM correcto y continuación del script de sonido

- audio.rs/services.rs leen los16bytes PCMWAVEFORMAT y generan cbSize0 en
  la copia nativa, sin modificar memoria guest. WAVE_FORMAT_PCM ignora cbSize
  según Microsoft: https://learn.microsoft.com/en-us/windows/win32/api/mmreg/ns-mmreg-waveformatex .
  Se mantienen rechazo de códecs noPCM, límites, alineación y coherencia.
- Fixture dsound_effect_reference.c acepta cbSize opcional; pruebas propias con
 22074 en i686/x64 completan creación/Lock/controles/play/stop/liberación.
- Dos pruebas PCM pasan; suite Rust completa111aprobadas/0fallos/1ignorada
  en pcm-header-regression-20261124-001.log.
- audio-bootstrap006 supera el rechazo PCM y alcanza428A70 sin traducir.
  Se selecciona428A70..428A91, nueve instrucciones del script, nombre inferido,
  en el grupo de sonido de aot.rs. No sustituye el salto de diagnóstico42E8D0.
  audio-bootstrap007 en comprobación; no aceptado todavía.
- Espacio antes del build006:113.719GB lógicos. Se vuelve a medir antes007;
  techo150GB y ninguna eliminación. Sin cambios en OG ni nuevas herramientas.


## 2026-11-24 — 182: carga nativa de31 efectos y contraste en preparación

- audio-bootstrap007 alcanza42E8D0. Su análisis muestra extracción de argumentos
  del script y llamada45C2A0; corrige la hipótesis previa de diagnóstico.
  aot.rs selecciona42E8D0..42E968 con nombre descriptivo.
- audio-bootstrap008 completa el corte439D6E. La traza registra31creaciones
  de búferPCM y31pares Lock/Unlock, además de inicio de un efecto. No equivale
  a audio perceptualmente fiel ni a título visible.
- Comparador amplía formato de ruta, descriptoresPCM y operaciones de efectos,
  con sombra7B temporal sólo en el oráculo. Differential001 falla por perfil
  omitido en listas de data/config. Corregido; differential002 en ejecución.
- Espacio antes008:114.838GB lógicos; no se eliminó nada. Pruebas manuales
  siguen pendientes. Los informes nuevos y recursos derivados quedan en out/.


## 2026-11-24 — 183: contraste de sonido3/3

- audio-bootstrap-differential003 pasa3/3 tras añadir439D6E a los cortes
  documentados del oráculo. CPU/ABI/memoria/servicios coinciden, flags sin máscara.
  No se afirma paridad perceptual ni arranque completo del juego.
- F4_CHECKPOINT.md y PROJECT_PROGRESS.json actualizados con evidencia y próximo
  tramo4305F0/431260. Se conserva idioma actual por instrucción del usuario.
- F4 sigue0/15 por hitos; fuentes/tablas/sonido preparan el arranque, pero no
  sustituyen título/Present ni pruebas del usuario. Ningún archivo eliminado.


## 2026-11-24 — 184: perfil de lectura de récords de área

- aot.rs/main.rs/init_runner.rs.txt y build_initialization.ps1 añaden perfil
  area-records, conserva audio-bootstrap y extiende4305F0..430692 hasta439D7B.
  Fuente lee AreaRecordTime.sav y copia tabla483134 de0xD98bytes; no guarda.
- Snapshot añade retorno/hash de la tabla; comparador prepara el mismo corte
  con inicialización, límites y comparación explícita. Build001 en validación.
- Antes del build se midieron116.313GB; sin eliminación ni cambios en OG.
  Próximo bloque431260 carga yarare_data, yarare_data2 y SystemDataTable FOB.


## 2026-11-24 — 185: récords contrastados y tablas de escena

- area-records001 completa439D7B; diferencial001 pasa3/3 incluyendo retorno0
  y hash de tabla483134. No se afirma carga de récords existentes: la rama
  conserva valores iniciales ante archivo ausente/no válido.
- Nuevo perfil scene-tables extiende431260 hasta439D80, prepara módulosFOB,
  arreglos del sistema y tablas de sprites. Se añaden seis rutinas por dirección
  con nombres descriptivos inferidos. No se incluye la ruta de log de errores
 415DD0; cualquier uso futuro debe revisarse antes de habilitar escrituras.
- Modificados aot.rs/main.rs/init_runner.rs.txt/build_initialization.ps1;
  build scene-tables001 en validación. Sin puntosF4 nuevos ni prueba manual.


## 2026-11-24 — 186: tablas contrastadas y mensajes temporizados

- scene-tables001 completa el recorrido;002 añade snapshot de tabla de rutas
  AE37EC/CB20bytes y32punteros de scriptAE3658. Diferencial001 pasa3/3.
- Perfil system-messages añade timer432540, cargaSystemTimeMessage.fob y
  rutinas de módulos/listas y conversión de campos horarios, hasta439D99.
  Roles descriptivos inferidos; limpieza genérica no seleccionada40D350
  sigue rechazada si se alcanza. No se ejecuta código original como alternativa.
- Snapshot registra módulo, cantidad, estado horario y hash del registro.
  Build system-messages001 en verificación. Sin Present ni título todavía.


## 2026-11-24 — 187: límites de funciones de reinicio

- system-messages001 alcanza40D350 desde43B530. Su salto final conduce
  a40D330/40E280; el recorrido estático combinado no es una sola función
  contigua. Se seleccionan cuatro intervalos pequeños y sus entradas explícitas,
  incluido getter403210. No se traduce todo el espacio entreD350/E290.
- Se mantienen condiciones originales e indirectos comprobados; no se sustituye
  el reinicio por éxito constante. Build002 en comprobación.
- Comparador ya contempla system-messages y snapshots de registro/campos
  temporizados. Pruebas Python10/10 pasan tras perfiles de tablas de escena.


## 2026-11-24 — 188: pausa y checkpoint solicitado

- Usuario solicita pausa. system-messages002 terminó su probe nativo antes
  de la detención; no se observan procesos de prueba activos. No se inicia
  diferencial ni nueva implementación.
- F4_CHECKPOINT.md registra builds/evidencia3/3, último perfil pendiente de
  contraste, próximos pasos, almacenamiento y límites. PROJECT_PROGRESS.json
  queda paused_by_user_checkpoint_saved. F4 permanece0/15; no hay test manual.
- Última medición previa al build:120.204GB. Se conserva todo; sin cambios enOG.


## 2026-11-24 — 189: limpieza clasificada, optimización y pausa

- Recuperación local325archivos propios, inventario y clasificación antes de
  eliminar.219cachés incrementalesB/31.955GB y5650dependencias idénticasC/
 6.302GB eliminadas con planes, hashes, copias canónicas y diarios por ruta.
- Nuevos clean_incremental.ps1/clean_duplicate_dependencies.ps1 validan rutas
  absolutas/enlaces/planes. Una prevalidaciónC rechazó recorrido de ancestros
  por tipoDirectoryInfo; corregido antes de eliminar archivosC.
- build_initialization.ps1/dev.ps1 deshabilitan incremental; builder comparte
  target compatible y exporta copias independientes, usa bloqueo exclusivo
  y guardia150GB. shared-build-a/b/c pasan, aislamiento y bloqueo comprobados.
- seed_storage.py, test_seed_storage.py y comparador implementan limpieza de
  copias nuevas idénticas con receta; variantes/históricos conservados.
  STORAGE_POLICY.md fija conservación.111Rust y15Python pasan tras cada grupo;
  replay de checkpoint3/3. No se cambió lógica ni código funcional del juego.
- Usuario solicita checkpoint/pausa: MAINTENANCE_CHECKPOINT.md, progreso y
  PAUSE_CHECKPOINT.json guardados. Comparación global final SHA interrumpida
  y pendiente; no se afirma informe final completo. Sin cambios en OG ni GitHub.


## 2026-11-24 — 190: reanudación F4 e integridad de checkpoints

-783archivos de checkpoints F3final ysystem-messages002 coinciden con sus
  hashes previos a limpieza; informe f4-resume-checkpoint-integrity.json.
  No equivale a cierre de auditoría global de mantenimiento.
- Reanudación explícita hasta prueba manual. Nuevo perfilpre-scene conserva
  system-messages y avanza hasta439DEC antes de selección inicial439220.
- Modificados aot.rs/main.rs/init_runner.rs.txt/build_initialization.ps1.
  Buildpre-scene001 en comprobación, usando target compartido e incremento0,
  sin borrar datos y con guardia de almacenamiento150GB.

- Resultado pre-scene001: compilación correcta; probe rechazado por mensaje
  registradoC170 (w1/l0) no clasificado. Se conserva el fallo; sigue sin aceptarse
  este nuevo corte. Próximo paso: identificar y revisar contrato del mensaje.


## 2026-11-24 — 191: mensajes nativos identificados y escena inicial

- C170 identificado porAPI GetClipboardFormatNameW como DIRECTINPUT_NOTIFICATION_MSGSTRING.
  callback_probe.rs compara ID dinámico RegisterWindowMessageW, payload observado
  w1/l0 sólo opaco y reenvío NativeFrame aDefWindowProc; no whitelist numérica.
- Segundo mensaje219/w7/l0 esWM_DEVICECHANGE/DBT_DEVNODES_CHANGED documentado
  sin payload. Se acepta sólo esa combinación; variantes con punteros fallan.
  https://learn.microsoft.com/en-us/windows/win32/devio/dbt-devnodes-changed .
- pre-scene003 completa el corte439DEC; prueba de notificación registrada pasa.
  Se preparan pruebas específicas de nodos y continuación de sceneID8 original.
- Perfilintro-init: dispatcher439220 y rutinas iniciales de logos/advertencias
  hasta439DF8; nombres inferidos por direcciones, sin saltar a título ni editar
  ID de escena. Código generado queda local; funciones no seleccionadas fallan.


## 2026-11-24 — 192: enteros x87 y dependencias del intro

- intro001 revelaFILDm64; x87.rs/aot.rs añaden carga exacta signed64 sinf64,
  manteniendo historial racionalFIDIV32 sólo si cabei32. Fixture propioC
  i686/x64 y ejemploRust fild64_contract coinciden108/108, incluyendo extremos
  y12combinacionesPC/RC. No es x87 completo.
- intro002 alcanza45C4C0; se seleccionan16helpers audio/input acotados y
  documentados como asociación por llamadas, sin nombres originales inventados.
- services/host implementan sólo ruta exacta caution%02d.Img con índices1..2,
  como segundo contrato de la fronteraCRT, conservando validación de escritura.
- intro003 alcanza46C460: consulta reloj/fecha del modo inicial; se seleccionan
  cuatro helpers por dirección. intro004 en comprobación; todavía sin título
  ni prueba manual. Archivos derivados bajoout yguardia150GB vigente.


## 2026-11-24 — 193: memoria para imágenes de arranque

- intro004 alcanza45FF20 (selección de extremo de animación); añadido intervalo
 45FF20..45FF46. intro005 llega al loader de imágenes pero agota8MiB.
- machine.rs eleva arena comprobado a32MiB; comparación de ventana amplía
  mapa de referencia, ADR0003 documenta capacidad y límite de allocator.
  Sin cambios de base/orden de asignaciones ni reglas del juego; no se silencia
  el agotamiento ni se desactivan guardas de memoria.


## 2026-11-24 — 194: presupuesto de trabajo para conversión de imágenes

- intro006 supera memoria previa y alcanza conversión de píxeles412634;
  agota32M instrucciones del harness. Perfilintro-init sube sólo su presupuesto
  a128M; conserva bucles originales, contador e interrupción al agotarse.
  Otros perfiles mantienen límites previos. No se declara optimización o juego
  en tiempo real; binario de desarrollo y fronteras comprobadas continúan.


## 2026-11-24 — 195: escena preparada y recorrido del primer fotograma

- intro-init007 completa439DF8: carga real de logos/advertencias ytexturas;
  todavía sin dibujo/presentación. Regresión Rust completa pasa tras las
  ampliaciones de memoria yx87; informes preservados.
- Perfilintro-frame añade grafo acotado de escena8 hasta43971B tras402C10;
  rutas de input/temporizadores/sonido/dibujo asociadas, nombres por dirección.
  Snapshot registra escena actual/siguiente yslots de intro. No hay cambio
  manual de IDs, opacity ni ritmo fuente para forzar una imagen visible.


## 2026-11-24 — 196: transición numérica y contratos del intro

- intro-frame001 revela saltos de actualización hacia402070/402280; se
  seleccionan intervalos explícitos yhelper401F30 sin copiar tablas como código.
- intro-frame002 revelaFSUBRm32: x87.rs/aot.rs implementan resta inversa
  finita mediante cambio de signo exacto+suma única, estado temporal enclone.
  Fixture C i686/x64 yRust coinciden588/588 en resultado80bits ystatusPC/RC.
- Nuevos fixture fsubr_reference.c yexample fsubr_contract.rs propios.
  Se añade test de índices/destinos del formato de cautions; comparador amplía
  perfiles/cortes ycontrato, conserva ausencia de fallback. intro-frame003
  sigue en ejecución; no aceptado antes de terminar el probe.


## 2026-11-24 — 197: mensajes NULL y compilación de comprobación optimizada

- intro-frame003 rechazaWM_CANCELMODE1F/w0/l0. Se documenta notificación
  sin parámetros; se generaliza marshalling bit-exacto sólo para ambosNULL,
  sin asumir semántica de mensajes ni permitir cargas desconocidas noNULL.
  Test confirmaNULLexactos/rechazo de otras cargas.
- intro-frame004 llega a40D360, contador de reinicio asociado a40D330,
  seleccionado como intervalo propio, conservando salto ycomparación fuente.
- Builder añade -OptimizeProbe en target compartido distinto opt1, restaurando
  entorno al salir. No usa release ni desactiva overflow checks; conserva EXE
  de cada experimento. Se valida aritmética/testsuite con igualopt1 antes
  de continuar; los fallos/cortes previos siguen conservados.


## 2026-11-24 — 198: conversión CRT y comando gráfico de escena

- Pruebas optimizadas:115Rust/0fallos/1ignorada. Dos fallos previos de tests
  fueron helperargs ausente y colisión de carpetaPID reutilizado; corregidos
  sin tocar fixtures históricos ni lógica del juego.
- intro-frame005 alcanza47010C: se selecciona su cuerpo fuente completo con
  WAIT/FNSTCW/FLDCW/FISTP64; fixture propio x86/x64/Rust coincide144/144
  incluyendo redondeos yoverflow enmascarado. Ejemplo/fixturefistp64 propios.
- intro-frame006 llega a411791, nuevo comando de la cola gráfica. Se seleccionan
  sólo bloques alcanzables hasta regiones ya compiladas, con entradas explícitas
  ygrafo localrenderer-case-411791; no se tratan tablas como instrucciones.
  Comandos no observados yfunciones no seleccionadas siguen fallando.


## 2026-11-24 — 199: escala de color y coordenadas de presentación

- intro-frame007 requiereFDIVRm32; numeric-x87/x87/aot implementan división
  inversa finita con helper fijo, envx87 host preservado ydenominador0 rechazado.
  Fixture propio yRust optimizado coinciden420/420 conSDKi686/x64.
- intro-frame008 llega a413E52: requiereClientToScreen antes de presentar.
  Se añade Request tipada conPOINT de dosDWORD signed, copia nativa yHWND
  propio; ningún puntero guest cruza aAPIx64. No se simula éxito ni coordenadas.
- Renderer ya procesa geometría/estado de la escena; no se afirma todavía
  presentación visible ni prueba manual lista.


## 2026-11-24 — 200: primer fotograma presentado y prueba visual preparada

- intro-frame010 completa43971B y Present real9: bitmap640x480 muestra inicio
  de fundido, máximoRGB3. No se amplifican píxeles para afirmar imagen visible.
- Request GetClientRectangle yDrawSurfacePresent validan HWND propio/primary,
  render target inicial, rectángulos completos ysin flags/efectos. Fuente413EBE
  se proyecta aPresent9slot17, fixture SDK i686/x64 confirma ABI/color.
- PresentCOPY reemplazaDISCARD para conservar el origen como Blt windowed.
  Fixture amplía readback después dePresent para comprobar conservación.
- Modo diagnóstico --manual-preview-ms ejecuta frames fuente hasta legibilidad
  ycongela unvisor temporal conEsc/X. No es gameplay ni bucle de título.
  Se preservan escena/alpha/ritmo fuente; sólo se amplía el tramo de observación.
  Elvisor congelado usaWindows para gestionar ventana y no altera VM.


## 2026-11-24 — 201: visor congelado y conservación de backbuffer

- SDKPresentCOPY x86/x64 confirma píxel conservado tras presentar. El target
  windowed usaCOPY3, consistente con origen preservado deBlt, sin multimuestreo.
- intro-frame011 detectó unsafe_op_in_unsafe_fn en helper nuevo: bloques
  unsafe explícitos corregidos; no se deshabilitó lint. intro-frame012 completa
  el primerPresent conCOPY ycaptura previa a presentar.
- Modo manual avanza medianteMOV43971B yRET originales hasta alpha fuente255
  ycontenido legible; no amplifica/cambia píxeles. Luego congela visor hasta
  5min oEsc/X, refresca el mismo target conservado ygestiona ventana enhost.
  Esa fase es diagnóstico visual, no controles, animación continua ni gameplay.


## 2026-11-24 — 202: segundo paquete de notificación DirectInput

- El primer avance multifotograma013 rechaza el mismo mensaje registrado
  DIRECTINPUT_NOTIFICATION_MSGSTRING, ahora con tag2 y lParamNULL.
- callback_probe conserva ambos tags observados1/2 como identidad opaca no
  mapeada; DefWindowProc recibe el paquete nativo completo. No se interpreta
  su significado ni se permiten punteros desconocidos; otros tags se rechazan.
- Se amplía la prueba del contrato; la prueba visual sigue pendiente hasta
  observar el fundido completo con flujo fuente sin parches.


## 2026-11-24 — 203: suma finita para acumuladores de animación

- intro-frame014 completa primer fotograma; avance manual llega a45FBA4 y
  supera el límite1024 del helper de suma de cámara reutilizado por animación.
- add80 admite normales/cero canónicos hasta2^128; suma una vez a precisión
  guest sin overflow del exponente extendido. Denormales, NaN, infinitos,
  precisión inválida yexcepciones sin máscara siguen rechazados.
- Nuevos finite_add_reference.c yfinite_add_contract.rs:1296/1296 resultados
 80bits ystatus idénticos enSDKi686/x64/Rust. FixtureC usa stdout binario;
  primera comparación detectó expansiónCRLF yse corrigió sólo transporte.
- Comparador añade ClientToScreen,GetClientRect,Blt de presentación ysnapshot
  de escena; pendiente ejecución del diferencial completo del nuevo corte.


## 2026-11-24 — 204: primera imagen legible y aislamiento manual

- intro-frame015/manual-auto completa65Present fuente yalpha255: se observa
  caution completa640x480, recursos actuales de la copia. No se altera idioma
  ni se restauraJapones. Se conservan tanto fotograma tenue como prueba legible.
- Visor manual rotula su ventana al congelar; captura en configuración aislada
  concreate_new, sin reemplazar evidencias del build. Requests de presentación
  prueban flags/efectos/rectángulos inválidos; geometría prueba escrituras seguras.
- FDIVR conserva bitscondición indefinidos como las otras divisiones: sóloC1
  se actualiza. No se tomaC2 indefinido del helper aislado para modificar guest.
- Regresión y prueba de cierre del visor pendientes antes de entregar acceso.


## 2026-11-24 — 205: acceso manual aislado y descripción del alcance

- Nuevo scripts/start_visual_test.ps1: verifica perfil/hash del EXE, reserva
  almacenamiento bajo150GB, copias regulares verificadas de semillas ycarpeta
  nueva por ejecución. No ejecuta EXE original ni elimina evidencia previa.
- Prueba con WindowsPowerShell5 enbuild016: salida0,65Present fuente,alpha255,
  captura local ycleanup gráfico todo0; visor permanece1s yexpira. Log ymanifest
  conservados enout/manual-tests/20261124-131939-dcc439cf.
- Se optimiza medición con enumeración.NET sin seguir enlaces yse fijaUTF8
  enstdout para evitar registrosUTF16 dePS5. Nueva guíaF4_MANUAL_VISUAL_TEST.md.
- Manifiestos AOT actualizan descripción del adaptador ysubconjunto de formatos
  caution; no se modifica el comportamiento ni se afirma compatibilidad completa.
- Regresión:117Rust aprobadas/1ignorada;15Python aprobadas. Diferencial del
  primer fotograma en ejecución; no se anticipa su resultado ni se suman puntos.


## 2026-11-24 — 206: inspección de escritorio y mensaje de accesibilidad

- Diferencialintro-frame016 pasa3/3;017 conserva561archivos generados idénticos
  yactualiza sólo metadata de alcance. Visor017 inspeccionado enpantalla real: 
  imagen completa ylegible; Esc produce salida0,65Present ycleanup gráfico0.
- Segunda apertura003 falla conC2AF/w0/lB0B1C6F5. LookupSDK identifica
  UiaServerConnection_HookMessage; análisisWndProc46DD70 yhandler438D70
  confirma ruta default para IDregistrado, sin leer payload. Se preserva fallo.
- callback_probe admite sólo ese nombre registrado conwNULL/lnoNULL, mediante
  identidad guest no mapeada. DefWindowProc exige args exactos del callback y
  recibe paquete nativo original; no se interpreta cookie ni trunca puntero.
  Test comprueba nombre/esquema yrechazo de otros mensajes/argumentos.
- Launcher conserva completion.json aun siPS5 convierte stderr enexcepción.
  Se creó acceso localINICIAR_PRUEBA_VISUAL.cmd yPNG lossless de captura002.
  Nuevo build pendiente; no entregar017 como apertura consistentemente validada.


## 2026-11-24 — 207: ambas formas del hook de accesibilidad

- Build018 rechaza segundo paquete del mismohook, w1/lNULL. No se acepta el
  build: se conserva error yno existeverification.json completado.
- Sólo para el nombre UiaServerConnection_HookMessage se generaliza reenvío
  opaco de ambos parámetros, conservandoNULL ysin exponer memoriahost. No se
  interpreta ninguna variante; elhandler fuente de IDsregistrados yDefWindowProc
  se verifican como ruta de forwarding. Otras identidades registradas no cambian.
- Test incluye carga de ancho64 ysegunda forma; todo puntero guest resultante
  permanece no mapeado. Se repite regresión pertinente ybuild fresco019.


## 2026-11-24 — 208: contraste multifotograma del fundido

- compare_window_initialization.py añade --readable-intro. El programa nativo
  observa la primera caution opaca sin mantener el visor abierto. La referencia
  ejecuta MOV43971B/RET/bucle originales tantas veces como draws observados,
  reutilizando sólo retornos nativos yárboles de callbacks ya registrados.
- Compara estado,servicios,escena ymemoria al final del fundido, además del
  prefijo completo; no parchea alpha,escena,reloj ni crea pasos por puntos.
  Informa el número dePresent fuente por caso. GPU/OS siguen siendo backend
  observado, no una comparación visual independiente contraDX7.
- Host44pruebas/0fallos/1ignorada pasan tras ampliaciónUIA. Build019 en curso.
  Regresión completa previa118/0/1 y15Python; no se anticipa replaymultiframe.


## 2026-11-24 — 209: consulta nativa de tipo de control

- Build019 supera elhook yrechaza mensaje164 conCOMBOBOXINFO nativa64bits.
  SDKwinuser.h yMicrosoft identificanCB_GETCOMBOBOXINFO; handler438E9C y
  WndProc46DF56 toman default sin interpretar carga.
- Se admite sólo164/wNULL/lnoNULL como forwarding opaco comprobado; la
  estructura real llega aDefWindowProc desdeNativeFrame, sin punteros truncados
  ni afirmar implementación de uncontrolcombobox. Prueba de esquema ampliada.
  Fallo019 conservado;020 debe completar su propio probe antes de aceptarse.
- Referencia: https://learn.microsoft.com/en-us/windows/win32/controls/cb-getcomboboxinfo


## 2026-11-24 — 210: lectura externa del título de ventana

-020 completa primerprobe; apertura manual004 detectaWM_GETTEXT/w27/lbuffer64.
  Se conserva completion.json con fallo, sin presentar020 como visor estable.
- callback_probe reenvía WM_GETTEXT por ruta fuente default: capacidad escalar
  checked32 ybuffer nativo opaco, no mapeado. DefWindowProc conserva destino
  real; test prueba capacidad yrechazo de anchos no representables.
- No se implementa guest editbox ni se omite callback fuente. Requiere nuevo
  build021 yprueba con las consultas de escritorio presentes.


## 2026-11-24 — 211: coordenadas del marco de ventana

-021 completa primerprobe; apertura manual005 recibeWM_NCHITTEST84/w0 con
  coordenadas del cursor enel marco yse detiene. No es unpuntero nativo.
- Se añade marshalling escalar bit-exacto para84 conw0 ylos mensajes SDK
  NCmouseA0..A9/AB..AD. No se confunden coordenadas conHWND ni se truncan
  valores64; campos negativos conservan signo32. Tests comprueban alias con
  valor deHWND, coordenadas negativas yrechazo fuera de32bits.
- Se conserva005 con sucompletion de fallo; build022 ypruebas pendientes.


## 2026-11-24 — 212: consulta de marco accesible

-022 completa primerprobe; apertura manual006 detectaWM_GETTITLEBARINFOEX33F
  conTITLEBARINFOEX nativa64. Handler438E9C devuelve2 ytablaWndProc33F
  apunta46DDA5: default sin leer buffer. Se conserva el fallo.
- Se añade33F/w0/lnoNULL al reenvío opaco de consultas nativas, igual que164.
  La estructura real nunca entra enmemoria guest; siguen rechazados otros
  esquemas. Test de capacidad/argumentos extendido; build023 pendiente.


## 2026-11-24 — 213: primera prueba visual lista para el usuario

- Build023 completa su primerprobe ydos aperturas del visor: X/Esc cierran con
  salida0,65Present fuente,alpha255,cleanup gráfico0 ycapturas idénticas
  a305d52858d6b7af1e94d0c6b6f207fd2b1805ba6f5b6847fa4d4e183dc06f29.
  Captura real observada enpantalla mediante computer-use; PNG lossless local.
- readable-intro-differential001 pasa3/3,65Present por caso, comandos0/14/255
  ymemoria limpia/sucia. Reproduce flujo x86 aislado con retornos/callbacks
  nativos registrados; hash EXE original intacto. No afirma paridadGPU7/9,
  título, gameplay, ni equivalencia literal de las diferencias ya aprobadas.
- Regresión final manual-preview-regression004:118Rust/0fallos/1ignorada.
  manual-preview-python002:15Python aprobadas. Storage:90.313GB bajo150GB.
- Acceso localINICIAR_PRUEBA_VISUAL.cmd apunta023. Launcher verifica hash,
  configura cada prueba con copias propias sinhardlinks,logsUTF8,captura nueva
  ycompletion incluso ante fallo. No modifica OG ni elimina historia.
- F4_CHECKPOINT.md,PROJECT_PROGRESS.json,guía yADR0003 se sincronizan: primera
  revisión visual del intro lista, VM congelada después del fundido, sinmenú,
  título ojugabilidad; F4permanece0/15 yglobal35/100. Criterios no cambian.
- Nuevo out/f4-startup/MANUAL_VISUAL_CHECKPOINT_20261124.json permite retomar.
  Desarrollo espera feedback visual del usuario. No hay publicación,descargas
  nuevas,ejecución delEXE original ni reanudación de limpieza histórica.


## 2026-11-24 — 214: feedback visual y visor1024x768

- Usuario confirma que se ve bien ysolicita1024x768. Autoriza referencia visual
  delarranque; advierte opening.mpg acelerado/audio dañado enWindows moderno,
  ausente enXP yno corregido mediante propiedades decompatibilidad. Se registra
  como anomalía de plataforma, no conducta fiel a reproducir.
- callback_probe añade tamaño explícito delvisor640x480/1024x768. Sólo después
  del fundido yconVMdetenida se redimensiona cliente, conservando centro ymarco;
  se consulta tamaño real yse rechaza discrepancia. PresentCOPY escala eltarget
  fuente640x480 acliente4:3 sin cambiar lógica,viewport,texturas opíxeles fuente.
- init_runner expone --manual-preview-size ymetadata de tamaño pedido; aot.rs
  declara capacidad delvisor enmanifiesto. Defaultdelharness sigue640x480.
- Validación yactualización delacceso pendientes. No se acredita título/jugabilidad.


## 2026-11-24 — 215: vídeo de referencia y validación del visor ampliado

- Reutilizado FFmpeg/FFprobe N-128100-gceb466cbcd-20261026 bajo tools compartido,
  sin descargas ni dependencia nueva delproducto. Entradas sólolectura: grabación
  delusuario yDATA/Movie/opening.mpg. Hashes/metadatos/capturas locales en
  out/references/startup-recording-20261124-001; archivo fuente no se copia.
- Vídeo67.450s/1080p60, pistaAAC silenciosa; títuloEx3v1.4.000. Usuario confirma
  Ex3/Ex3J equivalentes en su copia parchada. rbo.exe sigue siendo perfilbase.
- MPG96.017s; matching aproximado8/9 muestras sugiere aceleración≈2x
  (pendiente2.0162, residuo0.1803s). Muestra50s no fiable se conserva/rechaza;
  ajuste simple sensible aeseoutlier no se usa. Causa técnica aún sin demostrar.
- Nueva STARTUP_RECORDING_REFERENCE.md distingue observación,declaración ymeta
  saludableXP; no usa grabación silenciosa/acelerada como patrón deA/V correcto.
- Build024 pasa118Rust/0fallos/1ignorada. Visor1024 validado porGetClientRect
  yobservación deventana real: abertura1000ms ypruebaEsc, salida0,65Present,
  cleanup0, captura fuente640x480 conhasha305d528...idéntico albuild023.
- start_visual_test.ps1 admite -PreviewSize; default1024x768, conserva4:3.
  Builds históricos siguen accesibles con640x480 ysin añadir argumento nuevo
  que sus ejecutables no entienden. Acceso estable ycheckpoint se actualizan.


## 2026-11-24 — 216: entrega1024 yconservación de checkpoints

- Primer test delscript legacy detectó acceso aarrayNULL enmanifiesto antiguo;
  se ordena detección legacy antes de enumerar capacidades. Fallo001 conservado.
  Legacy640/test002 ybuild024 default1024/test003 pasan tras corregirlo.
- Actualizados accesoCMD,guía,F4_CHECKPOINT yPROJECT_PROGRESS conbuild024 y
  feedback positivo delusuario. La ampliación sólo se aplica después delfundido,
  mantiene4:3 yno cambia píxeles fuente (hashidéntico), lógica oassets.
- Checkpoint nuevoMANUAL_VISUAL_CHECKPOINT_20261124_1024.json conserva como
  antecedente elcheckpoint023, sin reemplazarlo. Registra casos reales yhash
  delscript invocado. Los grupos AOT fuente se contrastan contra023 alcerrar.
- ReferenciaEx3 yfallo deopening quedan documentados; rbo.exe es lapauta para
  futuras referenciasbase. Título/audio/jugabilidad ycriteriosF4 siguen pendientes.

- Cierre devalidación: grupos fuente generados idénticos a023 yhashes deinputs
  delbuild024 íntegros. Grabación/MPGoriginal sin cambios; cuatro aperturas
  registradas pasan con captura canónica idéntica ysin referencias gráficas
  pendientes.91.700GB lógicos bajo150GB. Ningún probe/compilador queda activo.


## 2026-11-24 — 217: recorrido fuente hacia el título del base

- Usuario solicita avanzar hasta título/menú para comparación ygrabación propias.
  Nuevo perfil title-frame prolonga init hasta439683, trasdraw fuente delestado2.
- Añade entradas revisadas de liberación deescena/intro, carga/actualización/draw
  detítulo ysu transición; roles descriptivos por dirección ysin fallback x86.
- CLI,generador,builder ysnapshots reconocen elperfil. Se conservan perfiles
  previos yelvisor aprobado024; title-frame todavía sin prueba manual ni aceptación.
- El primer probe expondrá funciones/contratos aún faltantes delrecorrido normal;
  no se alteran IDsdeescena ni se fabrica la imagen delmenú.


## 2026-11-24 — 218: copia de palabras en inicialización del título

- title001 detecta entrada439410 ya incluida: se elimina sólo elduplicado de
  selección, sin borrar evidencia. title002 identificaMOVSW en46B9A5.
- Generador proyectaMOVSW alcopy comprobado de2bytes; no cambia semántica de
  MOVSB/MOVSD. Test validaDF,flags intactos,REP0 yestado preciso alfallar
  después deiteraciones completas. Título aún no alcanzado ni aceptado.


## 2026-11-24 — 219: conexión del perfil de título aSession nativa

- title003/004 fallaban al inicio dehost: listado deperfiles deinit_runner aún
  omitía title-frame yseleccionaba NativeHost primitivo sin Session. Se añade
  la etiqueta; aún no se atribuye avance deescenas aesas corridas fallidas.
- callback_probe añade contexto acotado dePC/request a errores primitivos; no
  modifica respuestas ni permite servicios desconocidos. title005 repite ruta.


## 2026-11-24 — 220: todas las listas de selección delrunner sincronizadas

- title005 reteníaerror: reemplazo anterior había actualizado sólo la primera
  lista (memoria sucia), no la selección deSession más abajo. Se actualizan
  las doslistas restantes yse verifica explícitamente elbloque letreport.
- No se atribuye arranquevisual a003/004/005. Prueba real con006 pendiente.


## 2026-11-24 — 221: frontera real006 ycheckpoint por reserva

-006 compila yrecorreSession nativa; se detiene en45FF50 no traducida, caller
  401E6C. Primera frontera real de esteperfil después de corregir conexión.
  No llega amenú yno se genera aceptación/verification delprobe.
-119Rust/0fallos/1ignorada pasan en title-regression001; no son equivalencia
  ni aceptación del título. Funciones de título seleccionadas siguen sin validar.
- Se alcanzó reserva deuso confirmada mediante lectura real; no se guardan
  porcentajes niidentificadores. Se detiene implementación yse guarda
  TITLE_PROGRESS_CHECKPOINT_20261124_001.json conpróximo paso45FF50.
- F4_CHECKPOINT/PROJECT_PROGRESS sincronizados; título no listo,024 preservado,
  F4 0/15/global35/100. Knownlimit de metadata/visorTitleFrame registrado antes
  de cualquier entrega. Ningún cambio aOG,descarga,publicación o limpieza histórica.


## 2026-11-24 — 222: reanudación con nueva reserva y salida de advertencia

- Usuario autoriza reserva semanal5%; sigue reserva5h previa ysin informes deuso.
  Lectura real permite continuar; no se guardan datos decuenta.
- Seleccionado45FF50..45FF76, setter fuente delmodo desalida del fader; ningún
  cambio deIDs/alpha. Metadata devisor limitada nuevamente aIntroFrame.
- Preparación de007 tuvo error desintaxis enedición auxiliar yrepitió código
  previo sin setter; se conserva como intento no aceptado.008 usará selección
  corregida. No se anuncia capacidad devisor para TitleFrame.


## 2026-11-24 — 223: salida de advertencia y control de logos

-008 supera45FF50 yse detiene en467310 desde402075, entrada delaactualización
  deloslogos. Se seleccionan consultas/setters reales delfader global ysetter
  demodo deentrada altítulo46B820, conintervalos separados sin datos como código.
- Se usa cobertura deblocks delbuild para evitar duplicados. No se cambia el
  resultado de consultas, los contadores otransiciones;009 prueba siguiente ruta.


## 2026-11-24 — 225: intervalo completo delcomando de estados

- Inspección acotada inicial no alcanzóRET y010 repitió fallo anterior. CFG
  identifica122 instrucciones, rango4110E0..411242 concolas compartidas.
- Se selecciona intervalo completo comprobado, incluyendoZFUNC yALPHATEST/REF.
  Elrunner deorquestación abortará tras errores deedición para evitar repetir
  builds sin selección nueva.011 prueba estados reales delcomando.


## 2026-11-24 — 226: prueba alfa de los logotipos

-011 ejecuta el comando4110E0 y expone estado15=1, caller411212. Se admite
  habilitar/deshabilitar ALPHATEST y referencia0 además de127, conservando
  setters nativos y lectura de retorno. Otros valores siguen rechazados.
- Fixture SDK verifica los selectores por compilación y prueba ambos estados
  en x86/x64; esto comprueba contrato/readback, no equivalencia de píxeles.
- Se conservan todos los intentos anteriores; el visor024 no cambia.


## 2026-11-24 — 227: referencias alfa de ocho bits

-012 supera la habilitación y solicita ALPHAREF=1, caller41122E. Se admite
  el dominio0..255 de referencia alfa; valores fuera del byte se rechazan.
- Se comprueban por fixture SDK los256 valores y habilitación/deshabilitación
  en x86/x64, con lectura nativa. No se cambia el valor solicitado por la fuente.


## 2026-11-24 — 228: presupuesto para secuencia temporizada

-013 supera el comando alfa, pero agota128M instrucciones en45CACC durante
  la espera de arranque. La ventana mostró la advertencia; no se observó título.
  Intento de teclaZ con computer-use llegó después de desaparecer la ventana;
  no se afirma salto de intro ni entrada aceptada.
- TitleFrame usa presupuesto1.000M y guardia nativa de180s para la sesión
  completa, incluidas reentradas. No se cambia el reloj, los contadores fuente
  ni los perfiles anteriores. El manifiesto declara ambos límites.


## 2026-11-24 — 229: constructores auxiliares de sesión

-014 detecta constructores deSession auxiliares sin el campo deadline nuevo.
  Se mantienen sin plazo adicional (None) los fixtures de threads/stream, IME,
  DirectDraw e input; sólo el perfilTitleFrame activa180s. No se ejecutó014.
- Próximo015 vuelve a compilar y recorre el arranque con presupuesto ampliado.


## 2026-11-24 — 230: dependencias fuente del título

-015 muestra realmente el logotipo FrenchBread y llega a432570, caller4396DB,
  en la transición posterior a los logos. No llega al título ni reproduce MPG.
- Seleccionados31 helpers revisados de estado/carga/dibujo del título, métricas
  y raster de fuente, búsqueda de replays y temporizador de escena. Los saltos
  compartidos40D330/40E280 y46B800/4332D0 se separan en intervalos; no se
  incluye como código el espacio entre ellos. Direcciones y roles descriptivos
  quedan agrupados; selección aún no demuestra ejecución o fidelidad.
- Árbol estático y plan de selección se conservan en title-research001.


## 2026-11-24 — 231: multiplicación con resultado completo

-016 detecta IMUL de un operando en46B4A8, usado por el periodo del fondo.
  Se añade producto firmado completoEDX:EAX, conCF/OF según extensión de signo
  del resultado bajo. Los otros flags siguen la convención determinista anterior.
- Regresión cubre negativos, mínimo firmado, desbordamientos y borrado deCF/OF
  previos, mitad alta y registros ajenos. No cambia IMUL de2/3 operandos.


## 2026-11-24 — 232: checkpoint de trabajo activo

- F4_CHECKPOINT yPROJECT_PROGRESS distinguen reanudación actual de la parada
  histórica.015 muestra FrenchBread; título no alcanzado.120Rust/0fallos/
  1ignorada pasan en title-regression002.017 en prueba; no se atribuye éxito.
- Se mantienen pesos, aceptaciónF4 y visor024. No se publican datos de cuota.


## 2026-11-24 — 233: observación acotada del título preparada

-017 llega a45FC90 desde43258A; se selecciona su actualización de tiempo real.
- Visor admite corte439683, continúa MOV/RET fuente hasta ambas alphas255
  en escena2 y sólo entonces congela/amplía. Captura title-frame.bmp y snapshot
  de estado/recursos del título; siguen existiendo errores/límites explícitos.
- Se conservan ruta y captura de intro. No se actualiza el acceso del usuario: el
  título todavía debe alcanzarse y observarse antes de entregar una nueva prueba.


## 2026-11-24 — 234: cierre por reserva y checkpoint002

-018 llega al inicializador de película438560, caller4393D5; se observó Gravity.
  Los intentos físicosZ/Return no demostraron salto fuente al título y quedan
  conservados en title-skip-test001..003; no se simula entrada o ID de escena.
- Se alcanzó la reserva confirmada mediante lectura real: se detiene desarrollo,
  sin publicar porcentajes ni guardar identificadores de cuenta. No quedan
  procesos de compilación/probe activos. El usuario aún no tiene nueva prueba
  de título; se conserva el visor024 y sus semillas independientes.
- Validación final003:120Rust/0fallos/1ignorada;15Python pasan.697/697 hashes
  de inputs018, hash de EXE/manifiesto y rbo.exe fuente correctos.92.485GB lógicos
  bajo150GB. No se elimina ni publica material; no se descarga herramienta.
- Creados TITLE_PROGRESS_CHECKPOINT_20261124_002.json, validación y medición
  de almacenamiento locales; F4_CHECKPOINT/PROJECT_PROGRESS actualizados.
  ADR0005 registra alcance/readback alfa. F4 sigue0/15/global35/100.
- Pendiente: teclado adquirido/bindings reales, módulo de película, llegada a
  escena2 y verificación del visor de título antes de entrega manual.


## 2026-11-24 — 235: mantenimiento autorizado y protección previa

- Nueva limpieza autorizada expresamente; no reanuda F4. Git main sin commits,
 345 archivos propios respaldados y verificados en recovery-owned-before.zip.
- Inventario inicial92.486272GB,147463 archivos. Tests previos120Rust/0fallos/
 1ignorada y15Python aprobadas. Se registra SHA de contenidos antes de borrar.
- .cargo/config.toml deshabilita incremental también en invocaciones directas.
 Comparadores de identifier/modes retiran sólo copias frescas idénticas después
 de validación aprobada, reutilizando el diario de seed_storage; fallos conservan
 sus salidas. restore_maintenance_copy.py restaura C con SHA y copia independiente,
 rechaza rutas protegidas/enlazadas y no reemplaza destinos diferentes.
- Nuevas pruebas cubren restauración independiente, corrupción, rutas y enlaces.
 No se ha eliminado todavía ningún archivo; clasificación de candidatos en curso.


## 2026-11-24 — 236: ejecutor de limpieza por archivo

- clean_classified_files.ps1 admite sólo claseC: bibliotecas compiladas bajo
 out/.../target y rankings configuration-N de pruebas aprobadas. Exige SHA
 idéntico y canónico fuera del conjunto de borrado; valida todas las rutas
 absolutas antes de eliminar, rechaza enlaces y registra cada eliminación.
- Por defecto sólo verifica; Apply explícito, sin borrado recursivo. Bloquea
 compiladores/probes activos y cambios de tamaño/fecha durante la operación.
- Ningún EXE/PDB, fuente, manifiesto, checkpoint o variante única es elegible.


## 2026-11-24 — 237: clasificación B/C con regeneración disponible

- Manifiesto SHA completo147463 archivos/92.486GB; original183 archivos leído
 para verificar conservación posterior. Escaneo acelerado con lectores en
 paralelo, retomando hashes ya completados; sin cambios a material original.
- Plan B:4662 bibliotecas de registro/8.667GB con19 archivos.crate verificados
 por checksum, locks/manifiestos históricos y rustc1.100.0 disponibles.
- Plan C:112 bibliotecas idénticas/0.050GB y120 rankings/17.604GB, únicamente
 configuration-1/2 de resultados aprobados idénticos alconfiguration-0. Se
 conservan98 variantes, todos loslocal-config, semillas explícitas y fallos.
- clean_registry_artifacts.ps1 valida compilador, entradas y SHA por archivo;
 no admite bibliotecas propias ni originales, no borra carpetas completas.
- No hay cachés incrementales restantes. No se borran PDB/EXE ni librerías
 históricas propias únicas; restauración C y regeneración B quedan registradas.


## 2026-11-25 — 238: limpieza completada y parada

- B:4662 dependencias de registro retiradas; C:112 bibliotecas y119 rankings
 retirados netos. Una copia de ranking se restauró y conservó para validar
 recuperación independiente.98 variantes y183 originales mantienen hashes.
- Canónicos privados estables preservan copiasC aunque cambie una cachéCargo.
 Recuperaciones antes/ready/final, planes, diarios y resultados son locales.
- Revisión completa:142569 conservados,4893 ausencias clasificadas,1 metadato
 de caché regenerado; sin modificaciones inesperadas.1526 checks críticos pasan.
-120Rust/0fallos/1ignorada;17Python aprobadas/1omitida. Programa propio de
 regeneración sin conexión pasa; visor024 conserva imagen/escena/alpha/cleanup.
 Se preserva aserción fallida65vs67 y reevaluación por temporizadores separados;
 no se modifica juego ni aceptaciónF4 para justificar el resultado.
- MAINTENANCE_CHECKPOINT/STORAGE_POLICY y metadato de mantenimiento de progreso
 actualizados. No se cambian puntos, objetivos o estado detenido deF4. No hay
 nuevas eliminaciones pendientes, publicaciones ni descargas de herramientas.


## 2026-11-25 — 239: ejecutable para pruebas visuales del usuario

- Usuario asume todas las pruebas visuales; AGENTS registra la preferencia.
- visual_test_launcher.c y PRUEBA_VISUAL_RBO.exe invocan el wrapper existente
 de configuración aislada, visor024 en1024x768, con salida y resultados visibles.
- Compilado con GCC existente; cabeceraPE y SHA verificados. No se ejecutó el
 lanzador ni el juego; validación visual pendiente del usuario. Sólo muestra
 la advertencia inicial; título/película y jugabilidad aún no disponibles.


## 2026-11-25 — 240: acceso al recorrido de tres logos

- Usuario recuerda el avance hastaGravity. El visor024 anterior sigue disponible,
 pero se entrega PRUEBA_LOGOS_RBO.exe para ejecutar el build018 ya conservado.
- logo_test_launcher.c/start_logo_test.ps1 validan hashes, crean configuraciones
 independientes y registran salida/error. Se distingue el fallo conocido438560
 de otros fallos, preservando el codigo nativo. No se anuncia pelicula o titulo.
- Recorrido vivo mantiene640x480: ampliacion1024 del visor congelado no se aplica
 al bucle fuente sin adaptar su contrato de presentacion. No se modifica runtime.
- GCC compila, cabeceraPE/hash y sintaxisPowerShell verificados; ninguna prueba
 visual ni ejecucion del lanzador realizada por el asistente. Usuario valida.

## 2026-11-25 — 241: confirmación manual y mapa de película

- Usuario confirma tercer logo en build018; siguiente objetivo opening.mpg.
- map_opening_movie.py identifica por SHA el base, agrupa18 entradas y guarda
  dependencias/listados derivados únicamente en out/f4-startup/movie-map-20261125-001.
  Incluye inicio, configuración, consulta, liberación, GUIDs e indirectas COM
  no resueltas. No se confunde salto de cola con intervalo contiguo AOT.
- Ejecución estática del mapeador aprobada sin truncamientos; sin ejecutar
  original, nativo o reproductor. F4_CHECKPOINT registra resultado y límites.
- Runtime/build sin cambios: reproducción, sincronización audiovisual y paso
  al título siguen pendientes; no se asignan puntos por este mapa.

## 2026-11-25 — 242: integración experimental del opening para prueba manual

- A petición del usuario se integra reproducción normal de opening.mpg mediante
  Windows MCI MPEG, velocidad1000 y reloj/audio del sistema, en la ventana nativa.
  opening_movie.rs conserva el recurso original de sólo lectura, no convierte
  ni distribuye vídeo. No se abre un reproductor externo ni ejecuta código x86.
- aot.rs incorpora9 funciones de configuración/control de escena. Tres límites
  RBOMOVIE tipados sustituyen exclusivamente inicio/consulta/parada del módulo
  multimedia; no se afirma traducción literal de su implementación DirectShow.
  Se conservan selección de escena y controles fuente de salto. Finalización
  consulta estado/posición real, no un temporizador que finja terminar el vídeo.
- services.rs restringe la copia ANSI y reproducción a la ruta opening observada,
  mantiene ABI cdecl/stdcall y rechaza rutas ajenas. callback_probe.rs mantiene
  HWND nativo fuera de guest y libera préstamos antes de APIs con callbacks.
- build_initialization.ps1 añade BuildOnly: compila/copia/hash sin ejecutar juego.
  Intento001 detectó salto de cola hacia frontera tipada no incluida en destinos;
  generador ahora admite destinos importados explícitos.002 compila;003 incorpora
  estados de liberación/metadatos finales. No se elimina evidencia de intentos.
- start_opening_test.ps1/opening_test_launcher.c y PRUEBA_OPENING_RBO.exe entregan
  configuración independiente, log de fallos y SHA del vídeo. Acceso anterior a
  logos sigue intacto. No se inicia ninguna prueba visual por el asistente.
-63 pruebas propias Rust aprobadas (4 recomp/59 runtime), sin fallos; GCC y
  parserPowerShell aprobados. Compilación no demuestra reproducción, fidelidad
  audiovisual ni llegada al título; quedan a validación manual del usuario.
- Referencia de API: https://learn.microsoft.com/en-us/windows/win32/multimedia/mci-reference
  y /open, /put, /window. No se descargaron herramientas ni cambiaron puntosF4.

## 2026-11-25 — 243: función de mensajes ausente durante el opening

- Se leen dos fallos manuales del usuario:46C730 no traducida, caller439E18.
  Se conservan registros originales; stdout vacío no demuestra reproducción.
- Se revisan18 instrucciones de46C730..46C76F, sin indirectas pendientes: ciclo
  acotado de mensajes con salida WM_QUIT. aot.rs incluye la función en el perfil
  title-frame; no se modifica reproducción ni se desactivan protecciones.
- Nuevo candidato opening004 mediante BuildOnly, sin iniciar ventana/reproductor.
  Wrapper se actualiza al candidato después de comprobar EXE/entradas/semillas.
  F4_CHECKPOINT registra la causa observada; aceptación audiovisual pendiente.

## 2026-11-25 — 244: comparación temporal y candidato con película decodificada

- Usuario confirma que opening004 reproduce vídeo acelerado y aporta dos MP4.
  Caution japonés/inglés distinto por parche: no se registra como regresión.
- Análisis sin abrir juego: fuente96.0174s; referencia108.082s totales, nativo
  66.45s totales. Correlación de envolventes de audio estima1.02x en referencia
  y2.02x en nativo, con inicios aproximados11.6/17.8s. No confundir duración
  total del MP4 con duración del opening. Evidencia local en movie-comparison001.
- El encabezado de secuencia MPEG ya indica29.97fps; no se parchean encabezados
  ni se usa velocidad0.5 como compensación. La causa interna de MCI no está
  demostrada. Se evita experimentalmente su ruta de decodificación MPEG.
- FFmpeg existente prepara AVI RGB24/PCM,2878 cuadros,96.029267s y2.670GB.
  Hash de TODOS los fotogramas decodificados y PCM coincide con fuente: no hay
  recompresión con pérdidas. OG mantiene hash registrado en la prueba del usuario.
- prepare_opening_clock.ps1 documenta/regenera el recurso bajo out con reserva
  de3GiB y sin sobrescritura. Cache compartida inmutable en opening-clock-asset001;
  se referencia desde configuración independiente, no se duplica por cada prueba.
- lib.rs acepta referencia explícita opening-asset.path sólo a AVI externo aOG
  con firmaRIFF/AVI; opening_movie.rs elige avivideo para ese recurso. Es un
  workaround de presentación paraF4, no un formato final/distribución del juego.
- opening005 compilado con BuildOnly; entradas/EXE verificadas y parsersPS pasan.
  Wrapper actualizado; no se inicia reproducción nativa por el asistente. Se
  desconoce todavía si el controladorAVI corrige la velocidad en esta máquina.
- Prueba004 también revela fallo posterior de wsprintfA desde46B6FB; permanece
  separado de la anomalía de velocidad y pendiente del trabajo hacia título.
  Sin puntos nuevosF4, descargas de herramientas ni cambio de lógica del juego.

## 2026-11-25 — 245: fallo de arranque de película preparada en005

- Usuario informa que no apareció opening. Registro opening-20261125-123605-
  45de3ea8 confirma "Movie stopped before its end" sin posición/duración.
  No se atribuye el fallo a tamañoAVI, códec o tiempo de inicio sin evidencia.
- opening_movie.rs mantiene el mismo AVI verificado pero usa mpegvideo en lugar
  de avivideo. El componente local mciqtz32.dll se identifica como DirectShow MCI
  Driver10.0.26100.1; soporteAVI documentado en Microsoft DirectShow. El cambio
  es candidato, no prueba de reproducción ni de corrección de velocidad.
- PLAY asíncrono admite hasta2s de arranque detenido en posición0; no acepta
  parada intermedia como EOF ni fabrica fin de película. Diagnóstico registra
  duración/velocidad solicitada, posición y tiempo real al detenerse/finalizar.
- Prueba propia de política de parada:1pasa/0fallos, no llama reproductor ni
  crea ventanas. opening006 compilado mediante BuildOnly; acceso manual sigue
  PRUEBA_OPENING_RBO.exe, actualizado después de verificar entradas y EXE.
- AVI original preparado se reutiliza sin recodificar ni copiarlo por sesión.
  OG intacto, ninguna prueba visual del asistente, sin avance por hitos F4.
- Referencia: https://learn.microsoft.com/en-us/windows/win32/directshow/supported-formats-in-directshow

## 2026-11-25 — 246: opening aceptado y referencia de menús del usuario

- Usuario valida reproducción correcta del opening006. Registro123944-0e553faa
  confirma fin96035ms en96109ms reales. Se documenta aceptación manual acotada.
- Usuario distingue menú base (Start Game/View Ranking/Exit) y expansiones
  (Normal mode/Arena mode/Utility/View Ranking/Exit). F4_CHECKPOINT conserva la
  referencia sin confundirla con opciones ya ejecutadas por la recompilación.
- Último proceso sigue fallando en formato wsprintfA, caller46B6FB, después de
  película. Título/menú nativo todavía sin aceptación. No se modifica código,
  configuración, métricas de fase ni instalación original.

## 2026-11-30 — 247: controles solicitados para las próximas pruebas

- Usuario fija W/S/A/D y Numpad4/5/6/1 para Weak/Strong/Guard/Special.
  F4_CHECKPOINT registra las ocho acciones y distingue teclado numérico de fila
  superior. No se inventan funciones Confirmar/Cancelar ni controles de otros
  jugadores.
- Revisados scripts de configuración y host local: hay contrato KeyConfig.cdt
  de328bytes y desvío al directorio aislado. Orden/tipos de acciones todavía por
  verificar antes de generar la configuración solicitada, sin escribir OG.
- Cambio documental, sin ejecución de juego, nuevos builds o tests visuales.
  El perfil solicitado todavía no está aplicado al ejecutable de prueba006.

## 2026-11-30 — 248: candidato de título y navegación base con perfil local

- Usuario autoriza continuar hasta menú. Se revisa46B6D0: fallo posterior al
  opening proviene de wsprintfA DemoReplay%02d.rep. services.rs/lib.rs añaden
  formato acotado0..6, cdecl, resultado exacto/NUL, rechazo de alias/overflow.
- aot.rs añade14 funciones fuente de menú/cursor/fade/sonido y lowercase; conserva
  direcciones y agrupación. Aristas estáticas no equivalen a ejecución aprobada.
- init_runner.rs.txt añade --live-menu sólo para title-frame. callback_probe.rs
  mantiene sesión300s, continúa más allá del primer dibujo y permite cierreX
  como salida del harness. Otras sesiones conservan comportamiento; inicializadores
  de pruebas/hilos en cinco módulos actualizados con modo manual desactivado.
- prepare_manual_controls.py genera perfilKeyConfig local328bytes paraP1 con
  teclas solicitadas; conserva novenoQ fuente, P2/P3 sin asignar en esta prueba.
  start_menu_test.ps1 y menu_test_launcher.c crean acceso PRUEBA_MENU_RBO.exe.
- Intento001 detecta campos nuevos de Session omitidos en inicializadores de
  otros módulos: corregidos.002 compila; auditoría detecta consulta de sonido
  pendiente4177F0, incluida en003. Se conservan intentos/EXEs históricos.
-64 pruebas propias (4 recomp/60 runtime) pasan sin fallos; tests host compilan
  con --no-run. ParserPowerShell y GCC pasan sin abrir juego ni visor. F4_CHECKPOINT
  registra alcance/controles y nueva prueba manual. Sin cambios OG o puntos F4.

## 2026-11-30 — 249: evitar fallo al mover la ventana de prueba

- Registro menu-20261130-002828-a03d67ae falla por mensaje0112 con w=F012:
  WM_SYSCOMMAND/SC_MOVE, no peticiónSC_CLOSE. Se conserva el registro original.
- callback_probe.rs admite coordenadas32 de SC_MOVE/SC_SIZE y WM_MOVE/WM_SIZE
  como escalares, aun si coinciden numéricamente con un HWND. WM_MOVING/SIZING
  conservan RECT sólo en NativeFrame y exponen identidad opaca al guest; captura
  cambiada conserva HWND nativo. Ningún puntero64 se trunca para hacerlo pasar.
- Sesión manual ignora redimensionado/maximización mientras su cliente debe
  seguir640x480. Mover sigue ruta de fuente/DefWindowProc; la X continúa cerrando
  el harness. No se anuncia resize dinámico o compatibilidad de minimización.
- Una prueba propia pasa sin abrir ventanas: comandos/coords positivos/negativos,
  alias con HWND, rechazos64bits/comandos ajenos, RECT opaco y cambio de captura.
-004 compila;005 contiene también transiciones de captura y coordenadasWM_MOVE.
  Se actualiza el acceso del menú tras verificar fuentes/EXE. Prueba manual pendiente.
  Sin ejecución de juego, cambios OG, limpieza ni incremento de puntosF4.
- Esquemas: https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand,
  https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-moving y /wm-sizing.

## 2026-11-30 — 250: launcher único, escala de presentación y diagnóstico gráfico

- Usuario pide acceso estable, resolución/controles, nombre RBO-Native y reporta
  fallos de menú/salto; confirma Numpad4. Se guarda recuperación propia local
  antes del cambio sin material original ni binarios generados del juego.
- rbo_launcher.c/ps1 y build_launcher.ps1 crean RBO-Native.exe en raíz. GUI
  WinForms con selector de tamaño y8 teclasP1; guarda settings.json local.
  set_current_build.ps1 valida candidato y actualiza puntero; run_current_test.ps1
  usa ese puntero y conserva preferencias/configuración independientes por sesión.
- lib.rs carga tamaño local; GetClientRect guest sigue640x480; d3d_targets valida
  rectángulo fuente y escala sólo cliente/Present. Vídeo usa cliente real. Fuente,
  viewport y lógica no se amplían. CreateWindow conserva título ASCII RBO-Native.
- prepare_manual_controls.py admite perfil externo validado. MapVirtualKey4
  convierte teclas/extendidas aDirectInput. P2/P3 siguen desactivados en este test.
- draw_surfaces/textures implementan fill0 para texturas modernas con Lock/Unlock
  y comprobación de paso/dimensiones. Diagnóstico gráfico incorpora servicio,
  objeto ycaller; no se omiten fallos ni se devuelven éxitos para objetos ajenos.
- Prueba propia de fill0 sin UI pasa, incluido padding/HRESULT/liberación. Primer
  intento de test corrige ruta de módulo; se guardan ambos logs.64 tests de
  runtime/recomp pasan. Perfil personalizado y scans inválidos comprobados;
  ValidateOnly prueba mapeoPS sin Forms. GCC/parsersPS y compilaciónAOT pasan.
- No se abre launcher, ventana, visor ni juego por el asistente. Menú/salto y
  escala visual pendientes. Dos registros recientes sin error siguen en escena8;
  no se confunden con los fallos gráficos posteriores al opening. LAUNCHER.md y
  F4_CHECKPOINT registran alcance. Sin borrados, publicación o progreso inventado.

## 2026-11-30 — 251: ruta WM_MOVE pendiente al aplicar resolución del launcher

- Usuario informa que candidato unificado001 no llega aCaution. Log
  menu-20261130-010047-676ed8ab identifica destino415E60 no traducido,
  caller438DB8. Se revisa tabla fuente: mensaje3/WM_MOVE entra438D9A;
  primera presentación cambia tamaño/posición y activa esa ruta antes dePresent.
- aot.rs añade415E60 (getter de handle) y46C370 (posicionar ventana auxiliar
  y foreground). No se omite WM_MOVE ni se fuerza retorno de éxito.
- services.rs/callback_probe.rs añaden SetForegroundWindow con ABIstdcall4,
  sólo HWND principal propio y resultadoBOOL real, sin préstamo durante callback.
  GetWindowRect/SetWindowPos siguientes ya tienen fronteras seleccionadas.
- unified-launcher002 compilado con BuildOnly y conserva candidato fallido001.
 64 pruebas runtime/recomp sin fallos; entradas/EXE a verificar antes de seleccionar.
  Launcher raíz no requiere recompilarse ni crear otro acceso; sólo cambia puntero.
- Ninguna ejecución de juego/GUI por asistente. Arranque aCaution, resolución,
  menú y salto siguen pendientes de nueva prueba manual. OG sin modificaciones.

## 2026-11-30 — 252: callback de texto pendiente al preparar título

- Usuario confirma que1024x768 y1280x720 llegan al opening; meta continúa menú.
  Logs010557-3b5c912b/010818-9ffd77ba fallan en40EC60, caller40EB96; uno registra
  fin de película96035ms en96155ms. Se conserva aceptación limitada del usuario.
- Se revisa40EC60..40EC97 (21 instrucciones): límite/NUL/backslash/CRLF y avance
  del cursor.40EB67 guarda su dirección y el rasterizador la llama indirectamente.
  aot.rs registra el cuerpo en font_raster sin simular texto o crear un menú propio.
- Auditoría estática ampliada a punteros de código:138funciones revisadas; sin
  candidatos de puntero sin traducir dentro de este recorrido. Persisten tres
  destinos CRT de terminación/localización sin prueba de ejecución; no se declara
  cobertura total. Tabla del base verificada [0,7,2,-1]: Start/Ranking/Exit.
- title-text-20261130-001 compila con BuildOnly. static-title-audit.json conserva
  aristas y límites. Se actualiza sólo puntero del launcher después de verificar
  fuentes/EXE; se conservan resolución/teclas y candidato anterior. Sin ejecución
  del juego/GUI por asistente, publicación, cambiosOG o puntos por compilar.

## 2026-11-30 — 253: título aceptado, activación de ratón y sonidos del menú

- Usuario confirma menú y saltoCaution, reporta navegación/arrastre bloqueados y
  consulta fronteraF4/F5. F4_ACCEPTANCE acepta sólo título5/5: F4=5/15, global40,
  jugabilidad0. Se actualizan estado de planificación y métricas por criterio
  existente, sin conceder puntos de otros entregables por funciones/tests.
- Log011519-f365182a falla en WM_MOUSEACTIVATE0021; callback_probe.rs conserva
  parentHWND nativo y LPARAM hit-test/mensaje escalar, sin truncar punteros.
- Log011754-4d11a93b falla Play0, caller417799. services/dsound_session añaden
  PlaySoundBufferOnce y preservan variante histórica de loop1. NativePlay usa
  flags reales0/1 y devuelveHRESULT; no silencia ni repite indefinidamente SFX.
- Comparador de referencias acepta ambos contratos sin modificar trazas antiguas;
  no se ejecuta comparador con juego ni se afirma nueva equivalencia x86.
- Tests propios:65 runtime/recomp pasan; host valida mensaje yABI dePlay con
  vtable falsa, sin ventana/dispositivo de audio. menu-input001 compilado sólo;
  actualizar puntero tras verificar fuentes/EXE. No pruebas visuales del asistente.
- F4 continúa para menú usable/estabilidad. F5 comienza con selección/carga y
  primera sección jugable; primer nivel es hito, no condición para empezarF5.

## 2026-11-30 — 254: ventana fija al tamaño elegido y WPARAM de movimiento

- Logs013229-44eab255/013250-dea14cbd fallan en validación move/size. El error
  previo no incluía parámetros, por lo que no se afirma su valor observado.
  Revisión Microsoft WM_MOVING: wParam no se usa, no exige cero. Se retira esa
  condición incorrecta, incluyendo el test que la asumía; valores anchos se
  mantienen opacos, no se truncan. WM_SIZING conserva validación de borde y añade
  parámetros al error. Fuente: https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-moving
- Usuario exige tamaño fijo y confirma que es el elegido en launcher. Se retiran
  WS_THICKFRAME/MAXIMIZEBOX en sesión manual, ajustando marco a cliente lógico
  inicial640x480. Tras primerPresent se fija cliente elegido: MINMAXINFO y
  WINDOWPOS nativos limitan dimensiones sin cambiar posición/z-order. El puntero
  de esas estructuras permanece nativo. No se amplía render640x480 ni se fuerza
  posición de la ventana. Cambio de tamaño sólo al reiniciar desde launcher.
- menu-move001 compila con cambio de WPARAM; se conserva sin seleccionar como
  final. fixed-window001 incluye requisito nuevo. Dos tests propios sin ventana
  pasan: valores reservados/no cero, HWND64 opacos, bordes válidos, tamaño fijo,
  posición/z-order/flags preservados y SWP_NOSIZE. Compilación sin ejecutar juego.
- Usuario aclara que1024x768 proviene de RBOEx3Config(J), no del configurador
  identificado para base. Se verifican estáticamente etiquetas640/800/1024 en
  Ex3. Eso no demuestra que Ex3 renderice internamente a1024: trazado pendiente.
  La afirmación640x480 se limita a nuestro pipeline actual; no es máximo probado
  de todas las versiones originales. Configuradores originales sólo se leen.
- Se mantiene RBO-Native.exe y preferencias. Sin descargas, publicaciones,
  limpieza ni nueva aceptación de estabilidad/jugabilidad por compilar.

## 2026-11-30 — 255: navegación/arrastre aceptados y salida común del título

- Usuario valida arrastre sincrash yW/S en menú, pero StartGame/Ranking fallan.
  Logs014527/015251 coinciden:46BB30 no traducida, caller439445. Se identifica
  salida compartida previa a ambas pantallas, no fallo de configuración del usuario.
- aot.rs añade liberación de título46BB30 y fondo46B570; el resto de llamadas
  de esa liberación ya estaba registrado. Cuerpos fuente se mantienen locales.
- Rutas fuente separadas documentadas: StartGame estado4, Ranking estado3. Recorrido
  parcial de150funciones/frontera45 guardado bajoout; no es cobertura ni permiso
  para generar automáticamente rangos que incluyan tablas o saltos de cola.
- menu-release001 es compilación preparatoria, sin juego/GUI. No se reemplaza
  candidato validado fixed-window001 por otro que todavía tiene entradas siguientes
  no traducidas. No se pide repetir una prueba que se sabe incompleta.
- F4_CHECKPOINT/progreso registran navegación y arrastre confirmados. F4 sigue5/15:
  otros criterios completos aún sin aceptar; no hay puntos de jugabilidadF5.
- Verificación final: compilación terminada; SHA del ejecutable y de 89 entradas
  propias y 638 fuentes generadas coinciden con el manifiesto. Resultado local en
  `out/f4-startup/menu-release-20261130-001/build-only-validation.json`.
  Pasan 69 pruebas sin interfaz: 4 unitarias del recompilador, 4 de integración
  sintética y 61 del runtime. No prueban visualmente la transición del juego.
  F4_ACCEPTANCE actualiza el feedback sin otorgar puntos adicionales.

## 2026-11-30 — 256: mantenimiento de almacenamiento y conservación de fallos

- El usuario cambia la prioridad a limpieza; se pausa la implementación de las
  pantallas posteriores al menú. No se inicia el juego ni se cambia el candidato
  seleccionado en el launcher.
- Inventario inicial: 68.547536518 GB lógicos y 154036 archivos. Git no tiene
  archivos rastreados ni commits; los archivos propios están sin seguimiento.
  Recuperación local verificada: 368 archivos propios, 4222442 bytes, en
  `out/maintenance/20261130-cleanup-003/owned-before.zip` y manifiesto SHA-256.
- Se conservan el ejecutable activo, las preferencias, las semillas y los fallos
  recientes mediante un registro de 21 rutas esenciales. Se registran hashes de
  archivos grandes y de la instalación original antes de intervenir.
- Se crean `scripts/compact_evidence.py` y pruebas de mantenimiento. Compresión
  NTFS normal, sin extracción ni cambios de contenido/rutas, con SHA-256 antes y
  después y diario por archivo. Las configuraciones siguen independientes.
  `STORAGE_POLICY.md` documenta alcance, restauración y límites de tamaño lógico.
- Antes de intervenir pasan 69 pruebas Rust y 10 Python de mantenimiento; una
  prueba adicional de enlaces simbólicos se omite por falta de permiso de Windows.
  La prueba de compresión comprueba integridad, rutas protegidas y mutabilidad.
- Operación en curso: sólo se retirarán bibliotecas estáticas idénticas con copia
  privada conservada y receta de restauración. No se eliminan evidencias únicas,
  rankings, ejecutables, símbolos, DLL, fuentes ni registros de fallos.
- Cierre técnico: no aparecieron duplicados adicionales de bibliotecas estáticas
  independientes. No se eliminó ningún archivo. Se comprimieron 3940 archivos
  físicos, correspondientes a 4404 rutas por alias inmutables preexistentes de
  Cargo. Ahorro bruto verificado: 45609460994 bytes en disco. No se crearon enlaces.
- Se preservan las 537 rutas de TARanking.sav y sus 100 variantes únicas, las
  21 rutas esenciales del checkpoint y los 183 archivos originales sin cambios.
  Los 14 directorios de salida indicados heredan compresión para archivos nuevos.
- Pasan después 69 pruebas Rust y 11 Python; una prueba de enlaces simbólicos se
  omite por permisos. Las pruebas no abren el juego. Todos los planes y diarios
  de compresión están completos y cada archivo intervenido conserva su SHA-256.
- La revisión automática rechazó retirar la fixture temporal propia, también
  usando su ruta literal exacta, sin explicar más que «blocked by policy».
  Se conserva su contenido regenerable (147456 bytes en disco) y su receta;
  no se reintenta eliminarla por otro mecanismo.

## 2026-11-30 — 257: preferencias de almacenamiento actualizadas

- El usuario retira el tope fijo de 150 GB y la prohibición de informes de uso o
  avisos cada 30 minutos. Esto no solicita crear ni reactivar una automatización.
  Añade mantener la carpeta lo más ordenada y liviana posible.
- AGENTS.md y STORAGE_POLICY.md registran la preferencia. Siete scripts dejan de
  recorrer todo el proyecto y comparar contra 150 GB; comprueban espacio libre
  real del volumen para la operación (1 GiB en probes, 3 GiB al preparar vídeo).
  Se conservan las validaciones de rutas, hashes, copias aisladas y fuentes.
- Se verifica sintaxis de los siete scripts sin ejecutar sus juegos o ventanas;
  cero errores. No se modifica ni recompila el ejecutable seleccionado del juego.

## 2026-11-30 — 258: continuación de la transición Start Game

- Se reanuda desarrollo después de la limpieza, desde el título y navegación
  confirmados. Se conserva la instalación original en lectura y la validación
  visual exclusivamente a cargo del usuario. View Ranking mantiene ruta pendiente.
- `aot.rs` incorpora selección adicional de intervalos para inicializar, cargar,
  actualizar, dibujar y liberar la escena de Start Game. Los metadatos de dirección
  y nombres propios provisionales están en `start_scene_ranges.rs`; cuerpos Rust
  derivados, imagen y desensamblados permanecen bajo `out` ignorado.
- Análisis estático local en `start-game-analysis-20261130-001`: recorrido de
  llamadas y saltos, tablas con límites/remapeos comprobados, separación de huecos
  y entradas entre fragmentos. Se excluye 0x404040: es una máscara de color en OR,
  no un callback. No se convierten literales ejecutables en callbacks aceptados.
  Cero saltos indirectos sin tabla resuelta en ese recorrido no demuestra que se
  conozcan todos los destinos de llamadas indirectas ni que el juego funcione.
- El generador reúne errores de todos los intervalos antes de escribir un build,
  permitiendo resolver operaciones faltantes sin crear carpetas parciales por
  cada error. Se conserva el fallo explícito ante operaciones no implementadas.
- Runtime/numeric-x87 añaden aritmética entre registros extendidos con orden de
  operandos, POP y PC/RC, FABS, FXCH, comparaciones, cargas/almacenamientos de doble
  precisión, operaciones con enteros y FPATAN. Son helpers fijos compilados que
  guardan/restauran el entorno host; no ejecutan bytes x86 del juego. Se conservan
  límites de operandos finitos y controles admitidos; no se declara x87 completo.
- `machine.rs` añade STOSW con conteo/dirección/fallo por iteración, y valida los
  ocho bytes de destino antes de consumir el registro en FSTP m64. Pruebas propias
  verifican precisión/rounding, excepciones, preservación del entorno, orden de
  operandos, TOP/POP, destino inválido y estado exacto tras un fallo de escritura.
- Se añaden dos formatos CRT exactos: tres hojas skill_name01..03 y quince rutas
  chr_data01..15. Se conservan cdecl, NUL, controles de memoria y rechazo de otros
  formatos. Formar un nombre de guardado no autoriza escribir la copia original.
- `run_current_test.ps1` registra el objetivo de prueba del candidato y muestra
  instrucciones de Start Game cuando la selección indica `test_goal=start_scene`.
  Conserva ajustes y launcher único; no se abre automáticamente.
- Pasan 79 pruebas sin UI: 5 unitarias del recompilador, 4 de integración sintética,
  67 de runtime y 3 numéricas. Construcciones sólo con `-BuildOnly`; ninguna prueba
  visual ni de jugabilidad se acepta por compilar. No se añaden puntos de fase.
- Candidato seleccionado: start-scene-20261130-003, SHA-256 del runtime
  dcd8feaa8d26472d0ba604607296fe3df5a1b0360a22faa9a4f0f38e02926d83.
  Verificados 90 entradas propias, 2044 fuentes generadas, cinco segmentos de
  imagen, lock y apertura preparada. Cero destinos directos faltantes en el
  recorrido analizado; 112 tablas tienen descriptor de límites/remapeos revisado.
- set_current_build.ps1 admite TestGoal y guarda start_scene en la selección.
  Se respalda la selección anterior en la carpeta de análisis; launcher raíz y
  preferencias conservan sus hashes. Se preparan copias independientes de las dos
  semillas. El usuario debe verificar Start Game; View Ranking no se anuncia listo.
- F4_CHECKPOINT y PROJECT_PROGRESS registran prueba pendiente. F4 sigue 5/15 y
  global 40/100; F5 tiene traducción inicial en curso y 0 puntos aceptados.

## 2026-11-30 — 259: fallo de Start Game en el lector FOB

- Usuario aclara la correspondencia de los dos registros nuevos: 132958-b31f6600
  es Start Game (4288E0, caller428CD4); 133044-5a35638c es View Replay (451440,
  caller439319). Se corrige la atribución inicial basada sólo en el último registro.
  Comprobación de tablas guardada como menu-routing-check.json; no se ejecuta x86.
- aot.rs/start_script_ranges.rs añaden lectores invocados directamente desde el
  intérprete existente 428AA0, sus tablas y dependencias. Se amplía la auditoría a
  las llamadas de ese cuerpo anterior: recorrer sólo intervalos nuevos no bastaba.
  Los análisis y cuerpos fuente permanecen locales bajo out.
- Se implementan JECXZ y REPE CMPSB; prueba de contador cero, sin lectura de flags,
  sin decremento de ECX, comparación en ambos sentidos y fallo preciso de memoria.
  REPNE CMPSB no admitido sigue fallando explícitamente. CMPSD conserva sus reglas.
- Pasan 81 regresiones propias y ocho casos del lector AOT con datos sintéticos,
  sin solicitudes host, gráficos, audio, bucle de juego ni instrucciones originales.
  Se verifica avance del cursor, valores de retorno y pila. No se declara equivalencia
  de todo FOB ni jugabilidad por estos casos de pila de argumentos vacía.
- Se construye sólo BuildOnly start-script-20261130-001, SHA-256
  09f879d903e6a95279f334538e2243efe0d519c65dc0bc6d83a8de4d8350c943.
  Manifiestos verifican 91 entradas propias, 2344 generadas, cinco segmentos,
  lock y ejecutable. Se conserva el opening y se copian dos semillas sin enlaces.
- El mismo launcher selecciona el candidato, conserva preferencias y su EXE raíz.
  Las instrucciones se centran en Start Game sin confundir nombres de otras opciones.
  View Replay queda pendiente por separado. F4_CHECKPOINT/PROJECT_PROGRESS conservan
  los puntos aceptados y registran la nueva prueba manual pendiente.
- AGENTS.md corrige la preferencia del usuario: no informar uso de Codex salvo
  solicitud explícita. No se reactivan avisos automáticos.

## 2026-11-30 — 260: operandos IEEE en la transformación gráfica

- La nueva prueba de Start Game, menu-20261130-135105-a9e88d29, supera el destino
  faltante del lector y se detiene en 40FEEF, FMUL m32 de una transformación.
  El helper rechazaba el multiplicador por ser subnormal, infinito o NaN. El
  registro anterior no conserva sus bits: no se atribuye a una clase concreta
  ni se descarta un problema previo en el estado de la matriz.
- numeric-x87 admite esos operandos en aritmética con todas las excepciones
  enmascaradas, ejecutando instrucciones fijas compiladas, no bytes originales.
  Conserva codificación extendida canónica, PC/RC y entorno host. Las operaciones
  trigonométricas mantienen sus límites; no se declara x87 completo.
- Runtime preserva flags DE/IE y payloads al cargar m32, propagación mediante
  suma y almacenamiento, y comparación no ordenada enmascarada. No convierte los
  valores a cero, no los limita y no cambia resultados para forzar una imagen.
- Machine/aot añaden diagnóstico de los primeros 16 operandos especiales de FMUL:
  PC, dirección, bits m32/ST0 y control. Una restricción restante incluye dirección
  y bits en el error. La traza queda local en native-errors.log, sin volcar memoria.
- Pasan 83 pruebas sin interfaz, incluidas subnormales, infinitos, NaN de señal,
  propagación y flags bajo tres precisiones y cuatro redondeos, y conservación
  del entorno host incluso con excepciones enmascaradas. Se amplían pruebas que
  antes exigían rechazar estos casos: ahora se comprueban los resultados IEEE.
- Nuevo candidato preparado sólo con BuildOnly; verificación visual pendiente.
  No se modifican originales, controles, resolución ni launcher raíz. View Replay
  sigue siendo una ruta separada pendiente; no se añaden puntos de fase.
- Launcher seleccionado: start-ieee-20261130-001, SHA-256
  8ec8a763799365a4f23f2ffcd62ec4c72986fad648ab69d9159e8a64db33110c.
  Se verifican 91 entradas propias, 2344 fuentes generadas, cinco segmentos de
  imagen, lock y ejecutable. F4_CHECKPOINT y PROJECT_PROGRESS registran el nuevo
  fallo y la prueba pendiente sin atribuir una clase exacta al operando no registrado.

## 2026-11-30 — 261: capacidad de identificadores gráficos

- menu-20261130-140443-3c08e55e supera FMUL y se detiene al agotar 64 identidades
  COM del runtime. La traza revela m32=00050005 en la matriz; ese patrón subnormal
  no se reemplaza. Su procedencia y la corrección de la imagen siguen pendientes.
- com32.rs conserva los primeros 64 identificadores y todas las vtables en sus
  direcciones anteriores. Añade un banco separado de 4032 celdas en 76010000:
  capacidad total 4096, aproximadamente 16 KB para identidades, sin asignar por
  ello texturas nativas. Se conserva límite finito y rechazo fuera de rango.
- Se implementa la conversión inversa dirección/índice para ambos bancos y se
  actualiza el reciclaje explícito existente de audio. No se reciclan objetos
  activos ni se cambia aquí la política de liberación de superficies/texturas.
  Si se vuelve a agotar, el error incluye asignaciones, reutilizables y recursos
  gráficos registrados para distinguir capacidad de un crecimiento inesperado.
- Prueba de las 4096 direcciones: unicidad, lectura/escritura, ida/vuelta del
  índice, límites y vtables protegidas. Una prueba host sin ventanas ni recursos
  nativos verifica agotamiento, reciclaje explícito de un identificador del banco
  nuevo, borrado de vtable y rechazo de reciclaje duplicado o de una vtable.
- Pasan 84 regresiones de recompilador/runtime/numérico y una prueba host aislada.
  La compilación de candidato usa BuildOnly; la imagen del juego la verifica el
  usuario. No se modifican originales, ajustes ni launcher raíz ni puntos de fase.
- Seleccionado start-com-20261130-001, SHA-256
  ece6b194362cdf23c39103f1cd3853283ed684bd7753aa4502848f78319213fe.
  Se verifican 91 entradas propias, 2344 generadas, cinco segmentos, EXE/lock y
  opening; dos semillas independientes. Checkpoint y progreso registran el límite
  encontrado, el patrón de matriz sin sustituir y la nueva prueba pendiente.

## 2026-11-30 — 262: división de resultados fraccionarios en Start Game

- La prueba menu-20261130-142104-7494b120 supera el límite COM anterior y falla
  en FIDIV 4600E8, retorno 460129. La rutina de interpolación 4600D0 multiplica
  antes de dividir; fidiv32 sólo admitía el historial de una carga entera.
- crates/rbo-runtime/src/x87.rs conserva la ruta racional para enteros y añade
  la operación extendida ya verificada cuando ST0 tiene historial fraccionario.
  El divisor i32 se amplía exactamente y la división redondea una sola vez bajo
  PC/RC. No se convierte a f64, no se omite la transición ni se altera su fórmula.
- Pasan 85 regresiones. La cobertura añadida comprueba orden, signo, cero,
  división por cero enmascarada, TOP y rechazo sin mutación de controles aún
  no soportados. Se comprueba también 1/3/3 sin perder el historial fraccionario.
- Un programa local aislado compila sólo la interpolación Rust y la conversión
  CRT seleccionadas, usando cinco entradas sintéticas con resultados esperados:
  0, 70, 100, 29 y -170. Verifica pila cdecl, FPU vacía y cero solicitudes host.
  No inicia ventanas, bucle de juego, gráficos, audio ni instrucciones originales.
  Fuentes/datos derivados y resultados permanecen ignorados bajo out.
- Nuevo candidato start-fidiv-20261130-001 preparado con BuildOnly, SHA-256
  ac9043938e9b85a686395863cc3019e69528614eb86f9aa25cf740ed53e04260.
  Se verifica la integridad antes de seleccionarlo en el mismo launcher; se
  conservan preferencias, evidencias anteriores y copias independientes de semillas.
- F4_CHECKPOINT y PROJECT_PROGRESS registran el fallo y la prueba manual pendiente.
  La matriz observada 00050005 y View Replay siguen pendientes por separado.
  No se añaden puntos ni se declara jugabilidad por las pruebas sintéticas.

## 2026-11-30 — 263: nombres DAT/FOB al entrar en Start Game

- La prueba menu-20261130-143338-e141c71a supera el FIDIV corregido y se detiene
  en wsprintfA por formato no soportado, retorno 43D4B9. La revisión estática de
  la copia identificada confirma %s.dat en 48A390 y %s.fob en 48A388, usados
  dentro de 43D480 en 43D4B7/43D4F8, con buffer local de 260 bytes.
- crates/rbo-runtime/src/services.rs añade exclusivamente ambos formatos al
  reconocimiento de importaciones. Usa FormatTwoStrings ya implementado en el
  host: conserva bytes ANSI, signo %, sufijo, NUL, valor de retorno y cdecl.
  Valida longitud, memoria escribible y ausencia de solapamiento. No habilita
  formatos arbitrarios, nuevas escrituras de archivos ni acceso al original.
  El diagnóstico de formatos desconocidos incluye ahora sus bytes acotados.
- Pasan 86 regresiones, incluida una nueva prueba de ambos sufijos, nombres
  vacíos, ASCII/ANSI, signo %, máximo 255 bytes, entradas sin terminador,
  solapamientos, destino inválido y rechazo de un formato distinto.
- Cuatro casos adicionales ejecutan sólo los fragmentos Rust compilados de las
  llamadas, con nombres propios sintéticos. Comprueban contenido del buffer,
  retorno y argumentos cdecl conservados; cada caso solicita una concatenación.
  No cargan recursos ni abren ventanas ni ejecutan bucle de juego o código x86.
  La primera compilación del programa de comprobación detectó una referencia
  incorrecta al tipo Reply; se corrigió antes de obtener los cuatro resultados.
- Se prepara start-filenames-20261130-001 mediante BuildOnly y se verifica antes
  de seleccionarlo en el mismo launcher. Evidencia y recuperación local bajo
  out/f4-startup/start-filenames-analysis-20261130-001. Preferencias y semillas
  independientes se conservan; no se duplican los recursos de opening.
- F4_CHECKPOINT y PROJECT_PROGRESS describen la nueva prueba manual pendiente;
  no cambian los puntos aceptados. Matriz 00050005 y View Replay pendientes.
- Seleccionado SHA-256 5f711e5d4ea7680e4d6e28207726071088552da9f1d0537085bf29a380835c1f.
  Verificados 91 entradas propias, 2344 fuentes generadas, cinco segmentos,
  lock/EXE y opening, con dos semillas independientes y 183 originales sin cambios.

## 2026-11-30 — 264: cierre tras opening y extensión de recursos en Start Game

- Se analizan separadamente menu-20261130-144126-6516a23b y
  menu-20261130-144333-8f9edb2b. El primero termina opening a 96035 ms (96144 ms
  reales) y falla después por WM_IME_NOTIFY w=1, l=0. El segundo alcanza menú
  al saltar opening, supera DAT/FOB y falla en PathRenameExtensionA, retorno46C830.
  No se atribuye la regresión del retorno al menú a velocidad o fin prematuro
  del vídeo; no se declara arreglada visualmente a partir del registro.
- callback_probe.rs admite IMN_CLOSESTATUSWINDOW junto a la apertura previamente
  admitida, conservando comando y marco original para DefWindowProc. Se amplía
  la prueba pura existente para ambos comandos y rechazo de payloads no revisados.
- services.rs añade RenamePathExtension y la frontera stdcall de dos argumentos:
  lee cadenas terminadas, exige almacenamiento MAX_PATH escribible y entradas
  independientes. La operación cambia un nombre en memoria; no renombra archivos.
- Nuevo crates/rbo-host-win32/src/path_names.rs: llama a la API nativa SHLWAPI
  con buffers propios, conservando reglas ANSI/DBCS y retorno. Devuelve sólo
  bytes hasta NUL en éxito, sin modificar el resto del buffer guest; en fallo
  por longitud verificado no devuelve escrituras. Rechaza mutaciones nativas
  inesperadas al fallar. lib.rs conecta el servicio; Cargo.toml activa el módulo
  Win32_UI_Shell de windows-sys existente, sin nueva descarga ni versión.
- Pasan 87 regresiones y dos pruebas host seleccionadas, todas sin ventanas.
  Cubren stdcall, buffers inválidos/solapados, terminación, bytes ANSI, extensión
  existente/ausente, límites y notificaciones IME de abrir/cerrar estado.
- Cuatro entradas sintéticas prueban el wrapper Rust 46C820 y el servicio nativo
  de edición de cadena: resultados, canario conservado, pila stdcall/cdecl y
  rechazo por longitud sin escritura. No hay archivos, ventanas, audio, gráficos,
  bucle de juego ni ejecución de instrucciones originales en estas pruebas.
- Se prepara start-path-ime-20261130-001 sólo con BuildOnly. F4_CHECKPOINT y
  PROJECT_PROGRESS registran ambas rutas manuales pendientes sin aumentar puntos.
  Se conservan preferencias, recursos compartidos de lectura y evidencias previas.
  Fuentes derivadas y recuperación local permanecen bajo out ignorado por Git.
- Contratos consultados: [IMN_CLOSESTATUSWINDOW](https://learn.microsoft.com/en-us/windows/win32/intl/imn-closestatuswindow)
  y [PathRenameExtensionA](https://learn.microsoft.com/en-us/windows/win32/api/shlwapi/nf-shlwapi-pathrenameextensiona).
- LAUNCHER.md recoge las dos rutas manuales en ejecuciones independientes.
- Seleccionado SHA-256 db90acec25404868573f3790535adb4a848edfaaba9a02f4a87073cf1e82288e.
  Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
  opening; semillas independientes, ajustes conservados y 183 originales intactos.

## 2026-11-30 — 265: comando de Start Game y referencia de Demonstration

- Se revisa exclusivamente la grabación normal aportada por el usuario, sin
  ejecutar el juego original ni iniciar pruebas visuales del candidato. El vídeo
  base1.100 muestra Demonstration, regreso al título y entrada de Start Game a
  la taberna con la pregunta por jugadores. Metadatos, SHA-256 y fotogramas
  muestreados se conservan bajo out/references/base-title-demo-20261130-001.
  No se copia el MP4, no se sube material y no se evalúa su audio.
- Nuevo BASE_TITLE_DEMONSTRATION_REFERENCE.md distingue observaciones y límites:
  los tiempos del vídeo no fijan demoras y no prueban tecla ni causa exacta del
  retorno desde demostración. STARTUP_RECORDING_REFERENCE enlaza el nuevo perfil
  base sin mezclarlo con la referencia antigua de Ex3.
- menu-20261130-145308-b43afacf registra opening completo,96090 ms reales, y
  supera el fallo IME anterior. Éste y menu-20261130-145535-ad8a52af fallan en
  CRT formato, retorno43D1FD, al preparar el literal set_command_check_data.
- services.rs admite formatos sin % como copia ANSI mediante FormatTwoStrings
  existente. No lee un tercer argumento: el origen sólo pasa destino y formato.
  Verifica memoria escribible y solapamiento; preserva retorno y cdecl. Formatos
  con conversiones siguen restringidos y sus errores incluyen bytes acotados.
- Pasan88 regresiones. La nueva prueba usa una pila mapeada de sólo12 bytes
  (retorno y dos argumentos), cubre vacío, ANSI,63/64 bytes, salida no válida y
  solapamientos. Un programa aislado comprueba43D1D0 con objeto sintético:
  nombre, retorno22, borrado1204 bytes, canarios y pila. Se detiene antes de la
  búsqueda del comando: no declara lenguajeFOB completo ni taberna aceptada.
- menu-20261130-150109-ac3efd78 falla en435C40, retorno43927A, otra ruta desde
  inicialización0/1 consistente con demostración. Se conserva análisis estático
  nuevo de965 instrucciones/44 propietarios/101 entradas incluyendo conocidas,
  sin destinos indirectos sin resolver en ese recorrido. No se añaden aún esos
  cuerpos al perfil AOT y no se declara cobertura del juego ni de toda la demo.
  El contador original46C170/1800 ticks permanece intacto.
- Candidato start-literal-20261130-001, sólo BuildOnly. F4_CHECKPOINT,
  PROJECT_PROGRESS y LAUNCHER.md recogen la prueba inmediata de Start Game hacia
  la taberna y el bloqueo independiente de demostración. No se aumentan puntos;
  matriz00050005 y View Replay siguen pendientes. Se guarda recuperación local
  propia y se conservan preferencias, recursos compartidos y evidencia previa.
- Seleccionado SHA-256 f63acf56f0d64cfd06b67927cecbd81eb786f0e28de47ae7da02da78ac691263.
  Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
  opening, semillas independientes, ajustes conservados y 183 originales intactos.

## 2026-11-30 — 266: presupuesto finito de memoria para Start Game

- menu-20261130-181640-ec3171cc reproduce opening completo, supera el comando
  literal y falla por agotamiento del heap de32 MiB, retorno423D9A desde la
  llamada GlobalAlloc de423D94. Se revisa el cargador de recursos423D40; la traza
  anterior no permite recuperar tamaño solicitado ni memoria viva/liberada.
- machine.rs aumenta el arena contiguo a64 MiB conservando base y direcciones
  anteriores. Se mantiene el límite global128 MiB, alineación16, comprobación de
  desbordamiento y cuarentena de regiones liberadas; no se implementa reciclaje
  ni se afirma equivalencia del allocator completo de Windows.
- Se añade diagnóstico acotado al primer cruce de32 MiB y al agotamiento:
  petición, uso, capacidad, bytes vivos/liberados, últimas seis reservas, retorno
  y último archivo/tamaño. No vuelca recursos ni acumula un log por asignación.
  El error de agotamiento se refiere a asignación en general, también GlobalAlloc,
  y mantiene el fallo explícito. Un aumento de capacidad no descarta una fuga ni
  valida el tamaño de las reservas del juego, que ahora podrá registrarse.
- Pasan89 regresiones. La nueva prueba verifica40 MiB, límite64, rechazo sin
  mutación y overflow, preservación de canarios, memoria vecina y acceso rechazado
  tras liberar. Las reservas liberadas no vuelven a utilizarse para simular espacio.
- Tres casos sintéticos ejecutan sólo el fragmento Rust del cargador que llama
  GlobalAlloc:0/40/80 MiB, resultado, stdcall y rechazo de80 MiB. Verifican que
  imagen inerte más contexto mapean103572356 bytes, dentro del límite128 MiB.
  No ejecutan lectura de archivos, decodificación, juego, gráficos, audio o GUI.
- Se prepara start-heap-20261130-001 mediante BuildOnly. F4_CHECKPOINT,
  PROJECT_PROGRESS y LAUNCHER.md documentan la prueba pendiente, sin puntos
  nuevos. Demostración435C40, matriz00050005 y View Replay siguen pendientes.
  Evidencia y recuperación local propia bajo start-heap-analysis-20261130-001;
  se conservan preferencias, semillas independientes y recursos compartidos.
- Seleccionado SHA-256 fadfd34bb6e9fb60ce7205a9c9a159e5a4d597d282485d25f2682ed0a3158ad3.
  Verificadas 92 entradas propias, 2344 generadas, cinco segmentos, lock/EXE y
  opening; semillas independientes, preferencias conservadas y 183 originales intactos.

## 2026-11-30 — 267: reproducción propia del cierre y lecturas grandes

- El usuario solicita que el asistente pruebe los cierres. AGENTS.md registra
  esa excepción para el EXE construido; OG continúa sin ejecución ni escrituras.
  Se usa computer-use/@oai/sky sólo sobre la ventana nativa del juego; el launcher
  WinForms alojado en PowerShell no expone una ventana seleccionable por ese
  proveedor, por lo que se inicia el runner de pruebas por su interfaz de script.
- menu-20261130-182704-4c1050bd muestra petición18914440 bytes y luego rechazo
  por ReadFile mayor que8 MiB. files.rs y services.rs comparten MAX_READ_BYTES
  de32 MiB; no se permite OVERLAPPED, nueva escritura ni rutas fuera del origen.
  Pruebas con fixture propio18.9MB verifican contenido, lectura corta, EOF,
  memoria guest válida y rechazo por encima del límite. El fixture se retira.
- Primera prueba propia183132 termina opening y observa título, pero la entrada
  no impide la ruta de inactividad435C40: no se atribuye a Start Game. Segunda
  prueba183455 con start-read001 observa menú, confirma con Numpad4 y supera la
  lectura. Tras pantalla negra, agota el arena monotónico:65.2MB usados frente
  a6.8MB vivos y58.4MB liberados, retorno423F37. La siguiente tarea es implementar
  reutilización acotada; no se vuelve a aumentar capacidad ni se pide al usuario
  otra reproducción del mismo fallo conocido.
- memory.rs ordena intervalos de cuarentena y usa búsqueda binaria. Mantiene
  permisos, límites y rechazo de accesos tras liberar; no recicla memoria. Una
  prueba contra oráculo por byte cubre accesos y liberaciones desordenadas,
  adyacentes, vacías y repetidas. Benchmark local con702 intervalos/100000 accesos:
  295573000 ns antes y13804600 ns después; sólo mide esa consulta sintética.
  Código previo propio y resultados se conservan en start-read-analysis001.

## 2026-11-30 — 268: volumen general persistente en el launcher

- scripts/rbo_launcher.ps1 añade campo numérico0–100%, sin cambiar el nombre ni
  recompilar el acceso RBO-Native.exe. Amplía la ventana y ajusta las posiciones
  de estado/botones para acomodarlo. Guarda volume_percent junto a resolución y
  controles; preferencias antiguas sin campo usan100%.
- run_current_test.ps1 valida entero0..100 y escribe audio-volume-percent.txt en
  la configuración aislada. No modifica ajustes del original ni del sistema.
- Nuevo master_volume.rs valida y convierte el nivel de salida. NativeHost carga
  el valor y lo conserva en contextos de hilo. dsound_session.rs lo aplica al
  crear secundarios y a cada cambio de volumen fuente; Buffer compartido conserva
  el nivel en el worker. El primario no recibe una segunda atenuación general.
- opening_movie.rs recibe el porcentaje y configura el audio del dispositivo MCI
  antes de reproducir, sin cambiar reloj, velocidad ni recursos. callback_probe.rs
  pasa un valor copiado sin mantener préstamos RefCell durante llamadas reentrantes.
- Pasan92 regresiones y una prueba host pura:0/50/100, monotonía, límites,
  ausencia de amplificación, preservación del nivel fuente al100% y entradas
  inválidas. ValidateOnly verifica controles y porcentaje en PowerShell7 y5.
  La primera invocación de PowerShell5 sin las opciones del launcher fue rechazada
  por política de scripts; se repitió con las mismas opciones por proceso ya usadas
  por el launcher. No se cambió la política del sistema.
- Se prepara volume-read-20261130-001 con BuildOnly. F4_CHECKPOINT,
  PROJECT_PROGRESS y LAUNCHER.md describen volumen y el cierre aún pendiente por
  falta de reutilización del heap, sin puntos nuevos ni aceptación de taberna.
- Contratos consultados: [MCI_SETAUDIO](https://learn.microsoft.com/en-us/windows/win32/multimedia/mci-setaudio)
  y [DirectSound SetVolume](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee418150(v=vs.85)).

## 2026-11-30 — 269: reutilización del heap y notificaciones del hijo de vídeo

- El usuario reautoriza pruebas propias. Se retoman el cierre de Start Game y el
  diagnóstico pendiente tras la interrupción del control de equipo con Escape.
  El registro184609 confirma que MCI aceptó volumen0 antes de fallar en un aviso
  de ratón del hijo de vídeo; no se afirma evaluación auditiva ni prueba terminada.
  El registro184720 llegó al presupuesto de instrucciones en41263D: se conserva.
- machine.rs separa historial y mapa de vidas activas. Implementa primer ajuste,
  división y coalescencia de bloques explícitamente liberados dentro del mismo
  arena64 MiB; no aumenta capacidad. Mantiene controles de punteros interiores,
  doble liberación, overflow y fallo visible. Diagnóstico de bytes vivos deja de
  sumar vidas históricas de una dirección reutilizada. GlobalAlloc con0x40 vuelve
  a inicializar los bytes solicitados cuando procede de una reutilización.
- memory.rs reactiva sólo un span totalmente liberado en un mapa escribible;
  conserva cuarentena en los restos y no muta nada si la comprobación falla.
  Sigue rechazando acceso liberado hasta reasignación. Tras reutilizar la misma
  dirección no distingue dos punteros con idénticos bits de distintas vidas.
- ADR-0006 documenta alcance, límites y pruebas; no se declara equivalencia del
  allocator completo del CRT ni se modifica la lógica de juego o sus recursos.
- callback_probe.rs añade WM_PARENTNOTIFY de ratón201/204/207 como coordenadas
  empaquetadas, conservando el marco nativo. No convierte coordenadas en HWND.
  Creación/destrucción y payloads de mayor ancho siguen requiriendo otro esquema.
  Referencia: [WM_PARENTNOTIFY](https://learn.microsoft.com/en-us/windows/win32/inputmsg/wm-parentnotify).
- Pasan95 regresiones y una prueba host seleccionada. Cobertura nueva de bloques
  partidos/adyacentes, cambio de tamaño por vida,10000 ciclos, cero tras reutilizar,
  canarios, límites y mensajes de ratón. Se prepara heap-reuse-20261130-001 con
  BuildOnly; las pruebas de interfaz del candidato se registrarán por separado.
- Segunda revisión: expira también el registro GlobalAlloc cuando termina esa
  vida por la frontera común de liberación. Una nueva reserva C++ en la misma
  dirección no hereda permiso para GlobalFree. Prueba específica añadida:96
  regresiones pasan. El primer reaprovechamiento registra una única línea acotada.
  Candidato heap-reuse-20261130-002, SHA-256
  680ae8dbd1a2a70ff9683f0ca4175c737aa410fe822dcd48f5c8530ae56ef0e9.
- Los intentos propios185608 y185924 completan opening pero llegan a435C40 por
  inactividad; la entrada automática llegó tarde. No se atribuyen a Start Game.
  Un arranque en segundo plano con Windows PowerShell no halló Get-FileHash en
  su entorno y falló antes de crear otra sesión; no es un fallo del juego.
- El usuario redefine la coordinación: el asistente inicia y lee registros,
  mientras el usuario pulsa Numpad4. Se registra en AGENTS.md y se inicia190518
  con preferencias del usuario preservadas. Su opening acepta volumen10% y la
  traza confirma reutilización desde el arranque. Resultado de Start Game pendiente.

## 2026-11-30 — 270: límite de conversión y protocolo coordinado

- menu-20261130-190518-94c883c8 termina opening a volumen10%, entra en Start Game
  con pulsación del usuario y ya no repite el agotamiento anterior. Se detiene
  en4125A3 al superar1000000000 operaciones. No se acepta taberna por ello.
- La revisión estática de4123C0 muestra conversión de superficie píxel a píxel
  con límites de filas/columnas, y412610 extrae componentes de color. El registro
  antiguo no conserva contadores ni argumentos: no se declara bucle correcto ni
  incorrecto sólo por alcanzar el límite.
- machine.rs registra las seis primeras palabras de argumentos al entrar al
  conversor, con máximo64 muestras por proceso, y añade registros/flags/pasos
  al error de presupuesto. Son datos de contexto, no dimensiones inferidas.
  aot.rs amplía el límite de este perfil de prueba a4000000000 operaciones,
  conservando los límites temporales y de memoria. Es una prueba diagnóstica
  ampliada, no una corrección demostrada de la conversión ni aceptación visual.
  El manifiesto distingue reutilización propia de equivalencia completa del CRT.
- Pasan96 regresiones. Se prepara heap-reuse-20261130-003 sólo con BuildOnly;
  el juego no se inicia automáticamente. La próxima ejecución debe confirmar
  progreso o dejar contadores suficientes para localizar un error de bucle.
- AGENTS.md registra el protocolo más reciente: responder «inicia» al preparar
  la corrección, y esperar «iniciaré» para observar registros; el usuario pulsa
  las teclas. Al10% disponible real de5 horas pasar a limpieza inteligente, sin
  avisos periódicos ni identificadores de cuenta. La cuota se leyó mediante el
  conector de Codex; el umbral de limpieza no estaba alcanzado en esa lectura.
- El usuario retira después el disparador por cuota: la limpieza sólo empezará
  cuando él lo indique. AGENTS.md y PROJECT_PROGRESS reflejan la instrucción
  más reciente. No se crea automatización ni se inicia limpieza por esta lectura.
- El usuario añade salto del opening mediante Numpad4/Button1 en los logos para
  las pruebas de Start Game. Se registra esa ruta en AGENTS.md, LAUNCHER.md y
  F4_CHECKPOINT; ausencia de opening no se clasificará como fallo de reproducción.
- Seleccionado heap-reuse-20261130-003, SHA-256
  6ab908555aae43a8b00066742ceb4834e7ba5e526c536addba3d8c5f175b8bbb.
  Verificadas93 entradas propias,2344 generadas,cinco segmentos,lock/EXE y opening;
  semillas independientes, preferencias conservadas y183 originales intactos.
  Se guarda recuperación local propia. Estado waiting_user_start, sin abrir el
  juego ni iniciar observación hasta «iniciaré». No se aumentan puntos de fase.
- Para reducir consultas durante pruebas, AGENTS, LAUNCHER, F4_CHECKPOINT y
  PROJECT_PROGRESS prefieren revisar registros completos tras el aviso de cierre
  o fin del usuario. Se reserva observación en vivo para bloqueos/datos no guardados.
  Se mantiene entrega «inicia», usuario al teclado y ausencia de arranque automático.

## 2026-11-30 — 271: accessor de estado tras Start Game

Registro retrospectivo completado2026-12-01 desde artefactos y verificaciones.
- aot.rs incorporó004153A0..004153B8, dos salidas desde A807F0/A807F4 en orden
  fuente, sin llamadas. El grupo/nombre es descriptivo, no símbolo original.
- text-state-20261130-001 compilado/seleccionado;96 regresiones y siete casos
  sintéticos de valores, alias, ABI, flags y protección pasaron. Hash/manifiesto,
 183 originales y recuperación propia comprobados. No se abrió el juego.
- record_text_state_delivery.py se creó pero no se ejecutó en la entrega porque
  set_current_build.ps1 terminó su proceso PowerShell antes del paso siguiente.
  F4_CHECKPOINT/LAUNCHER conservaron referencias antiguas: se corrigen hoy usando
  build-manifest, current-build y la prueba real, sin inventar evidencia histórica.

## 2026-12-01 — 272: limpieza de profundidad al iniciar escena

- Usuario:1600x900,volumen10%, salta logos manualmente, menú/Start Game y unos30
  segundos negros antes del cierre. menu-20261201-000636-3412e453 usa text-state001;
  código1, falta40F220, retorno411169.4153A0 ya no es el bloqueo observado.
- aot.rs añade40F220..40F282 al grupo render_state_commands: guarda, Clear de
  profundidad y diagnóstico HRESULT original mediante414B00 ya traducida.
  services.rs y d3d_draw.rs aceptan flag2 conservando count0/rectNULL/Z1/stencil0;
  native_clear separado para probar ABI/HRESULT con vtable propia, sin GPU/ventana.
  No se amplía a stencil/rectángulos ni se transforma un fallo en éxito.
- Pruebas:97 regresiones; un test de importación con argumentos válidos/rechazados
  incluido en ese total; una prueba host de forwarding y rechazo; seis casos AOT
  con guarda desactivada/no cero, éxito y HRESULT positivo/conocido/desconocido.
  Fuente/fixture/evidencia local en render-state-analysis-20261201-001.
- Compilación BuildOnly depth-clear-20261201-001, SHA-256 b6ab65fc0373d4b95a658a0559eb8d356fb8a1cf980567389d24b9e8540d0f8b.
  Selección sólo tras verificar inputs/manifiestos/originales y semillas; no se
  ejecutó juego ni GUI. Preferencias1600x900/10% conservadas y recuperación propia.
- Actualizados F4_CHECKPOINT,PROJECT_PROGRESS,LAUNCHER y protocolo AGENTS: leer
  registros después de la prueba; el usuario hace los saltos con Numpad4.
  No solicita observación en vivo, lanzamiento ni entradas automáticas.
- Referencia primaria del puente: [IDirect3DDevice9::Clear](https://learn.microsoft.com/en-us/windows/win32/api/d3d9/nf-d3d9-idirect3ddevice9-clear)
  y [D3DCLEAR](https://learn.microsoft.com/en-us/windows/win32/direct3d9/d3dclear).
  Limpieza sólo por indicación. F4 sigue5/15; taberna, Demonstration, matriz y
  View Replay pendientes. Pruebas sin GPU no equivalen a validación visual.

## 2026-12-01 — 273: retirada de palabra de activación para pruebas

- Por solicitud del usuario, se elimina la obligación de responder «inicia» y
  esperar un aviso previo. El usuario prueba cuando decida y comunica el resultado;
  después se revisan registros. No se abre el juego ni se envían entradas.
- Actualizados AGENTS.md, LAUNCHER.md, F4_CHECKPOINT.md y ready_signal en
  PROJECT_PROGRESS.json. Las entradas históricas de esta bitácora se conservan.
- Cambio documental: comprobación de JSON y búsqueda de instrucciones activas;
  no requiere recompilar ni ejecutar pruebas del juego. Runtime y avance intactos.

## 2026-12-10 — 274: Avoid constructing an x87 error on successful reads

- Updated `X87State::top_bits` in `crates/rbo-runtime/src/x87.rs` to construct
  the existing empty-stack error only on failure. Successful reads return the
  same value from the top of the x87 stack.
- The Stage 8 Area 2 stack capture attributed 271 of 290 Windows heap samples
  to this function. Verified the one-line source change and the SHA-256 of the
  existing selected runtime. No build or gameplay run was performed.
- The APS impact remains to be measured after updating the developer build.

## 2026-12-10 — 275: Capture individual gameplay frame intervals

- Added an opt-in, Stage 8 Area 2 frame trace to the Windows gameplay metrics
  and enabled it in the developer runner when logging is enabled. Each
  accepted interval records its end on the Windows QPC clock, its duration,
  and its simulation update count, including zero.
- The trace holds up to 32,768 intervals in memory and writes them to the
  existing session log at normal shutdown. Updated the local stack sampler
  to store raw QPC ticks and clock frequency.
- Verified Rust and PowerShell syntax, the sampler clock against a standalone
  fixture, and the selected runtime SHA-256. The initial formatter invocation
  triggered rustup to install its minimal toolchain in the default cache.
  Verification used the project's existing formatter. The game was not built
  or run. The next developer build requires a gameplay capture for validation.

## 2026-12-10 — 276: Write live diagnostics on a background thread

- Added `rbo-diagnostics` and connected the live session's FPS, APS, area,
  frame, AOT, memory, prefetch, and Vulkan telemetry to its FIFO queue.
  The worker writes to the existing stderr stream. The session drains the
  final records and joins the worker before native cleanup. The workspace
  manifest and lockfile include the new internal library.
- Telemetry still reads the same counters and timestamps and uses the same
  message format. The standalone diagnostic fixture verified 8,000 records
  in order per producer and a complete frame batch before shutdown. Verified
  Rust syntax, offline locked dependency resolution, and the currently selected
  executable SHA-256. No game build or gameplay run was performed.
- The queue keeps pending records in memory, so a forced termination can
  interrupt output. The impact on the Stage 8 Area 2 APS 1% low is pending
  a developer build and a comparable combat run.

## 2026-12-10 — 277: Reuse checked output spans for x87 matrices

- The Stage 8 Area 2 trace showed translated guest work in seven of eleven
  sampled stacks within the slowest combat intervals, including the scratch
  x87 matrix path. Two stacks sampled a host sleep. The capture does not
  establish the duration of each call.
- Updated the two affine 3x3 paths in `crates/rbo-runtime/src/machine.rs` to
  check the writable output once and store through that span. The existing
  matrix calculation changes FPU status only on success, so the paths can
  reuse it without cloning the FPU. Output padding, operation order, and the
  scalar fallback are preserved.
- In eleven alternating isolated trials, median time fell 9.1% for the scratch
  path and 5.0% for the other affine path with identical bytes, status,
  registers, and step counts. A general page-routing candidate regressed the
  lookup benchmark and was discarded. The runtime suite passed 161 tests with
  one existing ignored test. The selected executable remains unchanged.
- No game build or live APS measurement was produced. Stage 8 Area 2 will be
  measured after the user updates the developer build.

## 2026-12-10 — 278: Avoid copying x87 stack for a vertex transform

- Stage 8 Area 2 had six guest-dispatch stacks among ten samples in the
  slowest combat frames. Four samples included guest memory work. The
  sampled vertex path included its ordered x87 products. Driver activity
  and a host sleep also appeared, so the tail has no single established cause.
- Updated `machine.rs` and `x87.rs` to validate vertex operands up front,
  preserve only status for a possible scalar fallback, and store three
  results directly into the already checked destination. Kept the original
  operations, order, and extended-precision depth comparison.
- The vertex kernel median improved by 1.3–2.0% across two alternating
  synthetic runs. Output and status matched. General memory fast paths and
  an alternative two-row batch were discarded after mixed-case regressions.
  The runtime suite passed 161 tests, with one existing ignored test.
- No game build. The selected executable hash remained unchanged.
  A new gameplay capture will measure the effect against 53.54 APS 1% low.

## 2026-12-10 — 279: Prepare Windows source and signed local update staging

- Rewrote the English README with status bars, goals, FAQ, and issue guidance.
  Added a bug template, root changelog, private GitHub audit and update design,
  and expanded ignore rules for private evidence, credentials, and generated
  output. Kept the prior technical history and checkpoint records.
- Added the Windows Rust update stager, a conditional local verification
  button in the launcher, and a signed synthetic update fixture. The Windows
  workflow runs source checks and the fixture with read-only permissions
  and no publication step.
- Verified 345 Rust tests, 35 Python tests, launcher syntax, locked
  dependencies, and valid/rejected signed local staging. No game build,
  source commit, remote, tag, or release was created. Production delivery,
  dependency bootstrap, and validated activation require further work.

## 2026-12-10 - 280: Confirm the MIT copyright notice

- Set the holder to D4rkFl4sh and year to 2026. Audited the first-commit candidates, including the log exclusions. No staging, commit, or upload.
