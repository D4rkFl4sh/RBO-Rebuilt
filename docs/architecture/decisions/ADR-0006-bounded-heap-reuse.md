# ADR-0006 — Reutilización acotada de memoria liberada

Estado: implementación experimental dentro de ADR-0003, 2026-11-30.

## Problema observado

Start Game agota el arena de64 MiB tras liberar58.4 MB; sólo6.8 MB de peticiones
siguen vivas. La cuarentena permanente del allocator bump convierte consumo
acumulado en agotamiento aunque los buffers temporales ya se hayan liberado.
La evidencia no justifica aumentar sucesivamente el límite ni atribuir una fuga
a la lógica original.

## Decisión

Mantener base30000000, alineación16, arena64 MiB y mapa agregado128 MiB. Registrar
asignaciones activas por dirección y tamaño de su **vida actual**. Una lista
ordenada de bloques libres combina vecinos y usa primer ajuste, dividiendo el
sobrante. Se conserva historial de asignaciones para diagnóstico; una dirección
puede aparecer en varias vidas y el historial no decide cuánto liberar.

Memory sólo reactiva un intervalo si todos sus bytes estaban en cuarentena y
pertenecen a un único mapa escribible. Antes de la validación completa no retira
ninguna protección. La reactivación parcial conserva las partes libres de ambos
extremos. Un bloque vivo no puede reutilizarse ni liberarse por un puntero interior.
La doble liberación sigue siendo error.

GlobalAlloc con inicialización a cero vuelve a poner a cero los bytes pedidos,
incluido un bloque reutilizado. El contenido de otras reservas reutilizadas no
se promete inicializado. No se ejecuta el allocator x86 original ni se incorporan
bytes ejecutables del juego como fallback.

## Alcance y límites

Es un allocator propio que satisface contratos revisados, no una réplica del
orden, fragmentación, new-handler o fallo del CRT/Windows. El agotamiento todavía
se informa explícitamente; no se inventa un resultado exitoso.

Un acceso a memoria liberada se rechaza **mientras no se reasigne**. Si la misma
dirección vuelve a representar memoria válida, un puntero antiguo con idénticos
bits no puede distinguirse de uno nuevo sin cambiar el ABI guest32. No se afirma
que se detecten todos los punteros colgantes después de una reasignación.

El historial público conserva orden y vidas repetidas. Los diagnósticos de bytes
vivos usan el mapa activo, no una búsqueda de la primera coincidencia histórica.
No cambia el alcance de fidelidad ni concede puntos de jugabilidad.

## Verificación

Pruebas de división, coalescencia en ambos órdenes, vida actual de distinto tamaño,
doble liberación y punteros interiores;10000 ciclos temporales con consumo
acumulado superior al arena pero máximo reservado estable; inicialización a cero
tras reutilización, cobertura completa/adyacente y fallo sin mutación de memoria.
Se mantienen las pruebas del límite finito y canarios de mapas vecinos.
La ejecución de Start Game en el EXE construido se registra separadamente.
