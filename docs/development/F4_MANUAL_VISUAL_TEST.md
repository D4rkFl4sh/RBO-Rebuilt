# Primera prueba visual de F4

Alcance: comprobar la presentación nativa del primer aviso de arranque. El
recorrido traducido carga los recursos de la copia del usuario, dibuja el fundido
y se detiene al llegar a la imagen completamente visible. La imagen queda fija
para inspeccionarla. El visor muestra ahora un área de **1024×768**, en proporción
4:3; el cambio se aplica al terminar el fundido. Todavía no hay título, menú ni jugabilidad en esta prueba.
Esto no cierra F4 ni acredita sus puntos de aceptación.

## Cómo abrirla

1. Abre `C:\Decompiler\Projects\RBO-Native\out\manual-tests\INICIAR_PRUEBA_VISUAL.cmd`.
2. Espera a que termine la preparación y aparezca la advertencia completa. No
   interactúes con la ventana durante la preparación de esta primera prueba.
3. La ventana se rotula **RBO Native - Prueba visual F4 - 1024x768 (Esc para cerrar)** al
   quedar lista. Puedes cerrarla con Esc o con la X; también termina a los cinco
   minutos de observación.

La prueba ejecuta el programa construido, no el ejecutable original. Usa el
idioma y las imágenes presentes actualmente en la instalación. No restaura el
japonés ni cambia sus archivos. La configuración y los guardados de cada prueba
son copias independientes fuera de la instalación original.

## Qué comprobar y comunicar

- Si aparece la advertencia completa, legible y con colores correctos.
- Si se ve toda la imagen y el marco de la ventana, sin recortes o desplazamientos.
- Si Windows permite minimizarla, si al restaurarla conserva la imagen.
- Si Esc y la X cierran la ventana. Puedes repetir la prueba para comprobar ambos.
- Si ocurre un fallo: describe lo observado y conserva la carpeta de resultados.

Se evalúa el tamaño del visor, además de la imagen. Controles de juego, música,
combate y configuración de resolución del juego completo siguen pendientes.
El objetivo de esta observación es detectar problemas de presentación antes de
continuar hasta el título y el bucle normal del juego.

## Resultados y reproducción

Cada ejecución crea una carpeta nueva en `out/manual-tests/`, con:

- `run-manifest.json`: build, hash del programa, duración y semillas utilizadas.
- `configuration/`: copias propias de configuración y ranking, y `intro-frame.bmp`.
- `native.json` y `native-errors.log`: estado y diagnósticos del programa.
- `completion.json`: resultado, tiempo y ruta de captura cuando termina normalmente.

El script reutilizable es `scripts/start_visual_test.ps1`. Verifica el hash del
programa contra su manifiesto, crea copias sin enlaces físicos y comprueba el
límite de almacenamiento de 150 GB con una reserva antes de cada prueba.
El tamaño se selecciona mediante `-PreviewSize 1024x768` (predeterminado) o
`-PreviewSize 640x480`. Los builds históricos sólo admiten la segunda opción.
Las capturas técnicas BMP conservan sus 640×480 originales; se amplía la
presentación de la ventana para inspeccionarlas sin cambiar la lógica del juego.
No elimina resultados históricos. El CMD es un acceso local al build validado;
no es el launcher definitivo del producto.

Los resultados y las capturas pueden contener material de la copia del juego.
Permanecen en el directorio local ignorado por Git.
