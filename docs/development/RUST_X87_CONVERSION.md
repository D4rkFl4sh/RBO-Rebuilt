# F2 — Traducción Rust del helper x87

Estado: experimental, no runtime completo. Perfil base identificado por el hash
de las auditorías; función 0x0047010C, 39 bytes. La instalación sigue solo lectura.

## Resultado de candidatos y nueva traducción

La traducción pcrecomp sin cambios pasa **6/96 casos completos** del helper real.
Sus discrepancias incluyen saved_control (88 casos), temporary_control y flags
definidos (64), y EAX/entero convertido (24). El generador escribe 0x027F en FNSTCW
y no aplica FLDCW; no puede representar el control del llamador. Informe:
CONVERSION_CANDIDATE_RESULTS.json. No se modificó el candidato para ocultar estos resultados.

Se añadió un componente privado propio `rbo-x87-experiment` con memoria comprobada,
registros/flags y conversión software mediante rustc_apfloat fijado en Cargo.lock.
El generador `evaluate_rust_conversion.py` decodifica las instrucciones aceptadas
del helper y emite Rust antes de compilar. Cada instrucción tiene dirección
trazable; las no admitidas abortan la generación. **No ejecuta un decodificador
ni instrucciones originales en el EXE construido.** El cuerpo generado permanece
bajo out, organizado en groups/x87_conversion y comentado.

Se verifican **692 entradas**: 15 valores dirigidos por 12 controles iniciales
(precisión 24/53/64 y los cuatro modos RC), más 512 patrones extendidos normales
con semilla fija. Incluye negativos, enteros que no caben exactamente en binary64,
extremos de int64, overflow, infinito y NaN silencioso. No equivale a todas las
codificaciones x87: unnormal, estado de pila/tags completo, C1 y excepciones
no enmascaradas siguen pendientes o producen error explícito.

## Dos referencias y una discrepancia del oráculo

El primer run Rust coincide en los ocho registros, flags enteros definidos,
control, PC de retorno y ventana de pila, pero difiere de Unicorn en bits de
excepción x87 en 603 casos. Se conservó ese informe local como rust-001; no se
eliminaron diferencias para anunciar aprobación.

Se escribió una segunda referencia **sintética propia** en C/asm x64: carga el
valor de 80 bits, aplica el control de truncamiento, convierte a int64, lee estado
y restaura control en el procesador real. No ejecuta bytes ni función del juego.
Las restricciones de salida del asm declaran todos los campos escritos; las
comparaciones finales usan la versión corregida y repetida del harness.

Resultado: **692/692** coinciden entre Rust y las observaciones combinadas:

- Unicorn: los ocho registros, flags definidos, PC, CW y 48 bytes de pila/guardas
  de la función original aislada.
- Procesador x87: entero convertido, bits de excepción 0–5 y CW restaurado de la
  operación propia equivalente. El harness no intenta reproducir sus flags enteros.

Unicorn reporta excepciones distintas del procesador en 603 de esos casos. Esto
limita su uso como referencia de esos bits; no se alteró su resultado ni se toma
su estado FPU como especificación. El informe conserva cada discrepancia con el
hardware, la política de comparación y todos los errores de traducción si aparecen.
Esto tampoco demuestra fidelidad completa de APFloat ni de x87: falta ampliar
operaciones, condiciones especiales y comprobar el estado no cubierto.

## Reproducción y dependencias

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/probe_conversion_contract.py --source '<copia>\rbo.exe' --output out/fpu-conversion/candidato --pcrecomp
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/evaluate_rust_conversion.py --source '<copia>\rbo.exe' --output out/fpu-conversion/rust-nuevo
.\scripts\dev.ps1 test
```

Cada destino debe ser nuevo bajo out. Fuentes del juego nunca van al repositorio.
Rustc_apfloat 0.2.3+llvm-462a31f5a5ab y sus transitivas se guardan en la caché Cargo
externa; licencias/versiones registradas en THIRD_PARTY_NOTICES.md y TOOLS.md.
La [documentación primaria de Float](https://docs.rs/rustc_apfloat/latest/rustc_apfloat/trait.Float.html)
describe los formatos y operaciones disponibles; la aceptación aquí depende de las
pruebas propias, no solo de la descripción del paquete.

Este resultado cierra el subconjunto de comparación diferencial de registros,
flags, pila, memoria y anchos requerido por F2, junto con los experimentos enteros
anteriores. No convierte todo el binario. La estrategia incremental posterior está
documentada en ADR-0003; el runtime completo sigue pendiente de implementación.
