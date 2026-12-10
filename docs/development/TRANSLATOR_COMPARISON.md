# Comparación inicial de traductores

Fecha: 2026-11-16. Entorno: Windows x64, Rust 1.100.0.

## Resultado

| Candidato fijado | Generación y compilación | Casos coincidentes con Unicorn 2.1.4 |
|---|---|---:|
| Theseus `33ca29dc44cb914f7443aa5df90e8081820d1f67` | Rust, correctas | 6/10 |
| pcrecomp `837e037f4cde5f077e47033875df48d224185a01` | C, correctas | 10/10 |

Esto completa la comparación inicial de F2, no selecciona herramienta definitiva.
El juego todavía no inicia. Los diez casos pequeños no representan cobertura de RBO.

## Método y reproducción

`scripts/evaluate_translators.py` crea un PE32 sintético propio sin datos del juego.
No acepta una instalación de RBO como argumento. El mismo código se ejecuta en
Unicorn como referencia y se traduce anticipadamente con ambas herramientas.
Los EXE nuevos ejecutan Rust/C compilado; Unicorn solo participa en la prueba.

Ejecutar desde la raíz con las herramientas descritas en `TOOLS.md`:

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/evaluate_translators.py --output out/translator-evaluation/run-003
```

El destino debe ser nuevo y estar bajo `out`. La ejecución genera fuentes, binarios,
logs y `results.json`. Una compilación fallida se registra como error por candidato;
consultar el informe, no interpretar el código de salida del harness como aprobación.
La primera ejecución falló por una llamada incorrecta al inicializador de Theseus
en nuestro harness; se corrigió su firma sin modificar el traductor externo.
El resultado válido es `out/translator-evaluation/run-002/results.json`, conservado
también como `TRANSLATOR_COMPARISON_RESULTS.json` sin binarios ni recursos del juego.

Casos: retorno constante, desbordamiento de 32 bits, ADC con acarreo, salto firmado,
argumentos/pila y escritura en memoria con RET 8, bucle, llamada directa, indirecta,
operación de 8 bits y rotación con escritura. Cada caso tiene una entrada fija.
Se comparan los ocho registros generales, CF/PF/AF/ZF/SF/OF definidos y una palabra
de memoria de salida; ESP comprueba el retorno y limpieza de argumentos. Se excluye
OF en la rotación de ocho posiciones porque su valor es indefinido.

SHA-256 del PE sintético: `60b1af19a00b2a5509aef137a86e67bdcb8452981b26e376f3907f98ebf6446c`.

## Diferencias observadas

Theseus devuelve los mismos registros y memoria en los diez casos, pero difiere
en AF (bit 4) en cuatro: wrap32 (0x55/0x45), signed_branch (0x814/0x804),
stack_and_memory (0x10/0x00) y byte_width (0x55/0x45), esperado/observado.
La fuente local confirma que `runtime/src/flags.rs` no declara AF y
`runtime/src/ops/flags.rs` deja su actualización comentada. No se parcheó ni
se eliminó AF de la comparación para obtener una aprobación artificial.
No se ha demostrado si esa brecha afecta un camino concreto de RBO.

pcrecomp coincide en las observaciones de los diez casos. No demuestra que carezca
de errores: faltan entradas variadas, instrucciones adicionales, callbacks de Windows,
COM, excepciones, FPU/x87, temporización y funciones reales. La memoria C de evaluación
usa una reserva baja de Windows; no constituye el diseño de memoria final.

Pruebas upstream adicionales: ocho tests del runtime Theseus aprobados; selftest C
de pcrecomp correcto; selftest de emisión x87 correcto. Este último comprueba emisión,
no equivalencia numérica de x87 de RBO. SDL3 solo permite enlazar la evaluación Theseus.

## Siguiente criterio

F2 recibe los dos puntos por comparar candidatos. La aceptación diferencial general
permanece pendiente por la brecha observada y el alcance reducido. Antes de adoptar
un runtime se requiere una función real no trivial, mayor matriz de entradas y
contratos de FPU/tiempo. Avance de planificación: 10%; jugabilidad verificada: 0%.
