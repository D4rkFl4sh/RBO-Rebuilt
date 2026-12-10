# F3 — Aceptación del contexto de ejecución y servicios mínimos

Fecha: 2026-11-23. **F3 completa: 15/15.** Proyecto: 35/100 puntos de
planificación; jugabilidad verificada: 0. La siguiente fase es F4.

## Alcance aceptado

El ejecutable Rust construido desde la copia identificada recorre el corte
acotado de inicialización hasta **0x439D10**, con CPU/memoria comprobadas,
imports tipados, callbacks y dispositivos mínimos, archivos/recursos/relojes
y worker de audio. La ejecución utiliza código Rust AOT; el PE original se
trata como datos y entrada del constructor, sin ejecutar su x86 en el runtime.

No se ha llegado al título ni se ha validado jugabilidad. Esta aceptación no
significa que esté traducido todo el juego ni que todos sus imports funcionen.
Los 288 cuerpos registrados y las pruebas no son la medida de los puntos.

| Bloque | Puntos | Evidencia |
|---|---:|---|
| CPU, memoria y ABI del corte | 5/5 | F3_CPU_ACCEPTANCE.md |
| Constructor local y diagnóstico | 2/2 | Manifiestos/builds y revisión de entradas |
| Imports, callbacks, COM y composición I1–I4 | 4/4 | F3_SERVICE_ACCEPTANCE.md y resultados I4 |
| Archivos, recursos, relojes e hilos S1–S4 | 4/4 | F3_SERVICE_ACCEPTANCE.md y resultados S4 |

## Cierre de I4

El prefijo real prepara su ventana y dispositivos. Antes de cerrarlos se
inserta **un diagnóstico explícito**, que utiliza esa misma raíz DirectSound,
ventana, VM y dispositivos gráficos. Ejecuta constructor418080, Play418380,
worker417F20/refill417C50 hasta EOF y Stop418490 sobre PCM propio silenciado.
El WndProc fuente atiende mensajes WM_NULL mientras trabaja el hilo.

Se verifican patrón PCM inicial en el buffer nativo, silencio final, pares
Lock/Unlock, conservación de CPU y pila viva incluida en la captura, raíz de
audio y propiedad gráfica; se retiran las regiones del worker. La región propia
de fixture de 4096 bytes está declarada y se descarta con la VM. Se comprueban
releases de hijos y la limpieza conjunta de audio, entrada y gráficos.

El comparador conserva el estado registrado al corte **antes** del diagnóstico
para contrastar el prefijo con instrucciones x86 aisladas y respuestas Windows
observadas. Los bytes muertos bajo SP pueden reutilizarse: no se presentan como
pila intacta ni se ocultan cambios de la parte viva. El diagnóstico PCM no se
presenta como parte del recorrido original hacia el título.

## Resultados de cierre

- **15/15 casos de composición:** tres variantes normales y cuatro fallos de
  audio por tres variantes. Buffer, Notify, posiciones y creación de hilo
  fallidos recorren la limpieza fuente y conservan los dispositivos del prefijo.
- **18/18 casos de fallos gráficos:** superficie primaria, render, profundidad,
  dispositivo, transform y viewport, tres variantes cada uno. Fallos controlados
  de contrato, sin afirmar haber provocado averías reales del hardware.
- Revisión final de CreateThread: NULL/LastError real se devuelve al caller
  fuente antes de la limpieza; presupuestos sin hilo iniciado retiran su contexto.
  El build final repite correctamente composición normal3/3 y fallo de hilo3/3.
- **104 pruebas Rust y 10 Python**, más prueba explícita de audio local. Formato
  Rust comprobado. Oráculos S4 verifican constructor, fallos, streaming/EOF y
  creación/parada; 50 cambios de pista en una VM cierran150 eventos/50 hilos,
  reciclan tres slots y restauran memoria/CPU.
- Auditoría de **183 archivos originales** coincide con el checkpoint anterior.
  No se ejecutó el EXE original ni se publicaron recursos o código derivado.

Datos comprobables y rutas de informes en [F3_ACCEPTANCE_RESULTS.json](F3_ACCEPTANCE_RESULTS.json).
Build final: `out/f3-init/engine-i4-final-20261123-001`. Informes, código generado,
imágenes PE y binarios permanecen locales bajo `out`, ignorados por Git.

## Límites y diferencias explícitas

Se conservan las decisiones aprobadas de omitir el aviso antiguo y terminar el
contexto FOB destruido manteniendo versión2. La proyección D3D7→9 sigue ADR0005;
no se afirma equivalencia literal entre ambas APIs ni entre Windows XP y11.

Sólo se aceptan contratos observados/revisados. Hay límites experimentales:
16 hilos simultáneos, 64 identidades COM concurrentes, sombra PCM única de2MiB,
formatos/métodos de dispositivo acotados y ventana640x480 del perfil de prueba.
Se reciclan las identidades de audio; otros usos futuros se revisarán al alcanzarse.
El contador global de handles también varía con el SDK independiente: se verificó
propiedad concreta, no un total global constante de recursos de Windows.

No se validaron audio del juego/PAC en streaming, mezcla perceptual, tiempos
idénticos entre hardware, todos los mandos, traducciones, expansiones, carga de
texturas y dibujo/presentación del juego, arranque visual ni cierre original
completo. La limpieza del harness es host; el Stop del audio sí es código fuente.

## Entrada a F4

Continuar desde439D10 hacia la inicialización visual y el título original.
F4 exige secuencia de inicio real, gráficos/animación, audio/vídeo y primer
launcher con construcción/configuración inicial. El usuario realizará las
primeras pruebas visuales; F5 buscará una sección del base jugable.
