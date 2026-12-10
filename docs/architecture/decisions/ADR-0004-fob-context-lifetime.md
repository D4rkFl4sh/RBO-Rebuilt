# ADR-0004 — Salida del intérprete FOB al destruir su contexto

- Estado: corrección autorizada expresamente por el usuario el 2026-11-22.
- Alcance: ejecutable base identificado; frontera AOT 0x428D2C.
- Relación: PROJECT_VISION.md y ADR-0003; no modifica la semántica general de CPU.

## Evidencia y problema

En el recorrido GetVersion, el script libera su propio módulo y contexto e
intenta restaurar módulo0. El valor de retorno global ya es2. Al continuar el
bucle, el código fuente lee dos bytes de una asignación liberada de 72 bytes
en 0x428AEC. El runtime lo rechaza según su contrato de memoria.

La misma lectura se observó en x86 aislado con respuestas Win32 grabadas y
seguimiento de asignaciones. Esa referencia no reproduce el asignador CRT real
ni demuestra qué bytes recibiría un acceso inválido al ejecutar el juego original.
No se ejecutó el EXE original como proceso. Evidencia local:
script-release-observation-20261122-001 y script-restore-differential-20261122-001.

## Decisión

Antes de repetir el bucle del intérprete FOB en 0x428D2C, comprobar el estado del
contexto actual. Si fue destruido, señalar fin mediante el parámetro de salida
original y seguir el retorno normal ya compilado. Un contexto vivo continúa
sin cambios. Índice/estado/destino inválidos producen error explícito.

La corrección no escribe el resultado GetVersion, no mantiene artificialmente
viva la memoria liberada y no desactiva sus protecciones. No interpreta x86.
Se implementa en compatibility.rs y se inserta en el bloque AOT conocido,
identificado por hash de fuente, función y dirección.

Cada salida se cuenta fuera del estado de CPU. El manifiesto declara el ajuste
FOB_CONTEXT_DESTROYED y el comparador exige --approved-fob-context-fix para builds
que lo declaran. La referencia x86 de comparación incorpora expresamente la misma
regla de vida: el pase resultante no se presenta como equivalencia literal con
el programa sin modificar. El modo que observa el defecto original se conserva.

## Validación y límites

- Pruebas propias: contexto destruido termina, retorno/CPU se conservan, contexto
  vivo mantiene salida y errores de contexto/destino no generan eventos.
- engine-script-lifetime-20261122-001: retorna del ejecutor FOB con resultado2,
  un ajuste y cero módulos cargados; tres comparaciones con la regla aprobada pasan.
- Las pruebas previas de acceso tras liberar continúan pasando: no hay excepción
  global para memoria de scripts.
- El efecto en jugabilidad completa sigue pendiente de F5 y pruebas del usuario.
  No se declara validado por estas pruebas de arranque. Otras rutas de scripts
  requieren cobertura antes de reclamar compatibilidad general.
