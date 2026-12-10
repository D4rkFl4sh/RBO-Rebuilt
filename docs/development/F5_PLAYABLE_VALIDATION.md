# F5 — Entrega jugable y comprobación posterior

Decisión vigente, 2026-11-22: v0.5.0 entrega una sección jugable del base con
controles/resolución y pruebas por logs/vídeos con audio. v0.7.0 ofrece todo el
contenido base accesible para alfa/beta; expansiones completas para v1.0.0.

## Entrega para jugar

El launcher permite configurar resolución y controles e identifica el perfil
soportado. v0.5.0 no exige expansiones; su selector funcional llega con F7 hacia
v1.0.0. Declarar versiones/hash y contenido probado; disponer de assets no
demuestra compatibilidad de las reglas de las expansiones.

El usuario realiza las pruebas de jugabilidad, configuración y presentación.
Se aceptan diferencias experimentales documentadas antes de la validación final;
no se acepta afirmar compatibilidad, precisión o pruebas que no se hayan obtenido.

## Evidencia por sesión

- Identidad del build y del perfil original, plataforma y ajustes empleados.
- Perfil de contenido, personaje, escenario, semilla/estado inicial cuando se
  conozcan y pasos o entradas que permitan repetir el caso.
- Logs de carga, errores, tiempos y eventos relevantes, con tiempo relativo
  común a la grabación; incluir detalle suficiente para localizar discrepancias.
- Vídeo con audio interno del juego para revisar movimiento, animación, combate,
  presentación y sincronización. Si la captura pierde frames/audio, registrarlo.
- Resultado esperado/observado y momento exacto de la diferencia, clasificados
  como bloqueo jugable, diferencia de lógica, presentación o problema de captura.

Comparar con referencia autorizada desde una copia de trabajo separada: jamás
modificar ni ejecutar el juego desde OG. Alinear entradas/estado y condiciones
cuando sea posible; documentar diferencias de condiciones y límites de comparación.
Las grabaciones no reemplazan las pruebas de estado ni garantizan determinismo.

## Uso de la evidencia

Primero reproducir el caso; después investigar el código traducido o la frontera
con Windows que explique la diferencia. Evaluar glitches individualmente desde v0.5.0: no todos deben reproducirse;
preservar la jugabilidad y registrar decisiones sin confundir fallos del port. Las
correcciones de fidelidad y su regresión se cierran progresivamente hasta F8/1.0.0.

Logs, grabaciones, audio y cualquier derivado del juego permanecen locales bajo
directorios ignorados por Git. No se publican ni suben automáticamente. La captura
es una capacidad pendiente: este documento no afirma que ya esté implementada.
