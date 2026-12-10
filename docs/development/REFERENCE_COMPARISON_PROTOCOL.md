# F1 — Protocolo reproducible de comparación de referencia v1

Estado: protocolo definido; **ninguna prueba visual/jugable de referencia se declara
ejecutada**. El usuario ejecuta y valida el juego. Los resultados iniciales se marcan
pendientes hasta que existan capturas y observaciones. No se cambia esta distinción
por haber completado el entregable documental de F1.

## Fuente, entorno y aislamiento

- Perfil base: SHA-256 `961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
- OG permanece solo lectura; no lanzar desde allí. Una referencia ejecutable debe
  prepararse como copia de trabajo separada bajo out/reference, conservando hashes.
  No está preparada ni se ha iniciado en esta etapa. El usuario hará sus pruebas allí.
- Anotar Windows/build, CPU/GPU/controlador, pantalla/refresco, escala DPI, resolución,
  modo ventana/pantalla completa, locale/codepage, dispositivos de audio/entrada,
  versión del capturador y cualquier wrapper. No mezclar runs con condiciones distintas.
- Registrar hash de todos los ejecutables, PAC y configuración empleados. La política
  de capas japonesas candidatas está en RESOURCE_LAYERS.md; su estado no es certificado.
- Guardados y configuración iniciales se copian/snapshotan en la copia de trabajo;
  estado limpio y estado heredado son escenarios diferentes. No borrar datos de OG.
- El nuevo EXE nativo, cuando exista, tendrá manifiesto de fuente, commit, toolchain
  y configuración. Hoy aún no puede ejecutar los escenarios del juego.

## Procedimiento por ejecución

1. Crear directorio nuevo `out/reference/<perfil>/<caso>/<run>`; nunca sobreescribir.
2. Completar el manifiesto de sesión y hashes del estado previo. Usar mismo estado
   previo para cada repetición; no reutilizar el estado modificado por otra ejecución.
3. Iniciar captura antes del proceso y registrar video, audio, hora monotónica y eventos
   de entrada. Anotar proceso/argumentos/directorio de trabajo sin datos personales.
4. Ejecutar el caso con entradas registradas. Para comparaciones deterministas,
   preferir reproducción de inputs/replay solo cuando se haya validado su formato;
   mientras tanto una secuencia manual no prueba determinismo frame a frame.
5. Cerrar normalmente; conservar crash/logs si ocurre y hashear evidencia/estado final.
6. Repetir al menos tres veces con estado previo idéntico. Comparar original/candidato
   solo después de completar las ejecuciones. Un run fallido no se descarta del informe.

## Casos y resultados esperados

| ID | Condiciones y entradas | Evidencia y criterio |
|---|---|---|
| REF-01 arranque | Sin entrada hasta primer estado estable; repetir con aceptación del aviso si aparece | Video/audio desde creación de proceso, estados visibles, duración de cada transición y errores. Resultado observado todavía pendiente; no inventar título/duración |
| REF-02 secuencia inicial | No pulsar hasta completar secuencia; repetir pulsando una tecla registrada para saltarla si el juego lo permite | Logos, vídeo, audio, transiciones y conducta del salto; requisito nativo de omitir aviso se evalúa como excepción explícita, no discrepancia encubierta |
| REF-03 menús | Desde el mismo estado, registrar cada dirección/confirmación/cancelación | Capturas antes/después, foco/selección, texto, sonidos y retorno. Orden exacto de teclas se fija tras validar configuración original |
| REF-04 sección base | Personaje/escenario/estado inicial iguales, secuencia de entradas registrada y duraciones explícitas | Movimiento, colisiones, daño, enemigos y progresión; elegir la sección concreta con el usuario al tener arranque. Pendiente, no es prueba ya aprobada |
| REF-05 replay | Elegir REP por hash; usar solo si se confirma que el base puede cargarlo | Resultado final, duración, estados y divergencia por frame si existe instrumentación; incompatibilidad se registra, no se fuerza un parser supuesto |
| REF-06 persistencia/foco | Estado previo respaldado; abrir/cerrar, perder foco y restaurar; repetir carga | Hash/diferencias de saves, foco, entrada y audio. Mandos/desconexión modernos se validan también como requisitos añadidos, no se atribuyen al original |

## Tiempo, imagen, audio y estado

Tiempo: usar reloj monotónico para latencia real y eventos de captura. Conservar FPS
del vídeo y timestamps; no convertirlos automáticamente en ticks de lógica. El manual
distingue 60 dibujo/120 cálculo: sigue siendo hipótesis de implementación por resolver.
Los tiempos de la referencia se miden, nunca se rellenan con el valor esperado deseado.

Imagen: conservar originales sin pérdidas cuando sea posible y viewport/DPI/resolución.
Comparar primero resolución y encuadre nativos observados. Comparación por píxel solo
si cuadros/estados están alineados y sin reescalado; registrar diferencias sin fijar
un umbral arbitrario que oculte sprites/paletas/transparencia incorrectos. Resoluciones
modernas son escenario experimental separado; modelos/personajes deben conservarse.

Audio: conservar frecuencia/canales, dispositivo, volumen y captura sin normalización.
Comparar inicio/fin de música/efectos, orden, cortes y relación con los eventos visuales.
Comparación de waveform bit a bit solo si se demuestra que la cadena de captura lo permite.

Estado: comparar saves por estructura cuando se conozca; hasta entonces conservar
hash/tamaño/diff local, sin confundir timestamps o ruido de serialización con lógica.
Registros/memoria de una función aislada se evalúan con otro harness y no sustituyen
las pruebas de juego. Inputs manuales, RNG desconocido y relojes impiden asumir igualdad.

## Registro obligatorio y evaluación

Cada run contiene `manifest.json` con: protocol_version, case_id, run_id, status,
profile_hash, executable_hash, resource_manifest_hash, settings_hash, initial_state_hash,
environment, input_log, artifacts (ruta/hash/tipo), monotonic_start/end, observations,
expected_source y deviations. Campos no observados son null/pending, nunca cero inventado.
El input log contiene tiempo desde inicio, dispositivo, control y press/release; cuando
haya ticks instrumentados se añaden sin reemplazar los timestamps originales.

Estados permitidos: pending, captured, compared_pass, compared_fail, inconclusive.
«Pass» requiere evidencias de ambos lados y criterios cumplidos por caso; una diferencia
sin explicar impide declarar fidelidad. Las excepciones aprobadas (aviso antiguo,
resolución y funciones modernas) se listan aparte con motivo, sin ocultar diferencias.
El usuario decide aceptación jugable/visual y confirma los resultados; tres ejecuciones
correctas no significan cobertura total del base o de las expansiones.

## Primer uso y límites

Al preparar la primera referencia, completar REF-01/02 y fijar sus estados y entradas
concretos usando la observación del usuario. No hace falta preguntar ahora por su
jugabilidad: aún se trabaja en el análisis estático autorizado. Registrar dudas cuando
afecten una decisión real, por ejemplo si el base no arranca en una copia de trabajo.

Este protocolo completa el entregable «condiciones, entradas, tiempos, imágenes,
audio, estado y resultados esperados» de F1 en forma de procedimiento; la ejecución
y la aceptación de resultados permanecen pendientes para las fases correspondientes.
