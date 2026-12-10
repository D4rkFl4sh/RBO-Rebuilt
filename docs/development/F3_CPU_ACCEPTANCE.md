# F3 — Aceptación del contexto CPU/memoria acotado

2026-11-16. Se cierra el bloque de **5 puntos de contexto CPU/memoria, operaciones
y ABI** para los cortes definidos abajo, con errores explícitos ante operaciones
no implementadas. Junto al constructor: **F3 7/15 (47%)**, global **27/100**.
No se cierra F3 ni se concede avance jugable.

El criterio de F3 exige recorrer una inicialización acotada con efectos verificados.
La frontera aceptada es el prefijo hasta después de CreateWindowExA, acompañado
por lectores de directorio/gates aislados; no es toda la entrada CRT ni el motor.

| Obligación | Evidencia comprobada |
| --- | --- |
| Memoria guest32 | Imagen autenticada e inerte, permisos, BSS, pila/TEB básicos y heap acotado; rechaza alteraciones, escapes, solapamientos y accesos ausentes |
| Operaciones enteras | 8.400 vectores contra x86 Unicorn: resultados/flags definidos, ADC/SBB, productos/divisiones y rotaciones |
| FPU del corte | 6.516 secuencias FILD i32/FIDIV i32/FSTP f32 contra hardware x87: intermedio80, PC24/53/64, RC4, TOP/C1/status/control |
| ABI/callbacks | stdcall, retorno con signo, handles sin truncar, CPU/FPU interrumpidos restaurados, memoria/servicios persistentes, reentrada y errores visibles |
| Prefijo inicial | 10/10 deterministas y 10/10 con tres APIs Windows reales |
| Creación de ventana AOT | 3/3: replay del árbol nativo en x86 original, 20 callbacks/caso, profundidad máxima 3; registros/flags/pila/memoria/servicios coinciden |
| Directorio PAC | 13/13: doce archivos y ausencia de archivo; no payloads |
| Gates originales | 49/49 con relojes inyectados: QPC/fallback, límites y wrap; flujo entero x86 más FPU hardware independiente |
| Integración propia | 29 pruebas Rust y 10 Python pasan al aceptar este bloque; formato comprobado y 183 archivos originales idénticos |

Informes bajo out/f3-init: integer-resume-002, timer-fpu-001,
differential-final-005, native-final-005, pac-differential-003,
window-differential-002 y timers-differential-002. Artefactos: verified-005,
pac-002, window-005 y timers-002. Derivados no publicables.

La comparación de ventana reutiliza argumentos/resultados de Windows: valida
traducción/reentrada, no paridad independiente del OS. La prueba amplia WndProc
(1.131 casos) retiene 45 diferencias de AF indefinido que esa función no consulta.
No se fuerza al runtime a copiar elecciones arbitrarias del emulador.

## Límites abiertos

- CPU completa, CRT/SEH, contextos multihilo y entrega de excepciones Windows.
- x87 general, tags físicos/operaciones adicionales, control efectivo del CRT,
  excepciones no enmascaradas y pila anómala. Historial numérico soportado limitado.
- Las estructuras de creación se reenvían como referencias opacas no mapeadas;
  leerlas como memoria guest falla. No hay marshaling general ni todos los IME.
- Handlers registrados, COM/objetos, hilos/sincronización y resolución completa
  de recursos: los bloques de **4+4 puntos** de F3 siguen pendientes.
- El prefijo todavía no pasa ShowWindow/actualización, tiempo CRT/sembrado RNG,
  bucle principal, renderizado ni audio. Limpieza del probe host-side.
- Las APIs ANSI dependen del codepage del host; japonés original no validado.

Los cinco puntos reconocen el contexto ejecutable del corte; no cuentan archivos,
instrucciones ni pruebas como porcentaje jugable. Las rutas adicionales deben
extenderlo y revalidarlo; los límites no se convierten en éxito silencioso.
