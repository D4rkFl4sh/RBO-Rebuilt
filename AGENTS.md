# Instrucciones de trabajo de RBO Native

- El usuario dirige el proyecto y valida jugabilidad, presentación y controles.
- Consultar `docs/PROJECT_SPECIFICATION.md` y los ADR vigentes antes de cambiar la arquitectura.
- La instalación original indicada por el usuario es de solo lectura. No ejecutar
  el juego desde ella ni escribir, renombrar, borrar o convertir archivos en ella.
- Mantener archivos derivados de la copia del usuario en directorios locales
  ignorados por Git. No distribuir recursos, ejecutables ni código generado del juego.
- No subir el repositorio a GitHub hasta que el usuario lo autorice después de
  alcanzar una demostración jugable.
- No utilizar DeepSeek.
- Las herramientas descargadas para el proyecto deben guardarse bajo
  `C:\Decompiler\Projects\tools` (preferentemente en su subcarpeta `rbo-native`).
  Registrar origen, versión/commit y cualquier adaptación local. No instalar
  nuevas herramientas dentro de OG ni del árbol de código de RBO Native.
- En cada cambio, actualizar `docs/development/CHANGELOG.md`: qué se hizo, archivos
  creados/modificados, propósito, comprobaciones y resultado, límites y pendientes.
  Registrar también instalación de herramientas y cambios de configuración.
- No inventar pruebas ni equiparar compilación, generación de código o apertura
  de una ventana con compatibilidad del juego.
- Organizar las funciones analizadas/generadas por responsabilidad y comentar
  grupo, dirección fuente, entradas/efectos y grado de certeza. Conservar nombres
  por dirección como referencia; no presentar hipótesis como símbolos originales.
  Mantener cuerpos derivados locales separados de los metadatos publicables.
- No informar uso de Codex salvo petición explícita del usuario (aclaración del
  2026-11-30). Si lo solicita, consultar lectura real sin guardar identificadores.

- Desde2026-11-25, todas las pruebas visuales las realiza exclusivamente el usuario.
  Preparar ejecutables e instrucciones; no abrir visores ni automatizar inspecciones
  visuales. Se permiten compilación y comprobaciones estáticas sin iniciar el juego.

- Excepción solicitada2026-11-30: el asistente puede reproducir y comprobar los
  cierres de Start Game en el ejecutable construido mediante pruebas propias y
  control de su interfaz, para reducir las repeticiones manuales del usuario.
  Esto no autoriza ejecutar la instalación original. La aceptación de jugabilidad
  y la comparación final con el original siguen correspondiendo al usuario.
- En la prueba coordinada solicitada después, el asistente inicia el EXE y revisa
  registros; el usuario pulsa Numpad4. No enviar teclas ni controlar la ventana
  durante esa prueba. No reactivar control automático sin una nueva indicación.
- Después de preparar y verificar una corrección, informar brevemente del resultado.
  No usar una palabra de activación ni exigir un aviso antes de la prueba.
  No abrir automáticamente el juego ni enviar entradas al terminar una compilación.
- En pruebas de Start Game el usuario saltará opening con Numpad4/Button1 durante
  los logos. Registrar esa ruta; ausencia de reproducción del opening no es fallo.
- La limpieza se inicia sólo cuando el usuario lo indique. Se retiró el disparo
  automático por cuota de5 horas; no crear monitores ni avisos para ese umbral.
- Para reducir consultas durante pruebas manuales, preferir leer registros completos
  cuando el usuario avise que terminó o se cerró.
  no es necesario vigilar mientras el usuario pulsa teclas. Monitoreo en vivo sólo
  si hace falta capturar un bloqueo o información que no queda guardada.
- Confirmado2026-12-01: el usuario inicia y salta logos manualmente; leer registros
  cuando informe el resultado. No requiere «iniciaré» ni observación en vivo.

- Preferencia actualizada el 2026-11-30: mantener la carpeta lo más ordenada y
  liviana posible, conservando el progreso, la evidencia y la reproducibilidad.
  El usuario retiró el límite fijo de 150 GB; no volver a imponerlo. No crear ni
  reactivar avisos periódicos sin una solicitud explícita.
