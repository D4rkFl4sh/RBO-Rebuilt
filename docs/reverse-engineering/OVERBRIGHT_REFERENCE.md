# Referencia: Overbright

Revisión: 2026-11-16. Commit fijado:
`021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f`.
Se revisaron once archivos de documentación/código; no se compiló, ejecutó ni
verificó el juego. Snapshots y hashes en el registro de fuentes; caché externa
en tools/rbo-native/references/overbright. F3 permanece en pausa.

## Clasificación y evidencia

El proyecto se presenta como reimplementación de Need for Speed Underground 2
(2004) en Rust/wgpu. Su arquitectura distribuye formatos, simulación, frontend,
audio, render y servicios en módulos de alto nivel; extrae tablas del EXE del
usuario. El build.rs revisado prepara recursos de construcción, no muestra un
traductor universal de instrucciones. Las rutinas examinadas son Rust con
anotaciones de direcciones y observaciones del original. La clasificación adecuada
para esta revisión es reimplementación/port semántico por ingeniería inversa;
no se ha establecido que exista generación AOT automática equivalente a la de RBO.
[Arquitectura](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/ARCHITECTURE.md),
[integración](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/src/drive/integrate.rs).

El README declara cobertura amplia; no es una verificación independiente nuestra.
También indica pruebas Windows bajo Wine, sin hardware Windows real, y limitaciones
por edición. No debe inferirse compatibilidad de Windows 11 para RBO a partir de ello.
[README fijado](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/README.md).

## Lecciones útiles

- **Procedencia verificable:** comentarios distinguen lo inferido, abierto y elegido;
  un registro y un checker detectan anotaciones inconsistentes. Complementa nuestra
  agrupación y comentarios, sin convertir hipótesis en hechos.
  [Procedencia](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/docs/provenance.md).
- **Comparar la primera divergencia:** escenarios, estados y campos por frame, con
  condiciones iniciales/RNG/fase temporal registradas. Parte de sus herramientas y
  capturas está en rutas privadas, por lo que no toda la evidencia es reproducible
  solo con este repositorio público. No se ejecutaron sus pruebas aquí.
  [Workflow](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/docs/parity-workflow.md),
  [harness](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/docs/parity-harness.md).
- **Identidad de datos:** fingerprints por archivos/edición y reporte de modificaciones.
  En RBO conservaremos el rechazo de perfiles desconocidos para traducción, sin
  adoptar automáticamente su política de permitir iniciar ediciones desconocidas.
  [Fingerprint](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/docs/game-fingerprint.md).

## Diferencias que no se trasladan a RBO

Su registro admite cambios deliberados: por ejemplo, tomar 60 fps del original
como referencia y avanzar a ticks fijos al variar el render. Para RBO no autoriza
cambiar lógica/tiempos/glitches; debemos resolver la relación 60 dibujo/120 cálculo
con evidencia propia. La integración examinada comenta precisión PC24 observada
y extremos de exponente aún sin comprobar: usar f32 allí no demuestra que baste
para el control x87 de RBO. Debemos conservar nuestros contraejemplos y referencias.
[Desviaciones](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/docs/native-deviations.md),
[reloj](https://github.com/j0braun/overbright/blob/021bc5e3fc9d1b1c3a87cb04dabe476fd5f45b4f/src/frame_clock.rs).

Conclusión operativa: referencia para método de investigación, trazabilidad y
validación, no sustituto de ADR-0003 ni del backend existente. Cargo declara
GPL-3.0-or-later; no se incorporó su código ni se cambió la licencia del proyecto.
