# Recompilación estática de software DOS y Windows: investigación para RBO

Fecha de consulta: 2026-11-16. Investigación documental y lectura selectiva de código.
No se instalaron ni ejecutaron estos proyectos. No se modificó la instalación OG.

## Conclusión de trabajo

Sí existen precedentes directamente relacionados con nuestro objetivo. La lista
corta para experimentar es **Theseus** (traducción a Rust), **pcrecomp** (Win32 a C,
herramientas y hosts) y **SR/SRW** (precedentes DOS/Windows con perfiles por juego).
Remill aporta semántica de instrucciones a LLVM, pero no una solución completa de
plataforma. Ninguno está validado para RBO. Esta selección es una inferencia técnica
a partir de las fuentes que se explican a continuación, no una adopción de dependencias.

La existencia de un port que muestra imágenes o genera miles de funciones no
demuestra fidelidad total. Se separan tres clases de evidencia en este informe:

- **Declarado por upstream:** estado y pruebas que informa el autor del proyecto.
- **Observado en fuente:** archivos, estructuras o límites que se pudieron leer.
- **Propuesta para RBO:** consecuencia o experimento que deducimos nosotros.

## 1. Qué buscamos exactamente

«Software de Windows XP» no identifica una arquitectura única. Para RBO la pregunta
útil es si una herramienta traduce **PE32/x86 y su entorno Win32/DirectX**, no si
el EXE conserva una etiqueta de compatibilidad XP. DOS real de 16 bits, DOS con
extender de 32 bits, Windows NE de 16 bits y Windows PE32 requieren modelos distintos.
La tabla de frontends de pcrecomp ejemplifica esa separación. [Pipeline por arquitectura](https://github.com/sp00nznet/pcrecomp/blob/main/README.md).

Tampoco equivale «se ejecuta en Windows» a «se recompiló desde la versión Windows»:
un port de una versión de consola no demuestra que pueda traducir el PE32 de RBO.

| Enfoque | Qué ocurre | Relación con nuestra decisión |
|---|---|---|
| Traducción estática | Traduce antes de la partida y compila funciones nuevas | Objetivo |
| Interpretación/JIT de x86 | Ejecuta o traduce instrucciones durante la partida | No satisface por sí sola el procedimiento acordado |
| Ejecución nativa de bytes originales | Un loader/host ejecuta el código antiguo directamente | Puede parecer un port nuevo sin traducir toda la lógica |
| Reconstrucción por decompilación | Se recupera y mantiene código fuente de alto nivel | Otro proceso; útil como referencia, no equivalente a un lifter automático |
| Wrapper de API | Sustituye o adapta gráficos/entrada, conservando el EXE ejecutado | No es el motor recompilado que queremos |

Conservar registros o memoria de la máquina original dentro de un programa generado
no implica interpretar instrucciones: pueden ser datos que manipulan funciones ya
compiladas. El autor de Theseus explica justamente esta distinción y los problemas
de código dinámico y descubrimiento de destinos indirectos. [Explicación del autor](https://neugierig.org/software/blog/2026/04/theseus.html).

## 2. Casos DOS y Windows identificados

En la tabla, «funciona» es una declaración del proyecto, no una prueba realizada aquí.
No se convierten esos estados en afirmaciones de campaña completa o ausencia de bugs.

| Software original | Familia | Trabajo encontrado | Alcance documentado |
|---|---|---|---|
| Albion | DOS | SR | Perfil MAIN.EXE inglés 1.38 |
| X-COM: UFO Defense | DOS | SR | Varios módulos: GEOSCAPE, TACTICAL e INTRO |
| X-COM: Terror from the Deep | DOS | SR | Perfiles específicos de sus módulos |
| Warcraft: Orcs & Humans | DOS | SR | Incluido entre los objetivos soportados |
| Septerra Core | Windows | SRW | Perfil Septerra104.exe inglés 1.04 |
| Battle Isle 3 / Battle Isle 2220 | Windows | SRW | EXE y DLL por separado |
| Quarantine | DOS protegido, DOS/4GW | quarantine-recomp | Traducción de SKIPIT.EXE y runtime propio |
| Jazz Jackrabbit | DOS protegido, NE | jazz-recomp/pcrecomp | Alpha; primer nivel, con limitaciones e interpretación de sprites |
| Microsoft Encarta 97 | Windows/MFC | encarta/pcrecomp | Alpha híbrida; mantiene bibliotecas originales |
| Tribes 2 (2001) | Win32 | tribes2-recomp | Early: entrenamiento inicia, termina antes de lo esperado |
| Crazy Taxi PC (2002) | Win32/DirectX | crazytaxi-recomp | Alpha: menús y un recorrido con pasajero |
| NFS Underground (2003) | Win32/D3D9 | nfsu1-recompiled | Llega a menús; carreras sin probar según su tabla |
| NFS Underground 2 (2004) | Win32/D3D9 | nfsu2-recompiled | Prototipo de carreras declarado jugable |
| Civilization III: Conquests | Win32 | civ3/pcrecomp | Alpha con pruebas diferenciales declaradas |
| Tiberian Sun + Firestorm | Win32 | tiberiansun-recomp | Bring-up jugable; pruebas de primeras misiones |
| Red Alert 2 + Yuri's Revenge | Win32 | redalert2-recomp | Dos perfiles y construcción desde la copia local |

Fuentes de las seis primeras filas: [SR y juegos](https://github.com/M-HT/SR),
[perfiles DOS](https://github.com/M-HT/SR/blob/master/SR-games/README.md) y
[perfiles Windows](https://github.com/M-HT/SR/blob/master/SRW-games/README.md).
Las fuentes de los demás casos están enlazadas en sus fichas individuales.

## 3. Theseus: candidato más cercano a la dirección Rust

### Qué aporta

Theseus convierte DOS y Windows x86 de 32 bits a Rust y proporciona parte de sus
APIs. El autor desarrolla en un Mac ARM y contempla WebAssembly. El uso genera
código con `tc` y requiere archivos de soporte/adaptaciones. Su README lo califica
de muy experimental; cita programas de prueba y juegos comerciales aportados por
terceros sin identificarlos allí. No se infiere de eso que RBO o Windows como host
estén probados. El soporte se declara Apache-2.0; la aclaración sobre código generado
se refiere a derechos del traductor, no a derechos sobre el juego de entrada.
[README](https://github.com/evmar/theseus/blob/main/README.md).

La separación `tc`, parser `exe`, `runtime`, `host` y `win32/winapi` está documentada.
Es una referencia directa para separar traducción, estado de máquina y servicios.
[Estructura](https://github.com/evmar/theseus/blob/main/doc/development.md).
Su workspace usa iced-x86; el host nativo depende de SDL3. Son coincidencias útiles
con nuestras herramientas, no una garantía de integración.
[Workspace](https://github.com/evmar/theseus/blob/main/Cargo.toml),
[host](https://github.com/evmar/theseus/blob/main/host/Cargo.toml).

### Límites observados en el código

| Área | Observación concreta | Qué debemos comprobar en RBO |
|---|---|---|
| x87 | Registros representados con f64; control de precisión/redondeo no aplicado completamente | Resultados numéricos, excepciones y estados relevantes |
| Memoria/hilos | Memoria plana, clonación mutable mediante unsafe y TODO de controles de acceso | Diseñar aliasing/sincronización correctos; no copiar esa política sin auditoría |
| Texto ANSI | Conversión de conveniencia UTF-8/Latin-1 en una función de memoria | Japanese/CP932 no queda resuelto con esa conversión |
| DirectDraw 7 | Métodos con implementación y numerosos `todo!()` | Enumerar las llamadas reales del juego y sus interfaces |
| DirectInput | El módulo inspeccionado contempla teclado/ratón y DirectInputCreateA | No establece soporte DirectInput8 y tres mandos modernos |
| DirectSound | En el módulo inspeccionado hay DirectSoundCreate y ordinal1 | No equivale a probar DirectSoundCreate8/ordinal11 de nuestra referencia |

Fuentes: [FPU](https://github.com/evmar/theseus/blob/main/runtime/src/fpu.rs),
[memoria](https://github.com/evmar/theseus/blob/main/runtime/src/memory.rs),
[DirectDraw7](https://github.com/evmar/theseus/blob/main/win32/winapi/src/ddraw/ddraw7.rs),
[entrada](https://github.com/evmar/theseus/blob/main/win32/winapi/src/dinput.rs),
[sonido](https://github.com/evmar/theseus/blob/main/win32/winapi/src/dsound.rs).

Estas observaciones son del commit fijado en el registro de fuentes. No se hizo
una auditoría de seguridad de todo Theseus, ni una búsqueda exhaustiva de alias
de API en todos sus archivos. Que exista un método con nombre correcto no prueba
que respete su contrato; que no esté en el módulo inspeccionado no demuestra su
ausencia absoluta en el proyecto.

**Propuesta:** primer candidato para un experimento Rust de funciones con registros,
memoria y saltos. Separar la evaluación del traductor de la adopción de sus APIs.
No usar sus simplificaciones numéricas como criterio de fidelidad de RBO.

## 4. SR/SRW: precedentes con perfiles y soporte específico por juego

SR separa traductor DOS, traductor Windows SRW, metadatos por ejecutable y soporte
escrito para cada juego. Emite ensamblador x86/x64 o `llasm`; este último se convierte
a representación LLVM. El proyecto declara MIT para código propio y opciones GPL/LGPL,
con licencias separadas de terceros. No distribuye el ensamblador generado como
parte del proyecto. No se asume que todos los juegos tengan todos los targets.
[Arquitectura general](https://github.com/M-HT/SR/blob/master/README.md),
[SRW](https://github.com/M-HT/SR/blob/master/SRW/README.md),
[llasm](https://github.com/M-HT/SR/blob/master/llasm/README.md).

Los perfiles Windows identifican builds con tamaños y hashes; Battle Isle incluye
DLLs además del EXE. Esto enseña que el objetivo puede ser un conjunto de módulos,
no un ejecutable aislado. La generación exige datos auxiliares y herramientas de
ensamblado; no es «seleccionar cualquier EXE y obtener un port».
[Perfiles y construcción](https://github.com/M-HT/SR/blob/master/SRW-games/README.md).

**Propuesta:** estudiar cómo se describen funciones, regiones y reemplazos por build.
Es especialmente útil para separar base/expansiones y evitar aplicar direcciones
de un ejecutable al otro. Su salida no es Rust y no se ha probado con RBO.

## 5. pcrecomp: herramientas amplias, rutas de ejecución diferentes

La biblioteca de herramientas incluye análisis PE, recuperación de funciones y
vtables, generación C y tests diferenciales. Distingue modelos de CPU global y
contexto explícito. Su README describe una ruta Windows `native32` y otra portable
de API propia. No tomamos las declaraciones generales de su filosofía como prueba
de que cualquier programa pueda traducirse automáticamente.
[Herramientas y pipeline](https://github.com/sp00nznet/pcrecomp/blob/main/README.md).

### El significado de «híbrido» cambia según el proyecto

En `docs/HYBRID.md` se permite ejecutar código original que no fue traducido y volver
a funciones generadas mediante trampolines. El documento registra problemas con
callbacks, EBP, reentrancia y retornos EDX:EAX. Ese modo es útil para depurar, pero
**no cumple nuestro runtime final** si ejecuta bytes originales del juego. RBO usa
«híbrido» para lógica traducida más servicios modernos, no como permiso para ese
fallback. [Frontera híbrida](https://github.com/sp00nznet/pcrecomp/blob/main/docs/HYBRID.md).

`win32hle` responde imports mediante libc/POSIX/SDL2 y mantiene memoria de direcciones
guest de 32 bits en hosts mayores. Documenta callbacks explícitos y límites: SEH/C++
exceptions sin resolver en esa ruta y soporte DirectX anterior al que RBO podría
necesitar. Su README enumera implementaciones parciales y títulos de prueba; no
equivale a Windows completo. [Runtime portable y límites](https://github.com/sp00nznet/pcrecomp/blob/main/runtime/win32hle/README.md).

La licencia raíz es MIT. Eso no licencia los archivos del juego ni vuelve apropiado
todo componente añadido por un port; cada fork/backend exige revisión.
[Licencia](https://github.com/sp00nznet/pcrecomp/blob/main/LICENSE).

**Propuesta:** usarlo como comparación de cobertura y metodología antes de ampliar
nuestro generador. Si se ensaya C con runtime Rust, el contexto y ABI deben fijarse
mediante una interfaz pequeña, sin dejar fallback silencioso a código del juego.

## 6. Casos Windows cercanos a la época de XP

### Crazy Taxi PC, 2002

Traduce el EXE PC a C y usa Direct3D8, DirectInput8, DirectSound y DirectShow reales.
El README informa una alpha con arranque, menús y un trayecto con pasajero; mandos
sin probar, audio sin comprobación auditiva y sin harness de conformidad completo.
Es un precedente de APIs de época con evidencia limitada, no una garantía de
terminar todo el juego. Útil para investigar callbacks/imports y separar WinMain,
primera ventana, primer frame y prueba jugable.
[Proyecto y límites](https://github.com/sp00nznet/crazytaxi-recomp/blob/main/README.md).

### Tribes 2, 2001

El proyecto documenta traducción a C del motor y su VM TorqueScript, usando OpenGL
y bibliotecas originales. Prefiere el build gratuito 25034 y rechaza otro build.
Informa que Training 1 funciona unos minutos y vuelve al menú por causa aún abierta.
«Cero errores de lift» convive con instrucciones pendientes y comportamiento
incompleto: un ejemplo directo de por qué los indicadores deben separarse.
[Estado y selección de build](https://github.com/sp00nznet/tribes2-recomp/blob/main/README.md).

### Need for Speed Underground, 2003

Se traduce el PE32 parche 1.4 a C mediante un pcrecomp modificado. El README separa
menús alcanzados de carreras todavía no probadas. También describe pequeños bloques
x86 en bancos de sonido, traducidos previamente: los datos pueden contener código
adicional al EXE. Es una advertencia para inventariar módulos antes de proclamar
traducción completa. No se presupone que RBO tenga ese mismo mecanismo.
[README](https://github.com/codepdbh/nfsu1-recompiled/blob/main/README.md).

### Need for Speed Underground 2, 2004

El proyecto declara carreras jugables y traducción de unas 27.700 funciones a C,
con host Windows y Android. Documenta modificaciones a SIMD, condiciones con signo,
x87, hilos e indirectas; la versión de herramientas está asociada a parches propios.
Incluye modos de diagnóstico que seleccionan código original, por lo que hay que
auditar el modo exacto usado antes de atribuir toda una ejecución a la traducción.
No se probaron sus APK/EXE ni sus benchmarks. La licencia MIT de herramientas es
declaración de su README; no se incorporó código.
[Arquitectura, patches y estado](https://github.com/codepdbh/nfsu2-recompiled/blob/main/README.md).

### Civilization III: Conquests, 2003

Upstream informa comparación del original y código traducido desde un mismo guardado,
con estado igual durante 19 turnos, además de pruebas de menús y escenarios.
La comparación tiene alcance acotado: no prueba todas las partidas. Es el patrón
de validación más útil encontrado para la fidelidad que buscamos: mismos datos,
entradas y condiciones, comparar estado y no solo capturas. Sus modos Windows y
Linux usan servicios distintos y no deben confundirse.
[Pruebas y límites](https://github.com/sp00nznet/civ3/blob/main/README.md).

### Tiberian Sun/Firestorm y Red Alert 2/Yuri's Revenge

Son proyectos relacionados, no dos validaciones independientes del mismo toolkit.
Tiberian Sun informa pruebas de menús, skirmishes y primeras misiones con películas,
sin declarar aquí campaña completa verificada. Usa presentación moderna sobre el
juego traducido y tiene un modo de original para comparación.
[Tiberian Sun](https://github.com/sp00nznet/tiberiansun-recomp/blob/main/README.md).

Red Alert 2 construye juego base y expansión desde una instalación, con perfiles
por EXE. Separa opciones modernas y modo clásico. Es una referencia de producto
para nuestra selección Base/Base+Expansiones; el resto de mejoras de ese port no
se incorporan al alcance de RBO.
[Red Alert 2 y Yuri's Revenge](https://github.com/sp00nznet/redalert2-recomp/blob/main/README.md).

## 7. Aplicación de escritorio: Microsoft Encarta 97

Es el caso más claro encontrado de software general, además de videojuegos.
La alpha documenta navegación, imágenes, MindMaze y vídeo. Es explícitamente híbrida:
mantiene MFC40, MSVCRT40 y EEUIL10 originales. Linux usa Wine; macOS tenía construcción
sin ejecución comprobada según la tabla consultada. También informa recompilación
de un codec Indeo de 16 bits y comparación de primeros frames, no equivalencia de
todo el producto. Su pipeline y sus límites son más útiles que presentar una captura
como demostración de traducción completa.
[Estado y dependencias](https://github.com/sp00nznet/encarta/blob/main/README.md).

**Lección para RBO:** modelar llamadas de ida y vuelta, instalador/configuración,
recursos y codecs; identificar qué bibliotecas se conservan y cuáles se reemplazan.
Un EXE nuevo puede seguir dependiendo de bibliotecas antiguas. Nuestra política de
distribución y nuestro objetivo de plataforma deben describir esa frontera expresamente.

## 8. DOS: diferencias y lecciones

### Quarantine

Traduce SKIPIT.EXE DOS/4GW a C y proporciona servicios DOS/DPMI/VGA, temporizadores,
entrada y CD. Su documentación presenta construcción desde copia propia, launcher,
datos separados, mandos SDL3 y tests diferenciales con Unicorn. Interesa como
organización del producto; su hardware y formato LE no corresponden al PE32 de RBO.
El port modifica presentación y opciones, por lo que su ejecución no prueba fidelidad
sin modificaciones. No se descargaron sus releases.
[Arquitectura y uso](https://github.com/ACR-GD/quarantine-recomp/blob/main/README.md).

### Jazz Jackrabbit

El juego DOS usa un ejecutable NE para modo protegido, mostrando que la extensión
EXE no clasifica el entorno por sí sola. Se traduce a C, pero el runtime conserva
un pequeño intérprete de sprites generados como x86 durante la ejecución. La alpha
documenta primer nivel con zonas negras y sonido desactivado. Es un caso mixto:
enseña un obstáculo real de código generado, pero no satisface íntegramente nuestro
requisito de no interpretar x86 durante la partida.
[Estado y mecanismo](https://github.com/sp00nznet/jazz-recomp/blob/main/README.md).

### Lo que no conviene trasladar directamente

DOS puede exigir segmentación, interrupciones BIOS/DOS, VGA y acceso a puertos.
Win32 requiere imports, callbacks, COM, hilos y API. Ambos necesitan estado de CPU,
memoria y flujo de control correcto, pero sus capas de plataforma son distintas.
SR distingue sus dos traductores y pcrecomp distingue MZ/NE/LE/PE: la selección de
frontend debe preceder cualquier experimento.
[SR DOS](https://github.com/M-HT/SR/blob/master/SR/README.md),
[frontends pcrecomp](https://github.com/sp00nznet/pcrecomp/blob/main/README.md).

## 9. Herramientas adicionales y precedentes históricos

| Herramienta | Qué se verificó | Límite para RBO |
|---|---|---|
| ia32rtools | Traductor de ensamblador a C, anotaciones/hints, herramientas IDA y Makefile Winelib; BSD-3-Clause | Histórico; no runtime Rust ni solución automática por EXE |
| Remill | Semántica de instrucciones a LLVM bitcode, incluidas x86/amd64; Apache-2.0 según metadatos | Biblioteca de lifting, sin recuperar por sí sola todo el programa/API |
| McSema | Recuperación CFG y lifting de PE/ELF con Remill; repositorio archivado; AGPL-3.0 según metadatos | Dependencias antiguas y flujo con IDA; no primer candidato para integrar |

Fuentes: [ia32rtools](https://github.com/notaz/ia32rtools),
[traductor](https://github.com/notaz/ia32rtools/blob/master/tools/translate.c),
[Winelib](https://github.com/notaz/ia32rtools/blob/master/winelib.mak),
[Remill](https://github.com/lifting-bits/remill),
[McSema](https://github.com/lifting-bits/mcsema).

Los resultados de búsqueda mencionaron ports históricos StarCraft/Diablo II para
Pandora. No se recuperaron las páginas primarias propuestas del autor (404), así
que no se presentan aquí como casos técnicos confirmados ni se atribuye una
arquitectura completa a partir de referencias secundarias. El código de ia32rtools
sí está disponible. Un repositorio no archivado tampoco significa mantenimiento
activo: sus metadatos registran último push en 2015, frente al archivo de McSema.

## 10. Proyectos parecidos que deben clasificarse aparte

- **retrowin32:** intérprete/emulador Windows, con variantes de ejecución; su README
  anuncia que el autor lo dejó en favor de Theseus. Es referencia de API, no nuestra
  solución estática. [Estado y enfoque](https://github.com/evmar/retrowin32/blob/main/README.md).
- **SpaceCadetPinball:** sí parte de `pinball.exe` de Windows XP, pero documenta
  decompilación y conversión de pseudocódigo a C++ con estructuras recuperadas.
  Es un excelente antecedente de recuperación de un juego de XP, clasificado aquí
  como decompilación/source port, no pipeline automático EXE→código generado.
  [Método](https://github.com/k4zmu2a/SpaceCadetPinball/blob/master/README.md).
- Un wrapper, capa de API o runtime que inicia un PE sin traducir sus funciones
  puede resolver compatibilidad, pero no demuestra el procedimiento acordado.
  No se cuentan ports de consola que simplemente tengan Windows como destino.

## 11. Evaluación para nuestro proyecto

| Criterio | Theseus | pcrecomp | SRW | Remill/McSema |
|---|---|---|---|---|
| Generación Rust | Sí | No; C | No; ensamblador/LLVM | LLVM |
| Entrada PE32/x86 | Sí, experimental | Ruta explícita | Ruta Windows | Sí, mediante herramientas/CFG |
| Servicios Windows modernos | Implementación parcial propia | Host Windows o HLE parcial | Soporte específico por juego | Hay que construir/integrar |
| Afinidad con nuestra toolchain Rust | Alta por lenguaje; falta validar host | Posible vía C ABI | Integración más indirecta | Posible, complejidad mayor |
| Fidelidad de RBO demostrada | No | No | No | No |
| Principal condición antes de adoptar | API faltante, x87, memoria/hilos | Auditar fallback, forks, ABI | Coste de metadatos/adaptación | CFG, toolchain y runtime |

Esta valoración es nuestra inferencia. No se alteró ADR-0002 ni se eligió un toolkit
definitivo. El experimento escalar propio existente conserva utilidad como control
pequeño, pero no es razón para escribir un traductor x86 completo desde cero.

## 12. Experimento comparativo propuesto, sin ejecutarlo todavía

1. Fijar commits de Theseus y pcrecomp; no actualizar automáticamente durante pruebas.
2. Ejecutar primero sus pruebas sintéticas documentadas en entornos separados.
3. Medir soporte de las mismas funciones sintéticas: ancho de operandos, flags,
   saltos, memoria, pila, indirectas, x87 y callbacks.
4. Analizar el EXE base identificado en una copia de trabajo, solo con herramientas
   cuyo comportamiento de archivos se haya inspeccionado. OG queda intacto.
5. Registrar funciones y destinos recuperados, instrucciones rechazadas, imports
   no resueltos, tamaño de generado, tiempo/memoria de compilación y resultado.
6. Probar una función real con entradas/efectos conocidos y comparación independiente,
   no solamente retorno constante. Después, una ruta de inicialización acotada.
7. Exigir que cada destino no traducido falle de forma visible. No aceptar un stub
   que devuelve éxito o ejecución oculta de código original como señal de progreso.
8. Decidir mediante evidencia si seguimos con Rust generado, C generado más runtime
   Rust, o adaptación de otra herramienta. La decisión pertenece a un nuevo ADR.

Para llegar a título habrá además que resolver API, recursos japoneses, sonido,
vídeo, temporización y entrada; para jugar fielmente, las rutas de combate y replays.
No se estima plazo a partir del tamaño del EXE o número de funciones de otros juegos.

## 13. Cobertura, fuentes y límites de esta búsqueda

Se revisaron fuentes primarias y archivos seleccionados de 19 repositorios,
con 55 archivos fijados por commit (incluida la ampliación aportada por el usuario) en
[PC_STATIC_RECOMPILATION_SOURCES.json](PC_STATIC_RECOMPILATION_SOURCES.json).
Se añadieron artículos del autor de Theseus como explicación. El registro contiene
URLs, tamaños y hashes, no una copia pública de esos códigos. Los archivos
descargados y árboles de repositorio están en `build/pc-static-research/`, ignorado.

Los índices de proyectos se usaron para descubrimiento, no como evidencia de
funcionamiento. Muchos casos comparten toolkit y autor, por lo que no representan
replicaciones independientes. No se verificaron campañas, releases, benchmarks,
seguridad completa ni ausencia de contenido protegido en todo el historial de esos
repositorios. Una licencia del traductor no concede derechos sobre su entrada.
No se incorporó código, no se instalaron dependencias y no se hizo ningún cambio
de arquitectura durante esta investigación.

La búsqueda es amplia pero no exhaustiva: incluye DOS, Win16, Win32, aplicaciones
y juegos relevantes hasta la fecha indicada. No existe en esta revisión evidencia
de una herramienta universal ya probada con RBO, ni de fidelidad total de sus rutas.

## 14. Ejemplo aportado por el usuario: wolf3d-x64

El repositorio se presenta como port x64 desde las fuentes originales de id,
con C17/CMake y SDL2. Pertenece a la categoría source port: su construcción
no documenta traducir el EXE DOS del usuario a código. La GPL-2.0 declarada
corresponde al código; los datos siguen siendo aportados por el usuario.
No es el mismo proyecto que los otros ports Wolfenstein encontrados en pcrecomp.
[README](https://github.com/mkalkhoven-po/wolf3d-x64/blob/main/README.md),
[construcción](https://github.com/mkalkhoven-po/wolf3d-x64/blob/main/CMakeLists.txt).

Su ADR registra que sustituyó una implementación float/dt con IA incompleta
por lógica de punto fijo, reloj de 70 Hz y tablas originales. Declara ocho demos
sincronizadas bajo condiciones de tamaño de vista específicas. Mantiene un frame
canónico 320x200 y escala la presentación para evitar cambios de geometría que
afecten a gameplay. Estas son decisiones de Wolfenstein, no valores que debamos
copiar en RBO. [ADR de fidelidad](https://github.com/mkalkhoven-po/wolf3d-x64/blob/main/docs/adr/002-faithful-fixed-point-port.md).

El documento de aceptación reconoce que el juego completo no se recorrió antes
de publicar la preview. Los tests declarados tienen alcance; no son una garantía
de ausencia de errores. No se ejecutaron aquí.
[Go/no-go](https://github.com/mkalkhoven-po/wolf3d-x64/blob/main/docs/qa/GO_NO_GO.md).

**Aplicación a RBO:** separar presentación y lógica, definir condiciones completas
para los replays, empezar por un conjunto de datos y ampliar después, y mantener
criterios de aceptación observables. Aquí no se dispone de fuentes originales de
RBO proporcionadas al proyecto; seguimos necesitando investigar la traducción del
binario. Se incorpora como referencia de fidelidad/producto, sin cambiar ADR-0002
ni copiar código o adoptar su licencia.

## 15. Referencia aportada: Overbright

Se añade j0braun/overbright, reimplementación Rust/wgpu de NFS Underground 2,
con once archivos fijados por commit y revisión selectiva de fuentes. Su valor
principal está en trazabilidad, validación diferencial y registro de desviaciones;
no se ha demostrado un traductor automático del EXE equivalente al pipeline RBO.
La revisión y límites están en [OVERBRIGHT_REFERENCE.md](OVERBRIGHT_REFERENCE.md).
No se ejecutó el proyecto ni se incorporó código. Registro actualizado: veinte
repositorios y 66 archivos primarios fijados. F3 no se reanudó por esta investigación.

## 16. Referencias aportadas: TH04 y REA

Se revisan las ramas histórica DOS PC-98 y portable C++17 de N0zoM1z0/th04,
y morluto/rea como infraestructura CLI/MCP de análisis/evidencia. La distinción
entre reconstrucción exacta, port moderno y traductor AOT se documenta en
[TH04_REA_REFERENCE.md](TH04_REA_REFERENCE.md), con límites y aplicación a RBO.
Veinticuatro archivos adicionales fijados; total: 22 repositorios y 90 fuentes.
Solo revisión documental/selectiva, sin ejecutar ni instalar esos proyectos.


## 17. Referencia aportada: DDHM-Recomp (2026-11-22)

Repositorio: https://github.com/Syncr0ndi/DDHM-Recomp
Revisión inspeccionada: `c86e41a50b425860ae9c05141ca0fe401a62ed98`.
Lectura documental y selectiva de código: README.md, docs/DEVELOPMENT.md,
docs/FLOW.md, src/launcher_main.cpp, tests/test_no_game_content.cpp y
 tests/test_screens.cpp. No se instaló, compiló ni ejecutó el proyecto; no se
incorporó código externo. Estos seis archivos son una revisión adicional a los
recuentos históricos de las secciones anteriores; no se recalculan aquellos.

### Enfoque observado

Dangerous Dave in the Haunted Mansion, DOS de 16 bits, se reconstruye en C++20
para Windows. Según README/FLOW, parte del desensamblado de DAVE.EXE 1.12,
empaquetado con LZEXE. El juego usa lógica reescrita y un modelo pequeño de
pantalla EGA, temporizador, altavoz y teclado; los datos se obtienen de la copia
del usuario. No se identificó en los archivos revisados un generador AOT de
binario x86 a Rust comparable al pipeline de RBO. El término Recomp del nombre
no basta para equiparar estrategias. No se revisó todo el repositorio.

### Aplicación concreta a RBO

- **F4/launcher:** launcher Win32 independiente del juego, comprobación de datos,
  extracción local a Assets e inicio del ejecutable construido. El código
  launcher_main.cpp confirma la secuencia check_assets/check_game_folder,
  extract_assets y CreateProcessW de ddhm.exe. La garantía de fuente intacta se
  declara en README; aquí no se auditó por completo el extractor.
- **Datos y configuración:** obtener también las tablas que residen en el EXE
  original del usuario; mantener datos derivados y preferencias separados.
  RBO ya tiene esa separación; estudiar el flujo de diagnóstico de archivos
  ausentes/versiones y recuperación al preparar F4/F6.
- **F4/F5/F8:** entradas por número de frame y semilla fija para reproducir
  sesiones; comparar estados, capturas y audio. DEVELOPMENT documenta ejecución
  sin ventana con PNG/WAV y eventos de teclas. No se verificaron esos programas.
- **Fidelidad:** FLOW distingue dibujo a 70 Hz de temporizador a ~140 Hz y
  enumera diferencias del port. Es un ejemplo de documentación de temporización,
  no evidencia sobre las tasas de RBO: sus relojes se deben investigar aparte.
- **Distribución futura:** prueba de coincidencias de contenido en ejecutables
  propios para detectar inclusión accidental de datos. Es una idea complementaria
  al empaquetado de herramientas sin assets; no una autorización legal automática.

### Límites comprobables de sus pruebas

`test_screens.cpp` usa semilla cero, eventos de teclado por frame y CRC32 de
índices de paleta de la región visible. Es regresión del port frente a su archivo
screens.golden, no comparación automática con una ejecución del DOS original;
no incluye por sí sola colores RGB finales, audio o todos los estados internos.
La opción --update regenera valores desde el port: actualizar referencias no
puede tomarse como prueba independiente de corrección. Algunas escenas fuerzan
muerte/completado mediante estado interno y no constituyen recorridos naturales.

`test_no_game_content.cpp` comprueba bloques de 32 bytes con inicio cada 32 bytes
en las fuentes, excluye patrones considerados triviales y busca ciertas cadenas
ASCII del segmento de datos. Aunque el README resume el resultado de forma más
amplia, el código revisado no recorre cada desplazamiento posible de la fuente;
las exclusiones y cadenas mínimas limitan la detección. No detecta necesariamente
contenido transformado, comprimido o fragmentos cortos y no prueba ausencia de
material protegido. No se ejecutaron estas pruebas ni se confirmó su resultado.

FLOW declara diferencias deliberadas: calibración de joystick omitida, teclas
adicionales y pantallas de depuración no trasladadas. Su fidelidad declarada no
se adopta como garantía ni se trasladan esas decisiones a RBO, que debe conservar
los bugs nativos y las reglas acordadas.

### Fuentes primarias fijadas

- [README](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/README.md).
- [Development](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/docs/DEVELOPMENT.md).
- [Flow](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/docs/FLOW.md).
- [Launcher](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/src/launcher_main.cpp).
- [Prueba de contenido](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/tests/test_no_game_content.cpp).
- [Prueba visual](https://github.com/Syncr0ndi/DDHM-Recomp/blob/c86e41a50b425860ae9c05141ca0fe401a62ed98/tests/test_screens.cpp).

F3 permanece detenido según checkpoint: esta revisión no reanuda desarrollo ni
modifica progreso, arquitectura o criterios de aceptación.
