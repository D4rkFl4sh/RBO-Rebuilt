# Referencia: TH04 y REA

Revisión documental/selectiva: 2026-11-16. No se ejecutaron sus instaladores,
scripts, compiladores ni juegos. No se incorporó código. Snapshots y SHA-256 bajo
`C:/Decompiler/Projects/tools/rbo-native/references`; registro público de fuentes
en PC_STATIC_RECOMPILATION_SOURCES.json. MIT declarada en ambos proyectos;
dependencias y material reconstruido requieren su propia revisión antes de reusar.

## Qué son y qué demuestran las fuentes

TH04 reconstruye Touhou 4 para DOS PC-98. Se fijaron dos ramas distintas:

- `main`: `d21200a0605c1e65f507847e98840f4acffb4024`, reconstrucción histórica.
- `port/modern-64`: `1ba710725be2f8cf6229985bf59d494e61063797`, port C++17 moderno.

El primero distingue cuatro ejecutables y exige considerar segmentos, near/far,
reubicaciones MZ y hardware PC-98. El segundo compila módulos C++ por subsistema
y sustituye servicios/plataforma. Es una referencia de recuperación de fuente y
portabilidad, no un traductor general PE32 a Rust listo para RBO.
[Arquitectura](https://github.com/N0zoM1z0/th04/blob/d21200a0605c1e65f507847e98840f4acffb4024/docs/ARCHITECTURE.md),
[build portable](https://github.com/N0zoM1z0/th04/blob/1ba710725be2f8cf6229985bf59d494e61063797/port64/CMakeLists.txt).

Su progreso declara 661/663 funciones aceptadas como exactas y 99,97% de ciertos
bytes authored de MAIN. El denominador no es todo el EXE ni todo el juego. La
cola de ASM y la jugabilidad se contabilizan aparte. No reprodujimos esos datos.
[Progreso fijado](https://github.com/N0zoM1z0/th04/blob/d21200a0605c1e65f507847e98840f4acffb4024/docs/PROGRESS.md).

REA, fijado en `ddd0d6d4a4e7a4c967977d6f35e59e81f958b997` (package 6.9.0),
es una capa CLI/MCP de análisis y evidencia sobre proveedores como Ghidra/IDA.
No reemplaza la traducción ni garantiza equivalencia. Su propia historia explica
que estos proyectos también usaron puentes específicos; no atribuir cada resultado
histórico a REA. [Método y atribución](https://github.com/morluto/rea/blob/ddd0d6d4a4e7a4c967977d6f35e59e81f958b997/website/evidence/touhou-reconstruction-method.md).

## Aportes concretos a RBO

1. **Separar métricas.** Límite revisado, fuente presente, semántica, exactitud
   binaria y resultado jugable son estados distintos. Mantener nuestra puntuación
   por entregables y no convertir instrucciones traducidas en porcentaje jugable.
2. **Hipótesis con evidencia.** Registrar dueño, dirección/intervalo, contrato y
   prueba que lo puede refutar. Compartir implementaciones entre base/expansiones
   únicamente después de comprobar identidades y diferencias.
3. **Validar dependencias pendientes.** REA mantiene abierta una obligación si
   falta evidencia comparable, dueño, caso o dependencia; una inferencia no se
   vuelve observación por pasar un verificador. Útil al auditar callbacks/COM.
   [Obligaciones](https://github.com/morluto/rea/blob/ddd0d6d4a4e7a4c967977d6f35e59e81f958b997/docs/reference/reconstruction-obligation-ledgers.md),
   [cobertura](https://github.com/morluto/rea/blob/ddd0d6d4a4e7a4c967977d6f35e59e81f958b997/docs/reconstruction-coverage.md).
4. **Preparación local identificada.** El script portable valida los archivos del
   usuario mediante hashes y prepara datos aparte. RBO conserva su política propia
   de originales de solo lectura y derivados ignorados.
   [Preparador](https://github.com/N0zoM1z0/th04/blob/1ba710725be2f8cf6229985bf59d494e61063797/port64/prepare_assets.py).

## Límites y decisión actual

El handoff portable prioriza jugabilidad sobre identidad DOS de píxel/tiempo y
contempla pruebas con invencibilidad. Esas autorizaciones pertenecen a TH04; no
se trasladan a RBO, cuya fidelidad y pruebas del usuario siguen vigentes.
[Handoff](https://github.com/N0zoM1z0/th04/blob/1ba710725be2f8cf6229985bf59d494e61063797/docs/RE_HANDOFF.md).

La guía Windows de REA declara experimental su frontera Ghidra de solo lectura,
incluyendo PE x86 en main, y distingue soporte de paquetes publicados antiguos.
Requiere Node, Ghidra y JDK compatibles; PE load-image no tiene allí atestación
independiente completa. Un futuro ensayo debe fijar versiones y usar copias locales
derivadas, contrastando con nuestro inspector. No se instaló REA ni se modificó la
configuración global/MCP por esta revisión. No hay impedimento demostrado del
backend actual que requiera cambiar ADR-0003.
[Windows P0](https://github.com/morluto/rea/blob/ddd0d6d4a4e7a4c967977d6f35e59e81f958b997/docs/providers/windows-ghidra-p0.md).
