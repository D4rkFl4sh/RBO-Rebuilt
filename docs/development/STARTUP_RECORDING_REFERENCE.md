# Referencia visual de arranque aportada por el usuario

La nueva referencia del juego base v1.100, incluida Demonstration y entrada a
la taberna, se documenta en [BASE_TITLE_DEMONSTRATION_REFERENCE.md](BASE_TITLE_DEMONSTRATION_REFERENCE.md).
La grabación de Ex3 descrita a continuación se conserva como referencia separada.

Fecha: 2026-11-24. La grabación se revisó localmente, sin modificarla ni subirla.
Metadatos, hashes, fotogramas y resultados de análisis permanecen en
`out/references/startup-recording-20261124-001/`, ignorado por Git.

## Perfil y alcance

El título visible corresponde a **Extra Scenario Vol.3, versión 1.4.000**.
El usuario indica que `RBO_Ex3.exe` y `RBO_Ex3J.exe` tienen el mismo comportamiento
en su copia con parche de idioma. Esto identifica la referencia como Ex3, sin
afirmar que ambos binarios tengan el mismo hash o las mismas direcciones.

El ejecutable que se está recompilando para el juego base es **`rbo.exe`**,
SHA-256 `961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
Las futuras referencias específicas del base deben usar ese perfil. No trasladar
el título, las opciones de Ex3 o sus direcciones al base por semejanza.

La grabación permite observar la advertencia, logos, transiciones, contenido del
opening y llegada al título de Ex3. El usuario aprobó visualmente la primera
advertencia del build023: «Se ve bien». Esto no equivale a aceptar todo F4.

## Observación aproximada de la grabación

Vídeo H.264 de 67.450 segundos, 1920×1080, 60 fotogramas/s. La imagen del juego
ocupa una región central 4:3 con bandas laterales. Los 60 fotogramas/s describen
la captura; no demuestran la frecuencia de cálculo del juego ni la del MPG.

| Tiempo de la grabación, aproximado | Imagen observada |
|---|---|
| 0–3 s | Negro/preparación; no se conoce el instante exacto de creación del proceso |
| 4–10 s | Advertencia CAUTION del parche actual y su salida por fundido |
| 11–13 s | Logo French-Bread sobre fondo claro |
| 14–15 s | Logo japonés 春風亭工房 |
| 16 s | Special Thanks / GRAVITY |
| 17 s | Transición oscura hacia la película |
| 20–60 s | Secuencia animada del opening |
| 61–64 s | Logo RBO al final de la película y salida por fundido |
| 65–67 s | Título y opciones de Extra Scenario Vol.3 |

Los intervalos proceden de muestreo visual, no de un trazado del proceso.
No fijar demoras del programa a estos tiempos de captura.

## Anomalía del opening

El usuario informa de reproducción acelerada y audio dañado en sistemas modernos.
Indica que no ocurría en Windows XP y que cambiar las propiedades de
compatibilidad actuales no lo corrige. Se registra como problema de reproducción
que debe corregirse, no como comportamiento fiel que deba conservarse.

La pista de vídeo de `DATA/Movie/opening.mpg` fue decodificada por la herramienta
de análisis. Sus metadatos indican:
MPEG-1 Video, 640×480, audio MP1 estéreo de 44100 Hz y duración de contenedor
aproximada de **96.017 s**. La pista MP1 se identifica por metadatos; todavía
no se valida su reproducción nativa en esta revisión. FFprobe informa `avg_frame_rate=30000/1001` y
`r_frame_rate=60000/1001`; esos campos por sí solos no explican la causa del fallo.

La comparación aproximada de imágenes relaciona ocho de nueve muestras con una
pendiente de **2.016 segundos de película por segundo de grabación**, compatible
con una aceleración cercana a **2×**. El ajuste robusto tiene residuo RMS de
0.180 s; se excluyó la correspondencia de 50 s por inconsistencia temporal y
se conservó el resultado original como dato incierto. Son estimaciones con
muestreo y compresión, no una medición exacta del reloj del juego.

La grabación contiene una pista AAC digitalmente silenciosa: máximos y mínimos
decodificados cero, pico/RMS negativos infinitos. Es coherente con la indicación
del usuario de haber grabado sin sonido. No valida música, voces, calidad de
audio ni sincronización audiovisual.

La meta de reproducción nativa es recuperar duración, ritmo y sincronización
correctos utilizando las marcas de tiempo del medio y comprobando su audio.
No acelerar el opening para hacer coincidir los 67.45 s de esta grabación.
El decoder, reloj y causa concreta del fallo todavía requieren investigación.

## Evidencia y reproducción del análisis

- `provenance.json`: entradas, SHA-256, tamaños, declaraciones del usuario y alcance.
- `probe.json` / `opening-probe.json`: contenedores y pistas mediante FFprobe.
- `audio-stats.log`: verificación de silencio mediante `astats`.
- `overview.png`, `first18.png`, `last8.png`, `opening-overview.png`: muestras visuales.
- `opening-timing-match.json`: errores de correspondencia, ajuste simple conservado
  como sensible a un valor atípico y ajuste robusto utilizado para la estimación.

Se reutilizó FFmpeg/FFprobe existente en el directorio compartido de herramientas:
`N-128100-gceb466cbcd-20261026`. No se descargaron herramientas ni se añadió una
dependencia multimedia al producto.

El matching decodifica gris a 64×48: película a 4 fps; grabación a 2 fps, recortando
el centro de 1440×1080 desde x=240. Compara error cuadrático medio por muestra;
el ajuste inicial Theil–Sen rechaza residuos superiores a 0.75 s y recalcula por
mínimos cuadrados con las ocho correspondencias restantes. La muestra rechazada
no se fuerza a otra posición. No se distribuyen estos fotogramas con el código.
