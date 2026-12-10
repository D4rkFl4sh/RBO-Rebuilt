# EXP-0002 — Función real con memoria y bifurcaciones

Fecha: 2026-11-16. Resultado: 361/361 entradas coinciden en el alcance descrito.
No es un arranque del juego ni una elección definitiva de runtime.

## Fuente y selección

EXE base identificado por SHA-256
`961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
Función en VA `0x0045FF80`, 85 bytes; SHA-256 del intervalo:
`97c30ef3f886d6e66aa3e2e19715d4380a151f37959a9b4990deb1a6ee84f0da`.

Se encontró al revisar destinos de llamadas directas del desensamblado del base;
aparecen cinco llamadas directas en ese barrido, sin afirmar que sean todos sus usos.
La función completa tiene retornos y saltos internos, lee un argumento de pila y
actualiza una estructura de seis palabras. No llama a otras funciones ni accede
a globals/API/FPU. El harness valida que el intervalo se decodifica completo y
que los destinos de salto son instrucciones dentro del mismo intervalo.

El comportamiento observado es una actualización por modo, con suma/resta de
32 bits, comparación con signo y saturación a un extremo. Se modeló matemáticamente
de forma independiente de las operaciones de CPU del traductor. Los nombres
«modo», «valor» y «extremo» son etiquetas de análisis; aún no se conoce con certeza
su significado en la jugabilidad ni su relación con el arranque.

## Qué se ejecutó

1. Lectura y comprobación del hash del archivo original, sin lanzar su proceso.
2. Referencia: solo el intervalo aislado en Unicorn 2.1.4, sin Windows ni acceso
   a archivos, con memoria/pila fabricadas y límite de 1.000 instrucciones.
3. Comprobación del retorno y objeto de la referencia contra el modelo matemático.
4. Traducción estática local con pcrecomp, commit
   `837e037f4cde5f077e47033875df48d224185a01`.
5. Compilación C a EXE x64 con GCC existente y ejecución del nuevo EXE. Su rutina
   ejecuta C compilado; no contiene intérprete ni fallback a bytes originales.
   Cualquier despacho externo aborta. No se adopta C como lenguaje final de RBO.
6. Comparación de ocho registros generales, ESP/retorno, flags aritméticos definidos,
   seis palabras del objeto y ausencia de cambios fuera del objeto en los 256 KiB
   de la región de datos/pila reservada. No se comprueba toda la memoria del proceso.

Casos: 105 combinaciones de modos 0/1/2/3/0xFFFFFFFF, siete valores límite y tres
pasos; además 256 entradas con semilla fija 20261116. Incluyen wraparound,
extremos con signo, paso cero, extremos invertidos y modos distintos a los esperados.
El alcance es una invocación por entrada, con flags iniciales fijos y un puntero válido;
no cubre secuencias de frames, punteros inválidos ni todos los estados posibles.
AF se compara en modo cero y se excluye en las otras rutas porque terminan en XOR,
que deja ese flag indefinido. No se ignoran flags definidos para aprobar resultados.

## Reproducción y archivos

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/evaluate_real_function.py --source '<copia del usuario>\rbo.exe' --output out/real-function/nueva-prueba
```

El destino debe ser nuevo y estar bajo `out`, fuera de la instalación fuente.
Se rechaza otro hash. Herramientas y versiones: `TOOLS.md`.
El script propio no incluye bytes ni fuente generada del juego. El intervalo,
C generado, EXE y logs quedan únicamente en la salida local ignorada por Git.
El informe sin código ni recursos se conserva como `REAL_FUNCTION_RESULTS.json`.

Se ejecutaron dos builds separados, `out/real-function/run-001` y `run-002`;
la segunda añade seguimiento de cobertura y validación del intervalo.
La segunda prueba recorre las 33 direcciones de instrucciones del intervalo; esto
no demuestra todas las combinaciones de caminos. Ambas producen C idéntico byte
por byte (SHA-256 `739777c9f20584b931ea7fe7b5068b3b31f992a4559071dfb8a57e19737bcc23`).
El hash del EXE fuente se comprueba de nuevo al terminar. Esto verifica ese archivo,
no sustituye un nuevo inventario completo de la instalación.

## Consecuencia

Cierra los dos puntos de F2 por función real no trivial contrastada: planificación
12%, jugabilidad verificada 0%. Continúan pendientes la aceptación diferencial más
amplia, brecha AF de Theseus, callbacks/imports, FPU/tiempo y selección mediante ADR.
El siguiente trabajo es trazar el inicio base y seleccionar una función conectada
con ese camino; esta función aislada no prueba que pueda cargarse un escenario.

## Organización posterior

El generador actual separa la rutina comentada en un grupo state_updates y el
harness en generated.c. La repetición grouped-001 conserva 361/361 resultados
y 33 instrucciones cubiertas. Los hashes de C anteriores corresponden a la
versión monolítica archivada; véase FUNCTION_ORGANIZATION.md.
