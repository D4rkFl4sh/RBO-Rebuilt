# F2 — Contrato de FPU y temporización v1

Estado: requisitos definidos, brechas demostradas; implementación pendiente.
No se adopta un candidato por compilar. Fuentes: checkouts fijados de TOOLS.md,
base identificado y pruebas propias sintéticas. No cambió la arquitectura aceptada.

## Resultados reproducidos

`scripts/evaluate_fpu.py` reutiliza el harness diferencial con seis secuencias x87
originales, sin recursos ni código del juego. Guarda en memoria un resultado visible.
Unicorn 2.1.4 se comprueba primero contra seis expectativas matemáticas explícitas:
uno exacto, `(2^53+1)-2^53` con intermedio extendido y conversión de 1,5 con
redondeo nearest/down/up/truncate (2/1/2/1). FNINIT fija control 0x037F antes de
cada caso; los casos de redondeo cargan luego su control propio.

| Candidato | Casos completos coincidentes | Brechas observadas |
|---|---:|---|
| Theseus, commit 33ca29dc44cb914f7443aa5df90e8081820d1f67 | 1/6 | AF en cinco casos, intermedio extendido devuelve 0 en vez de 1, down/truncate devuelven 2 en vez de 1 |
| pcrecomp, commit 837e037f4cde5f077e47033875df48d224185a01 | 3/6 | Intermedio extendido devuelve 0 en vez de 1; down/truncate devuelven 2 en vez de 1 |

Theseus acierta el resultado de memoria de nearest/up, pero falla su AF; el recuento
completo no debe confundirse con precisión numérica únicamente. El informe conserva
ambas diferencias. El estado x87 interno completo y las excepciones no se comparan
en este harness: son obligaciones pendientes, no éxitos implícitos.

La lectura de fuentes confirma pila f64 en Theseus y double en pcrecomp. Theseus
conserva un control word sin aplicar sus bits de precisión/redondeo. pcrecomp trata
FLDCW como operación sin efecto en esa ruta. No se modificaron esos checkouts.

## Contrato numérico exigido

- Preservar el estado x87 por contexto/hilo: pila, TOP/tags, control/status y efectos
  observables de cada instrucción. No sustituirlo silenciosamente por float/double.
- Honrar precision control y rounding control efectivos del original, las conversiones
  y los puntos donde una escritura reduce precisión. No asumir que todo RBO usa
  siempre intermedios extendidos: el estado efectivo debe trazarse desde CRT/inicio.
- Conservar orden de operaciones, comparaciones con NaN, cero con signo, overflow,
  underflow y flags/excepciones cuando el programa los observe. Estas categorías
  requieren más pruebas; los seis casos actuales no las cubren.
- Respetar FNSTCW/FLDCW/restauración. El helper real **0x47010C** guarda el control,
  fuerza truncamiento mediante OR AH,0x0C, convierte con FISTP qword y restaura el
  control anterior. Eso vincula el contrato a instrucciones presentes en el base;
  La prueba posterior de referencia aislada confirma truncamiento y restauración
  en 96/96 combinaciones: ocho valores finitos binary64, tres precisiones y cuatro
  modos de redondeo inicial. También preserva EBP y retorno/ESP. Esto verifica el
  contrato de la función original, **no una traducción de ese helper**; faltan
  NaN/infinito, overflow, entradas extendidas y estados de excepción.
- No atribuir a la copia un fallo concreto de juego a partir del contraejemplo:
  demuestra insuficiencia general del modelo, no que el mismo valor llegue a RBO.
- Un modo aproximado no puede convertirse en el modo fiel por defecto sin decisión
  explícita. La visión vigente permite evaluar glitches individualmente; esto no autoriza
  aproximar física, combate o temporización sin evidencia de jugabilidad fiel.

Antes de aceptar el backend: añadir precisión 24/53/64 bits, negativos y empates de
redondeo, conversiones extremas, estado después de pop/overflow de pila, comparaciones
especiales y el helper real con controles iniciales variados. Comparar con referencia
independiente y, cuando proceda, hardware x87; no usar el mismo modelo como oráculo.

## Contrato de tiempo exigido

- Separar reloj monotónico, ticks de simulación, eventos de entrada, dibujo y audio.
  Presentación a otra resolución/FPS no modifica la cadencia de lógica.
- El manual distingue 60 de dibujo y 120 de cálculo; la inicialización observada
  pasa 0x78 al registro de un gate, pero eso no demuestra por sí solo 120 Hz.
  No seleccionar frecuencia hasta seguir gates/contador y contrastar con referencia.
- Mapear QueryPerformanceFrequency/Counter y Sleep, unidades, acumulación, redondeo,
  envoltura de contadores y comportamiento ante pausas/foco. El reloj de pared no
  sustituye una fuente monotónica. Los tres gates consultados en 0x4394E0 requieren
  contrato individual; sus IDs no son automáticamente frecuencias.
- Registrar cuándo se muestrean entradas y avanzan RNG/estado. No saltar actualizaciones
  para alcanzar FPS ni añadir delta time a ecuaciones que originalmente usaban ticks.
- Definir explícitamente foco/pausa/reconexión y reanudación, sin grandes saltos de
  tiempo; conservar comportamiento nativo salvo las excepciones aprobadas del producto.
- Pruebas futuras con reloj inyectado: trazas iguales de ticks/inputs deben conservar
  estados bajo 30/60/120/144 Hz de presentación y pausas controladas. Eso será una prueba
  del runtime; no se declara realizada ahora ni se supone determinismo del original.

## Decisión actual y reproducción

Trazado posterior de gates: 0x432540 dirige slots de 56 bytes a 0x45F720;
este elige 0x45F770 (QueryPerformanceFrequency y lectura QPC por 0x45F700) o la
ruta alternativa 0x45F870. La consulta 0x432520 pasa por 0x45F900 y elige
0x45F930 o 0x45FA50 (timeGetTime). Son rutas observadas estáticamente; falta
contrastar frecuencia efectiva, wraparound y condiciones de fallback en ejecución.
Este hallazgo no convierte automáticamente el parámetro 0x78 en prueba de 120 Hz.

No hay runtime completo del producto. ADR-0003 selecciona AOT Rust incremental
como estrategia experimental. La evaluación escalar/entera sigue
siendo válida en su alcance, pero no autoriza x87 aproximado para todo el arranque.
Se completa el punto de F2 «contrato de FPU/temporización y brechas identificadas»;
implementación, aceptación diferencial amplia e imports/callbacks siguen abiertos.

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/evaluate_fpu.py --output out/fpu-evaluation/nuevo
```

Resultado local `out/fpu-evaluation/run-001/results.json`, archivado sin binarios
en FPU_COMPARISON_RESULTS.json. Fuentes/EXE de prueba quedan bajo out ignorado.
El proceso devuelve un informe incluso con diferencias: consultar passed/differences,
no tratar su salida normal como aprobación. No se descargaron herramientas nuevas.

La referencia real se reproduce con `scripts/probe_conversion_contract.py --source
'<copia>/rbo.exe' --output out/fpu-conversion/nuevo` usando el Python de TOOLS.md.
Informe archivado: FPU_CONVERSION_REFERENCE.json; solo metadatos, sin bytes del juego.
