# Cierre de F2 — Estrategia de traducción y pruebas de viabilidad

F2: **10/10 puntos** dentro de los entregables acotados de PROJECT_PHASES.md.
Global: **20/100 por hitos; 0% jugabilidad**. No inicia el juego recompilado.

| Entregable | Evidencia | Límites |
|---|---|---|
| Circuito EXE→Rust→EXE | STATIC_RECOMP_EXPERIMENT.md | Función escalar de seis bytes |
| Comparación de candidatos | TRANSLATOR_COMPARISON.md | Diez fixtures compartidos; hallazgos no ocultados |
| Diferencial de estado/anchos | RUST_X87_CONVERSION.md y RUST_CONVERSION_RESULTS.json | Subconjunto de registros, flags definidos, pila/memoria/control; doble referencia para excepción FPU |
| Función real no trivial | REAL_FUNCTION_EXPERIMENT.md; helper Rust x87 | 361 casos de actualización y 692 del helper; no todas las funciones |
| Imports/indirectas/callbacks | NATIVE_BRIDGE_EXPERIMENT.md/JSON | GetModuleHandleA(NULL) y ABI de callback sintético; no todos los mensajes del WNDPROC real |
| Contrato FPU/tiempo | FPU_TIMING_CONTRACT.md | Requisitos/brechas identificados; no toda la semántica implementada |
| Estrategia seleccionada | ADR-0003 | AOT Rust incremental, wrappers tipados, sin fallback original; riesgo del resto explícito |

Los checkboxes no afirman que el runtime sea completo: la aceptación pedía experimentos,
comparación y decisión antes de implementarlo. No se bajaron pesos/denominador para
cerrar F2. El prototipo actual no traduce todavía una ruta entera de arranque.

Validación de código: catorce tests Rust del workspace, diez Python previos y pruebas
de generación/ejecución y puente nativo registradas. Cargo.lock y licencias nuevas
se conservan; sin herramientas fuera de la raíz autorizada, ni datos del juego en
el repositorio. El siguiente trabajo es F3 según ADR-0003 y el mapa de inicio.
