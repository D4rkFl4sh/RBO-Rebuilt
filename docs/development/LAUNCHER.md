# Launcher local de pruebas — RBO-Native

Fecha: 2026-11-30. Alcance: pruebas manuales de arranque base; no distribución
final ni aceptación de menú/jugabilidad. El usuario realiza todas las pruebas
visuales; el asistente sólo compila y hace comprobaciones sin abrir juego/GUI.

Revisión eficiente: el usuario prueba cuando lo decida y avisa al terminar
o cerrarse la ventana. Se leen registros completos entonces; no necesita esperar
monitoreo en vivo para pulsar teclas. Reservarlo para bloqueos o datos no guardados.
No se requiere una palabra de activación ni un aviso previo a la prueba.

## Entrada estable

Candidato pendiente: depth-clear-20261201-001. Abrir el mismo RBO-Native.exe,
conservar1600x900/10%, saltar logos manualmente con Numpad4 y confirmar Start Game.
Informar lo que aparezca o si se cierra. No esperar al asistente para pulsar:
los registros se revisan cuando el usuario avise que terminó. No hay arranque
ni salto automático. Cada ejecución conserva sus registros independientes.

La última prueba pasó el accessor4153A0 y terminó en40F220 sin traducir. Ahora
se incorpora su limpieza de profundidad y la llamada gráfica correspondiente.
97 regresiones, una prueba host simulada y seis casos AOT pasan sin GUI; no
demuestran taberna/jugabilidad. Demonstration435C40 aún puede fallar si se espera
en el título. Limpieza sólo por indicación del usuario.

## Volumen general

El campo **Volumen general (%)** permite elegir de0 a100. Guardar conserva la
preferencia e Iniciar la aplica a la siguiente ejecución. Cerrar y volver a abrir
el mismo RBO-Native.exe actualiza una ventana del launcher que ya estaba abierta.
Configuraciones antiguas sin ese campo usan100%. No se cambia el volumen de Windows.

0 silencia la salida;100 conserva los niveles originales de cada sonido. El
ajuste se aplica al opening y a los buffers secundarios de música/efectos, también
los compartidos con el hilo de audio. Se compone con las atenuaciones del juego;
no se atenúan dos veces primario y secundarios. Cambiarlo requiere reiniciar la
prueba; no se implementa aquí un menú de audio dentro del juego.

Se guarda volume_percent en out/launcher/settings.json y se copia sólo el valor
validado a audio-volume-percent.txt dentro de la configuración aislada de cada
prueba. No se escriben ajustes ni recursos en la copia original.

Ejecutar RBO-Native.exe en la raíz del proyecto. No hace falta otro acceso por
build. El EXE propio abre scripts/rbo_launcher.ps1; éste guarda las preferencias
en out/launcher/settings.json y ejecuta scripts/run_current_test.ps1 al pulsar
Iniciar. El runtime seleccionado está en out/launcher/current-build.json.

Para actualizar el candidato, compilar con BuildOnly, verificarlo y ejecutar:

```powershell
scripts/set_current_build.ps1 -BuildDirectory out/f4-startup/<candidato>
```

No seleccionar automáticamente la carpeta más nueva: puede ser un intento
fallido. scripts/build_launcher.ps1 recompila el mismo RBO-Native.exe sólo si
cambia su puenteC; cambios de GUI o runtime no requieren otro nombre/EXE de acceso.
Los binarios históricos anteriores se conservan como evidencia local.

## Resolución y controles

Selector640x480 a1920x1080, con modos4:3 y panorámicos. Se conserva render lógico
640x480 y se estira la presentación al cliente pedido, sin barras ni expansión
de campo de visión. GetClientRect del guest mantiene640x480; Present usa el
cliente nativo. Vídeo usa el tamaño real del cliente. No se implementa resolución
nativa ni se cambian física, escenas o viewport fuente. Ratón en presentación
escalada y mandos no se consideran validados por este selector de teclado.

Ocho acciones deP1 configurables mediante teclas de Windows convertidas a
scancodes DirectInput. Valores inicialesWASD/Numpad4/5/6/1. El noveno slot
conservaQ del preset fuente y P2/P3 siguen sin asignar en este perfil de prueba.
Cambios requieren reiniciar la prueba; la selección se guarda entre sesiones.
La ventana del juego y el acceso se llaman RBO-Native.

Tamaño fijo (requisito confirmado2026-11-30): bordes y maximización no cambian el
cliente seleccionado; el marco no es redimensionable y las propuestas de tamaño
se limitan en la capa nativa. Se puede mover por la barra de título. Cambiar la
resolución requiere cerrar la prueba y elegir otro tamaño en launcher.

640x480 describe nuestro render actual. El usuario identifica un selector hasta
1024x768 en RBOEx3Config(J); todavía no se ha trazado si esa opción de Ex3 cambia
su render interno, presentación o ambas. No declarar máximo nativo de Ex3 a
partir de la resolución del vídeo o de nuestro perfil del juego base.

Cada ejecución crea configuración independiente y copia inmutable de preferencias.
Comparte sólo AVI preparado de lectura; no comparte guardados modificables por
enlaces físicos. Resultados conserva native-errors.log, native.json y manifiestos.
Botón Resultados abre la última carpeta. Si falla antes de crear una sesión,
out/launcher/launcher-error.txt recoge el error. La X del juego termina el harness.

## Estado y límites

Opening validado por usuario en006; AVI RGB24/PCM reutilizado. Nuevos tamaños,
GUI y teclado necesitan validación manual. Los fallos posteriores a opening de
las pruebas previas son Unknown/released surface; la nueva frontera añade fill0
para texturas modernas y contexto de errores, sin ignorar objetos inválidos.
No se declara menú alcanzado por compilar esta adaptación.

Numpad4 en Caution: usuario reporta negro. Dos sesiones conservadas permanecen
en escena8 al cerrarse, sin error; no se identifica automáticamente con el fallo
de superficie de otras sesiones. Salto y tiempos se contrastarán con referencia
del original, sin forzar una transición o simular teclas en las pruebas del agente.

Las herramientas existentes permanecen bajo C:/Decompiler/Projects/tools.
OG sigue de sólo lectura; original EXE/DLL nunca ejecutado por el asistente.
