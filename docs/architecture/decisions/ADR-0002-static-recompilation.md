# ADR-0002: recompilación estática híbrida con herramientas Rust

- Estado: aceptado por el usuario; sustituye las decisiones incompatibles de ADR-0001.
- Fecha: 2026-11-16.
- Revisión de producto: 2026-11-22; visión vigente en ../../PROJECT_VISION.md.

## Decisión

Conservar la lógica y los menús del juego mediante traducción anticipada del
ejecutable identificado. El usuario proporciona juego y expansiones. La herramienta
construye localmente un EXE nuevo en una carpeta separada. Durante la partida no
se ejecuta el EXE original ni se interpretan sus instrucciones x86.

Rust es la dirección de implementación de las herramientas y la capa moderna.
El lenguaje y mecanismo finales de generación se decidirán con experimentos;
el primero genera Rust, sin que eso valide la viabilidad de traducir todo RBO.
`unsafe` está permitido cuando sea necesario, acotado y documentado; no se exige
usarlo. El primer inspector/traductor propio no lo necesita.

Windows 11 x86-64 es el primer entorno. Se empieza con el ejecutable base y se
incorporan expansiones progresivamente. Las selecciones finales deseadas son
Base y Base + Ex1/Ex2/Ex3. No se presume que las reglas de Ex3 equivalgan a las de base.

## Fidelidad y excepciones explícitas

- Conservar jugabilidad, mecánicas, física y combate. No es obligatorio reproducir
  todos los glitches; evaluarlos desde v0.5.0 y documentar decisiones sin alterar
  arbitrariamente reglas ni confundir bugs del port con comportamientos nativos.
- Omitir el aviso/cliente de actualización para entrar directamente a la secuencia
  de juego; esto no autoriza borrar introducción o recursos de la instalación.
- Resolución, presentación y encuadres modernos son experimentales. No alterar
  física/tiempos para acomodar la presentación. Investigar la relación 60/120.
- Tres jugadores, combinaciones de teclado/mandos y pausa ante desconexión son
  requisitos. Configuración dentro del juego es un objetivo deseado.
- Replays forman parte del alcance; formatos e interoperabilidad pendientes.
  Importación de guardados es conveniente, no requisito inicial.
- Idioma japonés original inicialmente. La copia incluye modificaciones de traducción;
  identificar su alcance antes de seleccionar recursos para el build.
- v1.0.0 incluye sistema nativo de idiomas/diálogos editable e importable/exportable;
  no exige otra traducción completa. Fuente original primero; alternativa si faltan
  caracteres, tras comprobarlos. Mods cosméticos de idiomas/gráficos/sonidos/interfaz
  deseados, sin cambiar núcleo; sistema completo aplazable. Online fuera de alcance.

## Límites y consecuencias

OG es estrictamente de solo lectura. Código generado, binarios derivados y recursos
permanecen en carpetas locales ignoradas; no se incluyen en repositorio o CI.
La intención MIT aplica al código propio; no se extiende al material derivado del juego.
La construcción debe identificar fuentes por hash y fijar herramientas/dependencias.

El primer objetivo de producto es que el juego construido arranque con presentación
correcta, desde un launcher con resolución y controles. Antes se requieren pruebas
pequeñas de traducción, memoria, ABI, imports, temporización y renderizado.
El usuario dirige y valida jugabilidad; el asistente implementa y documenta cada cambio.
v0.5.0: sección jugable base; v0.7.0: alfa/beta con todo el contenido base accesible;
v1.0.0: base y tres expansiones completos con fidelidad funcional. Se considera
publicación alrededor de v0.7.0 para pruebas, siempre con autorización posterior.
Fullscreen exclusivo, Borderless Fullscreen y Windowed son modos objetivo.
