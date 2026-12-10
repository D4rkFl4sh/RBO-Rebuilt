# Referencia del base: título, Demonstration y Start Game

Referencia aportada por el usuario el 2026-11-30:
`C:/Users/admin/Videos/2026-11-30 15-07-38.mp4`.
Revisión de su grabación, sin ejecutar el juego ni modificar el vídeo.
El material derivado permanece local e ignorado en
`out/references/base-title-demo-20261130-001/`.

## Identificación y límites

El título visible indica **Version 1.100**, con Start Game, View Ranking y Exit.
Es una referencia del juego base, distinta de la grabación anterior de Ex3.
El vídeo no permite deducir el hash del ejecutable grabado. El binario base
usado como entrada de construcción sigue identificado por su manifiesto local.

Duración 315.850 s, 1920×1080, captura a 60 fps, 124697077 bytes y una pista de
audio presente. En esta revisión no se evaluó el audio. La frecuencia de captura
no prueba la frecuencia de cálculo del juego. SHA-256 del MP4:
`9cd5f7bd808c4cb015382a9da57ca37ac2537a3afa8951fa89d1f1d33289e6ab`.
No se usa la velocidad del opening grabado como referencia: el usuario identifica
esa reproducción como anómala y ya validó el reproductor de RBO-Native.

## Secuencia observada

Tiempos aproximados de fotogramas muestreados; no son nuevas demoras del runtime.

| Tiempo del vídeo | Observación |
|---|---|
| 20–31 s | Título del base con sus tres opciones |
| 32–33 s | Fundido desde título e inicio de la demostración |
| 33–91 s | Partida automática visible con logo, DEMONSTRATION y PUSH BUTTON TO START! |
| 92–94 s | Fundido de la demostración y regreso al título con otro fondo |
| 95–97 s | Salida del título, taberna y pregunta por número de jugadores |
| Después | Selección/configuración de participantes y personajes en la taberna |

La grabación distingue tres comportamientos: esperar en el título activa una
partida de demostración; desde ella se puede volver al título; Start Game abre
la taberna antes de una partida. El muestreo por sí solo no identifica la tecla
exacta ni demuestra si el retorno concreto observado se debió a un botón o al
final del replay. No medir el tiempo de inactividad desde el inicio del MP4.

## Correspondencia estática y bloqueos actuales

La rutina 46C170 conserva el contador original en 026AAE68 y el umbral 1800;
reinicia el contador al detectar entrada. Su activación depende del estado del
título. Se registra el umbral en ticks, sin imponer una duración a partir del MP4.

Dos pruebas de Start Game con start-path-ime001 fallan en el formateador CRT,
retorno 43D1FD. 43D1D0 prepara el nombre literal `set_command_check_data`, sin
argumentos variables, antes de buscar ese comando en los datos de script. Se
añade copia ANSI para formatos sin %, sin leer un tercer argumento inexistente.
No se omite la búsqueda ni se fuerza su resultado. Llegar a este punto no acepta
la taberna ni todo el lenguaje de scripts.

La tercera prueba, menu-20261130-150109-ac3efd78, falla en 435C40, retorno43927A,
desde la inicialización de escena0/1. Es una ruta distinta de la escena4 de
Start Game, consistente con la transición a demostración. La traza de error no
guarda entradas de teclado ni prueba por sí sola qué hizo el usuario.

Se analiza estáticamente 435C40 y sus dependencias nuevas: 965 instrucciones,
44 propietarios de función y 101 entradas directas incluyendo destinos ya
compilados. El recorrido nuevo no deja saltos indirectos sin resolver; no
demuestra cobertura de toda la demostración, ni de las ramas dinámicas de
funciones antiguas. Se conserva el grafo bajo
`out/f4-startup/demo-analysis-20261130-001/`. Es análisis, todavía sin incorporar
esa raíz al perfil AOT. El timer no se desactiva y no se sustituye la demostración
por un vídeo ni por una pantalla simulada. Esperar puede seguir deteniendo el
candidato en el destino no traducido mientras se completa esa lógica.

## Próxima comprobación manual

En el candidato start-literal-20261130-001, seleccionar Start Game al aparecer
el menú. Comparar el avance hacia la taberna y la pregunta de jugadores con esta
referencia. No se exige que esta corrección reproduzca ya la demostración.
El usuario continúa realizando las pruebas visuales del ejecutable construido.
