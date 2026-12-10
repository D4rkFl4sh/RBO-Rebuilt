# EXP-0001 — Traducción escalar del ejecutable base a Rust

Fecha: 2026-11-16. Estado: verificado en el alcance descrito, no arranque de RBO.

## Pregunta

¿Podemos leer una copia identificada del EXE base, decodificar una función muy
pequeña, generar Rust propio de la traducción, compilarlo y ejecutar un EXE separado,
sin ejecutar el binario original ni escribir en su instalación?

## Resultado

Sí, para el retorno escalar de una función mínima sin accesos a memoria ni llamadas.
La prueba local del EXE generado devolvió el valor esperado 6 y terminó correctamente.
Esto demuestra el circuito de preparación/compilación/ejecución, no la viabilidad
del arranque completo, la equivalencia ABI ni la fidelidad de toda la lógica.

## Fuente e identificación

- Perfil `base-reference`: SHA-256
  `961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
- EXE de 614.400 bytes, x86 PE32. No se modifica ni se ejecuta.
- Dirección virtual de la muestra: `0x00418900`; lectura de seis bytes dentro de
  una sección ejecutable respaldada por datos del archivo.
- La muestra se eligió revisando desensamblado de LLVM objdump existente; aparece
  como destino de llamadas directas y tiene una devolución constante sin llamadas.
  Esa evidencia determina el retorno esperado 6, no una ejecución del EXE original.
- No se afirma conocer su papel funcional en el juego. Ser un destino de llamada
  no verifica por sí solo todos sus posibles usos o precondiciones.
- El código/bytes originales y su traducción no se reproducen en esta documentación.

## Implementación propia

`crates/rbo-recomp/` ofrece:

- `inspect`: identificación SHA-256, PE32, punto de entrada, secciones e imports
  por nombre y por ordinal. No resuelve el significado de ordinales, delay-load,
  llamadas dinámicas, interfaces COM ni estados del cargador Windows.
- `prepare-probe`: exige el hash base, valida el rango de código y genera el
  experimento en un directorio nuevo fuera de la instalación original.
- Decodificación con iced-x86. Solo se admiten un subconjunto de operaciones EAX
  y retorno; cualquier instrucción no admitida produce un error.
- Sumas/restas de 32 bits generadas con wrapping explícito. No se implementan flags,
  pila, argumentos, memoria, saltos, llamadas, x87, SSE ni API de Windows.

El EXE generado ejecuta una función Rust compilada, no un intérprete x86. La función
representa únicamente el valor retornado en EAX; no es un sustituto completo de la
función original que pueda integrarse en el motor sin modelar el resto del estado.
No se usa `unsafe` en el código propio de este experimento; eso no es una afirmación
sobre la implementación interna de las dependencias.

## Reproducción en Windows

Con Rust 1.100.0 y Visual Studio Build Tools disponibles:

```powershell
.\scripts\dev.ps1 test
.\scripts\dev.ps1 inspect -GameExecutable '<carpeta original>\rbo.exe'
.\scripts\dev.ps1 probe -GameExecutable '<carpeta original>\rbo.exe'
```

La última orden usa `out/base-scalar/`. Debe ser un destino inexistente. Para repetir:

```powershell
.\scripts\dev.ps1 probe -GameExecutable '<carpeta original>\rbo.exe' -OutputDirectory out/otra-prueba
```

El padre del destino debe existir. No se sobreescriben experimentos anteriores.
El helper prefiere Rust en `C:\Decompiler\Projects\tools\rbo-native\rust`,
con fallback a `out/toolchain/` y PATH. Véase TOOLS.md.
La instalación local inicial se hizo desde el instalador oficial con perfil mínimo,
sin cambiar PATH del sistema. Toolchain y Cargo.lock están fijados. No se exige ni
se ha demostrado identidad bit a bit del PE final entre máquinas; el manifiesto y
el Rust generado sí permiten comprobar las entradas y repetir el procedimiento.

## Salidas locales

En cada directorio de prueba:

| Archivo | Uso |
|---|---|
| `probe.rs` | Traducción local de la muestra y comprobación de resultado |
| `manifest.json` | Identidad de fuente/rango/generado, versión de herramienta y límites |
| `probe.exe` | EXE nuevo compilado a partir del Rust generado |
| `compiler.txt` | Versión de compilador usada por el helper |
| Archivos auxiliares del compilador, si aparecen | Depuración/enlace local |

Los experimentos de esta sesión están en `out/base-scalar/` y
`out/base-scalar-verified/`. El primero precede un ajuste de avisos del generador.
Una repetición posterior en `out/base-scalar-reproduced/` produjo Rust idéntico
byte por byte al de `base-scalar-verified` y volvió a devolver 6 en el EXE compilado.
Estos archivos son derivados locales y no deben copiarse al repositorio ni distribuirse.

## Pruebas

Ocho pruebas Rust pasan en Windows: hash conocido, formatos truncados/incorrectos,
operaciones no soportadas, wrapping, mapeo de secciones, imports por ordinal,
protección del destino/hash y compilación/ejecución de tres casos sintéticos.
La prueba de código generado comprueba resultados esperados independientes
(42, desbordamiento a cero y resta a `u32::MAX`). No requiere juego original.
Las carpetas sintéticas quedan en `target/test-data/`, ignoradas por Git.
Las dos pruebas Python del inventario también pasaron. El inventario completo de
OG posterior a esta etapa coincide en las 183 rutas, tamaños y hashes con el inicial.

Los [perfiles de ejecutables](../reverse-engineering/EXECUTABLE_PROFILES.json)
registran la identificación actual de base y expansiones. El perfil no es una
certificación de autenticidad comercial ni una declaración de compatibilidad.

## Próximas pruebas necesarias

1. Modelar un contexto de CPU/memoria de 32 bits con resultados verificables.
2. Seleccionar funciones de lógica con entradas y efectos reales, evitando traducir
   todo el binario sin mapa de funciones y flujo de control.
3. Comparar traductores existentes o generación híbrida antes de adoptar un lifter completo.
4. Resolver ABI, imports, indirectas, callbacks, x87 y reloj sin alterar comportamiento.
5. Identificar la secuencia de inicio base y sus recursos originales antes del launcher.

iced-x86 es un decodificador, no un recompilador del juego. object es un lector de
binarios, no un cargador Windows. La función mínima no resuelve esos siguientes pasos.
