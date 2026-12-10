# Revisión de la documentación de RBO Recomp

Fecha: 2026-11-16. Destino: investigación de RBO Native, especificación v0.1.
Decisión del usuario: posponer la subida a GitHub hasta disponer de algo funcional.

## Resultado

La carpeta contiene evidencia aprovechable para investigar formatos y comportamiento,
pero no una especificación fiable lista para implementar. Los avances PAC son
reproducibles; los informes DAT mezclan observaciones correctas con errores de layout.
El manual aporta una advertencia fundamental sobre temporización: distingue 60 de
dibujo y 120 de cálculo. El lanzador tiene su propia historia de pruebas y no es
una implementación del motor nativo.

## Alcance y método

Origen: carpeta local `Ragnarok Battle Offline Recomp` indicada por el usuario.
Se localizaron 51 documentos/datasets: 18 Markdown, 25 TXT, seis HTML, un PDF de
14 páginas y un CSV. Se añadieron 13 logs como evidencia auxiliar: 64 fuentes en total.
La carpeta `docs/` no contiene archivos. No se encontraron DOCX u otros documentos
de texto enriquecido en el recorrido.

Todos esos archivos se leyeron mediante herramientas locales para identificación,
hash, decodificación, extracción de texto y análisis por temas. Se contrastaron los
informes con las salidas de Ghidra y con los dos inspectores Python históricos,
sin ejecutar esos inspectores. Los volcados extensos se examinaron por estructura,
funciones relevantes y referencias; esto no es una auditoría de corrección de cada
función descompilada. El CSV se recorrió completo y se recalcularon sus recuentos.
El PDF se extrajo completo; se revisó visualmente su primera página para comprobar
la disposición de tablas y símbolos. No se hizo una inspección visual página por página.

Los HTML japoneses se decodificaron como CP932. `RBO.txt` y `RBO_ex1.txt` son texto
chino decodificable como GB18030; tratarlos como japonés produce texto corrupto.
Los informes históricos también contienen algunos errores de codificación.
La procedencia de un documento no sustituye su verificación. Los nombres con
`deepseek` se conservaron como identificadores históricos; no se invocó ese servicio.

Se realizaron lecturas adicionales acotadas de los 12 PAC originales y de tres DAT
embebidos, sin extraerlos a disco, para resolver contradicciones centrales.
No se ejecutó el juego, ningún script histórico, Ghidra ni el lanzador. No se
modificó la carpeta de referencia ni OG. No se subió nada a GitHub.

Fuentes identificadas por ruta relativa, tamaño y SHA-256 en
[DOCUMENT_CATALOG.json](DOCUMENT_CATALOG.json), con evaluación individual en
[DOCUMENT_REGISTER.md](DOCUMENT_REGISTER.md). Las comprobaciones nuevas constan en
[RECOMP_FORMAT_CHECKS.json](RECOMP_FORMAT_CHECKS.json). Los textos extraídos,
imágenes de revisión y datos privados intermedios permanecen en `build/`, ignorado
por Git. No se copiaron manuales, recursos, pseudocódigo ni la captura CSV a `docs/`.

## 1. Tres objetivos distintos en la misma documentación

| Material | Objetivo | Aplicación a RBO Native |
|---|---|---|
| `Analisis/RBO_Roadmap.md` | Recompilación estática, funciones traducidas, imagen del EXE en 0x400000; herramientas Rust | Antecedente; no reemplaza la especificación actual |
| README, Launcher y notas técnicas | Ejecutar el EXE original mediante Windows y opcionalmente dgVoodoo2 | Fuente de observaciones del original, no arquitectura del nuevo motor |
| Contexto maestro actual | Motor modular independiente, C++20/CMake, sin ejecutar el EXE original | Es la dirección vigente |

El roadmap antiguo incluye macOS, Android, iOS, rollback, interpolación, varios
backends y conversión de assets. No se incorporan automáticamente como compromisos.
La preferencia por 60 Hz allí registrada es una decisión de diseño histórica,
no una medición suficiente del original. Su propio texto dice a la vez
«confirmado» y «por confirmar». Tampoco se debe importar código traducido del
ejecutable como si fuera código original de RBO Native.

## 2. Identidad de los ejecutables

Los inventarios 01–04 usan una instalación histórica distinta. Se cotejaron los
hashes publicados en `02_dependencias.md` con el inventario OG del 16 de noviembre:

| Referencia histórica | Relación con OG actual |
|---|---|
| `rbo.exe`, `rbo_ex1.exe`, `rbo_ex2.exe` | Sus SHA-256 coinciden con los registrados en OG |
| `backups/RBO_Ex3.exe`, hash `05b14b…b8dc0` | Coincide con OG `RBO_Ex3J.exe`, 671.744 bytes |
| `RBO_Ex3.exe`, hash `fd6537…be8d`, 757.760 bytes | No coincide con OG `RBO_Ex3.exe` |
| OG `RBO_Ex3.exe`, hash `7126d2…6edb5`, 671.948 bytes | Es el objetivo descrito en las pruebas posteriores del lanzador |

El proyecto Ghidra de octubre documenta la importación del EXE de `backups`.
Sus direcciones deben asociarse a ese hash. Los volcados de arranque posteriores
usan nombres de programa sin dejar un hash inequívoco en su cabecera; no basta el
nombre `RBO_Ex3.exe` para transferir automáticamente cada dirección a la variante OG.
Los informes antiguos muestran wrappers locales Xidi/ReShade que no están en la
raíz OG actual. Sus cargas y dependencias no describen una instalación limpia universal.

## 3. PAC: resultado útil, con límites concretos

La hipótesis inicial de XOR fijo de un byte falló porque solo explica el nombre
de la entrada cero. El escaneo de nombres en payloads tampoco produce un índice:
hay coincidencias accidentales y nombres internos de imágenes/personajes.
`03b_pac_nombres.txt` está vacío; no es una lista de recursos faltantes.

La estructura propuesta posteriormente y contrastada ahora es:

- Cabecera little-endian de ocho bytes: flag y cantidad XOR `0xE3DF59AC`.
- Registros de 68 bytes: transformación de los primeros 59 bytes del nombre
  dependiente de entrada y posición; offset en +60, tamaño XOR en +64.
- Transformación del nombre: byte `(i,j)` XOR `((i*j*3 + 0x3D) & 255)`.
- No se debe afirmar que el byte 59 siempre sea un terminador válido sin comprobarlo.

| Archivo | Entradas comprobadas |
|---|---:|
| BG01 / BG02 | 37 / 40 |
| BGM / CG | 59 / 88 |
| DATA01 / DATA02 | 183 / 70 |
| ETC | 60 |
| Ex1Disc / Ex2Disc / Ex3Disc | 383 / 316 / 140 |
| SE / Update01 | 200 / 63 |

En total, 1.639 entradas. Los 12 flags valen 1. En cada archivo el primer payload
empieza tras el directorio, las entradas son contiguas, sus rangos están dentro del
archivo y la última termina exactamente al final. Esto confirma la estructura del
índice para esta instalación. No prueba todos los formatos internos ni otras ediciones.

La descripción genérica «archivos comprimidos» de los catálogos no está demostrada:
el índice ofuscado y los payloads legibles son hechos distintos de compresión.
La rama flag=0 no está validada con datos actuales. Su fórmula histórica simplificada
no debe adoptarse: el pseudocódigo incluye límites a `0x2173`, desplazamientos y
lecturas parciales que requieren reconstrucción y pruebas propias.

`pac_dir_deepseek.py` confirma el algoritmo básico, pero no es un lector endurecido:
puede pedir una lectura enorme a partir del contador, la validación de rangos es
incompleta, y `--dump` escribe/sobrescribe un destino. La afirmación «solo lee» se
refiere a la fuente, no a todos sus efectos. No se ejecutó ni se incorporó ese código.

## 4. DAT: correcciones antes de implementar

### La cabecera no son seis offsets independientes

En `08_formato_dat_deepseek.md` se interpreta 0x20–0x34 como seis inicios de sección.
Las lecturas actuales de IZU_AWA, ACOLYTE_F y MAGICIAN_F muestran una interpretación
coherente como cuatro pares `(offset, longitud)` desde 0x20 hasta 0x3F.
Los pares son contiguos y el último termina en el tamaño exacto del DAT.

Ejemplo ACOLYTE_F:

| Par | Offset | Longitud | Fin |
|---|---:|---:|---:|
| 0 | 0x40 | 0x4B868 | 0x4B8A8 |
| 1 | 0x4B8A8 | 0x47CBAC | 0x4C8454 |
| 2 | 0x4C8454 | 0x884EF0 | 0xD4D344 |
| 3 | 0xD4D344 | 0x4000 | 0xD51344 |

La firma coincide con `HAN2RBO ` en las tres muestras. La naturaleza exacta de cada
par sigue abierta; no se equiparan automáticamente a parámetros, animaciones,
sonido o píxeles. Los supuestos «64 bytes de configuración» y porcentajes de
secciones calculados restando esos campos deben descartarse como base de formato.
Tampoco se ha demostrado que los últimos 0x4000 bytes sean mero relleno prescindible.

### La tabla de punteros no se limita a ocho

`09_patrones_dat_deepseek.md` dice que el bloque empieza en `H[0x2C]`; eso mezcla
notación de índice y offset y contradice el inspector, que usa `H[10]` (byte 0x28).
El inspector además corta con `d[s2:H[11]]`, usando como fin lo que encaja como
longitud; la lectura correcta de ese par debe terminar en `s2 + H[11]`.
Por ello los tamaños y observaciones del «resto de sección» históricos son incompletos.

Entre +0x18 y +0xFB8 caben exactamente 1.000 palabras de 32 bits. El cargador
`FUN_00405ea0` recorre 1.000 posiciones y divide diferencias de offset entre `0x5C`.
La lectura actual arroja:

| DAT | Punteros no nulos | Punteros distintos | Posiciones de tabla |
|---|---:|---:|---:|
| IZU_AWA | 6 | 6 | 1.000 |
| ACOLYTE_F | 482 | 482 | 1.000 |
| MAGICIAN_F | 396 | 396 | 1.000 |

En estas muestras todos los no nulos son congruentes con base `0x8CBC` y paso
`0x5C`. La diferencia observada `0xE60` equivale a 40 unidades de `0x5C`; no demuestra
ocho bloques globales ni registros de fotograma de 32/40 bytes. El índice debe
investigarse sin confundir ranuras, patrones, listas y fotogramas.

Otros saltos de inferencia a evitar:

- No encontrar la firma como inmediato no demuestra ausencia de toda validación.
- Variaciones de mayúsculas en nombres no prueban comparación sin distinguir caja.
- Entropía y valores parecidos a colores no prueban BGRA ni compresión.
- Valores 500/1000 o 3333/6666 no prueban milisegundos o porcentajes.
- Las advertencias de Ghidra y variables de pila absurdas indican tipos/ABI sin
  recuperar; su salida no es código C directamente compilable o una especificación.
- `param_3[0x1773]` en el pseudocódigo es indexación de palabras, no necesariamente
  un desplazamiento de 0x1773 bytes como resume el informe.

## 5. Temporización: evidencia del manual frente a 60 Hz asumidos

En `GameCopy/manual/main.htm`, sección sobre el indicador FPS, el manual describe
el número izquierdo, normalmente 60, como velocidad de dibujo, y el número entre
paréntesis, normalmente 120, como velocidad de cálculo. Esto es evidencia documental
primaria, no una medición de este proceso ni prueba de cómo se reparten física,
entrada, scripts y animación entre actualizaciones.

El flujo descompilado también contiene constantes `0x3C` y `0x78`, lo que constituye
una pista adicional, no una demostración de su unidad o función. Se debe rastrear
el planificador y medir llamadas antes de fijar un paso de simulación. Un límite
de presentación a 60 FPS en un wrapper no resuelve esa pregunta.

## 6. Ejecución histórica y wrapper

`TECHNICAL_NOTES.md` conserva una cronología más avanzada que ambos README:

1. La copia limpia con wrapper mostró problemas para mantener una ventana tras
   el cliente del parche. Corregir la ruta INI no resolvió ese caso.
2. En una ejecución directa de GameCopy sin wrapper se observaron aviso,
   introducción y menú Ex3. Esto es un resultado histórico registrado, no repetido hoy.
3. Tras aplicar dgVoodoo2 a esa copia reaparecieron cierres tempranos, de unos
   tres y nueve segundos, también registrados en `GameCopy/launcher.log`.
4. Renombrar temporalmente la DLL del wrapper permitió nuevamente llegar al aviso;
   después se restauró. Es evidencia a favor de interacción con el wrapper/configuración,
   pero no identifica todavía la causa exacta.

Las notas indican que `Launch()` reaplica el wrapper: ejecutar el lanzador sin
«Apply» no constituye un ensayo sin wrapper. El código de retorno 1 no diagnostica
fallo por sí solo; el flujo descompilado tiene una salida normal con ese valor.
No hay evidencia de campaña completa, fidelidad de combate ni temporización medida.
Este problema de wrapper no debe convertirse en dependencia o bloqueo del motor nativo.

## 7. Qué demuestra Process Monitor

Recuento independiente de `Procmon.CSV`: 168.340 eventos, un nombre de proceso,
dos inicios y dos salidas, 71 creaciones de hilo y 7.080 operaciones ReadFile.
Coincide con los recuentos del informe 04a. Sus sesiones duran aproximadamente
249,24 y 85,64 segundos; ambas salidas registran estado 1.

La captura nombra la instalación histórica y contiene rutas y variables del entorno.
Se observan módulos DirectDraw, DirectSound, DirectInput y d3dim700, además de
componentes asociados al entorno/wrappers. Cargar un módulo no demuestra el uso
directo de su API por la lógica del juego. Las importaciones estáticas tampoco
capturan todos los caminos COM, APIs dinámicas o trabajo de bibliotecas.

Los fallos al buscar DAT sueltos seguidos de accesos a PAC son pistas para investigar
resolución de recursos. No fijan por sí solos toda la precedencia entre archivos,
expansiones y Update01. La cantidad de hilos no se puede atribuir íntegramente al
motor: la captura incluye actividad de bibliotecas y controladores.

El PML es una captura binaria mencionada como no filtrada en las notas. No se abrió
ni se considera un documento textual revisado; tampoco se vuelve a capturar nada.

## 8. Manuales, traducción y guía

Los manuales describen controles, participación de hasta tres jugadores, creación
de personajes, progresión, recursos compartidos, configuración y replays. La entrada
al grupo manteniendo el botón de participación explica por qué pulsaciones breves
pueden resultar inconcluyentes en pruebas del menú. Las flechas de comandos se
presentan en parte como imágenes HTML: el texto extraído no conserva todos los gestos.

Los manuales de expansiones exigen base y expansiones anteriores en orden. Ex1
incluye cambios de balance y conversión de guardados, con pérdida de replays;
Ex2 agrega contenido sobre ese conjunto; Ex3 agrega Amatsu y opciones de tamaño de
pantalla. No son solo paquetes gráficos independientes: versión de reglas y datos
de usuario deben quedar identificados explícitamente.

`_dammy_etc.txt` explica los marcadores de conversión desde Ex2. Los `.end` no
deben borrarse, recrearse o interpretarse como configuración ordinaria sin estudiar
la migración. No se hicieron esas operaciones.

Los TXT chinos dan controles de teclado, consejos y errores conocidos, pero no
identifican de forma suficiente el build al que corresponden. Son fuentes secundarias;
sus listas de clases y reglas no reemplazan los manuales ni la observación del juego.

El README del parche declara versión 9, destino exclusivo Ex3 y restricciones del
autor sobre modificaciones. `_NOTICE.TXT` identifica material traducido. No se
incorporará esa traducción a la licencia MIT del nuevo proyecto ni se atribuirá
a RBO Native. Esto registra el contenido documental, sin dictamen legal externo.

La guía PDF contiene comandos, requisitos de habilidades/estadísticas, diferencias
por sexo y desbloqueos para Swordman, Archer, Magician, Merchant, Acolyte, Thief y
Novice. Sirve para diseñar casos de comprobación, no para adoptar fórmulas o tiempos
sin contraste. La procedencia y versión exacta de cada regla no quedan establecidas.

## 9. Calidad documental y vacíos

| Problema | Consecuencia |
|---|---|
| Los catálogos dicen 79 assets, pero los conteos de FOB/IMG/guardados no coinciden con OG; la lista de imágenes enumera nueve y resume ocho | Regenerar catálogos desde evidencia, no usarlos para detectar faltantes |
| Confusión de offsets y tamaños DAT | Alto riesgo de lectores incorrectos y lecturas fuera de rango |
| Ocho punteros presentados como toda la tabla | Se omiten cientos de referencias de jugador |
| README del lanzador atrasados respecto a las notas finales | Diagnóstico de arranque incompleto |
| Distintos EXE con el mismo nombre | Direcciones y resultados pueden aplicarse al binario equivocado |
| Escaneos de firmas sin resultados presentados como prueba negativa global | Falsas conclusiones sobre validación y cifrado |
| Cifras de llamadas estáticas tratadas como complejidad/coste de portado | Subestima COM, estados, indirectas, sincronización y comportamiento |
| Ausencia de tests de formatos y de referencia frame a frame | No hay una base de regresión de compatibilidad |

Los logs conservan intentos fallidos de scripts antes de ejecuciones posteriores
exitosas. Un «Save succeeded» de Ghidra no demuestra que el script inmediatamente
anterior haya terminado bien. Los archivos DAT de descompilación de 101 bytes
contienen cabecera y cero funciones; las búsquedas de firmas/marca y XOR inmediato
también tienen resultados nulos explícitos. No son implementaciones existentes.

No se han resuelto: bytecode y semántica FOB; mapeo completo de DAT y variantes DT2;
orden de sobreescritura; píxeles, paletas, transparencia y origen de coordenadas;
física/colisiones; IA y fórmulas de combate; RNG; cadencia real de subsistemas;
guardados/replays entre versiones; medidas verificables de equivalencia visual/sonora.

## 10. Orden de trabajo propuesto

1. Usar hashes como identidad de investigación, separando base, Ex1, Ex2 y variantes
   Ex3. Registrar para cada hallazgo versión, método y confianza.
2. Implementar un lector PAC propio con rangos, límites de memoria, nombres y
   lecturas parciales comprobados mediante fixtures sintéticos. Primer criterio:
   listar y validar los 12 índices sin escribir recursos del juego.
3. Convertir las comprobaciones DAT anteriores en especificación corregida y
   ampliar el muestreo a enemigos, objetos, efectos y expansiones antes del lector.
4. Investigar temporización con trazado del bucle y una referencia observada;
   mantener como pregunta abierta la relación 60/120, no fijarla por preferencia.
5. Definir el primer resultado visible del motor: cargar un recurso gráfico local
   con formato validado y mostrarlo mediante código propio. Aún no demuestra juego.
6. Investigar FOB y ligar una animación a datos, entrada y tiempos observables antes
   de implementar combate. Luego construir una sección jugable pequeña comparada
   con el original.

Esta revisión no introduce bibliotecas, sistemas de juego ni cambios de arquitectura.
El siguiente paso mejor sustentado es el lector PAC con pruebas, seguido de DAT
corregido y temporización. La publicación remota queda pospuesta por instrucción del usuario.
