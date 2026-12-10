# F1 — Camino estático del base hasta el título

Estado: mapa auditado del camino objetivo completado. **No es ejecución del juego**
ni prueba de que el EXE recompilado muestre el título. Fuente SHA-256:
`961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
Metadatos de contratos: `STARTUP_CONTRACTS.json`; grafo ampliado: `BASE_STARTUP_MAP.json`.
Las direcciones y nombres son del perfil base; no trasladarlos a Ex3 por semejanza.

## Secuencia y bifurcaciones identificadas

```mermaid
flowchart TD
  A[0x471502 Entrada PE / CRT / SEH] --> B[0x46DBD0 Ventana y registro de callbacks]
  B --> C[0x439B60 Inicialización y bucle]
  C --> D[COM, configuración y dispositivos]
  D --> E[0x438890 Registra nueve PAC]
  E --> N[0x4245F0 Aviso antiguo: diálogo 109]
  N --> F[Estado inicial 8: logos y advertencias]
  F -->|Retorno 2| T[Estado 2: título]
  F -->|Retorno 3| V[Estado 9: vídeo opcional]
  V -->|Retorno 2| T
  T --> L[0x46B900 Carga Title.IMG y fondo]
  L --> U[0x46C200 Entrada / actualización]
  U --> R[0x46C330 Dibujo del título]
```

El aviso se identifica para la excepción aprobada de la futura recompilación;
no se ha parcheado ni retirado en OG. Las ramas de fallo llevan a limpieza/salida,
no deben convertirse en éxito silencioso. El orden es el de la ruta estática;
Windows puede invocar callbacks durante creación y actualización de ventana.

| Paso | Funciones / estado | Evidencia revisada |
|---|---|---|
| Preparación | 0x471502 → 0x46DBD0 | Call en 0x4715CB; inicialización CRT/SEH, parámetros y módulo |
| Ventana | 0x46DBD0 → 0x439B60 | Call en 0x46DD19; RegisterClassA/CreateWindowExA, foco y mensaje |
| Archivos | 0x438890 → 0x4238B0 | Nueve registros base, audio condicional, IDs y rutas auditados |
| Aviso | 0x4245F0 → DialogBoxParamA | Recurso PE 109; callback 0x4243E0; 0x424310 lee `_notice.txt` y pone texto en control 1002 |
| Estado inicial | dato 0x489638 = 8 | Deseado en 0xD7D0CC, actual en 0xD7D0C8; el bucle inicializa/limpia/actualiza según tablas de 12 estados |
| Logos | estado 8 → 0x402490 / 0x4025F0 | Caution01/02, logo y rare01/02; el update usa 0x45FF80, ya contrastado en 361 entradas |
| Transición | 0x4396DE / 0x4396F4 | Retorno de boot 3 pide estado 9; retorno 2 pide estado 2 |
| Vídeo | 0x438560 / 0x4386B0 | `DATA/Movie/opening.mpg`, reproducción opcional; fin/salto retorna 2 y 0x439A70 pide título |
| Carga título | 0x4392B9 → 0x46B900 | Carga Title.IMG; fallos de carga/objetos devuelven cero |
| Fondo | 0x430240 / 0x430200 / 0x46B510 | Enumeración title_bg001 en adelante, selector y carga del fondo elegido |
| Actualización/dibujo | 0x46C200 / 0x46C330 | Seleccionados por estado 2; draw desde call 0x43967E, bajo gates de actualización/dibujo |

El artefacto comprueba 17 llamadas directas por instrucción; el resto de las
relaciones se respalda por CFG, tablas y revisión de lecturas/escrituras. No se
confunden edges comprobados con un orden temporal medido en el juego.

## Resolución de recursos

`0x423D10` llama al resolver `0x423AA0`: primero intenta el archivo suelto mediante
0x4234C0. Si no existe, consulta slots desde el último al primero; para base,
**8 Update01 → 7 CG → 6 ETC → 5 DATA02 → 4 DATA01 → 3 BG02 → 2 BG01 → 1 SE → 0 BGM**.
Se detiene en el primer match; fallo al reabrir ese archivo PAC no implica probar
automáticamente otra capa. No generalizar este contrato a todos los lectores:
0x424170, usado para existencia/enumeración, tiene además un límite global de búsqueda.

Cadena de imagen identificada: título/boot → 0x46B330 → 0x423FD0 → 0x423D10 →
0x423AA0; lectura suelta o de miembro y preparación de objetos gráficos. La capa
de runtime deberá preservar resultados y errores, no solo encontrar nombres.

Los índices PAC contienen:

- CG.PAC: Caution01/02, Boot_logo, Boot_rare01/02 y Title.IMG.
- Fondos title_bg001–008 en CG.PAC; 009–010 pertenecen a Ex1, 011–013 a Ex2 y
  014 a Ex3. El base no debe enumerar como propios los fondos de expansiones.
- ETC.PAC: `_NOTICE.TXT` base. Existen variantes en los PAC de expansiones.
- Title.IMG también existe en Ex1/Ex2; el perfil y la precedencia deciden cuál usar.
- Movie/opening.mpg es un archivo externo de la instalación, no una entrada PAC
  identificada como tal. Su ruta aparece en las funciones de vídeo.

El PE aporta icono/grupo 101 y diálogo 109; metadatos de tipo, ID, idioma, tamaño
y hash en el informe. No se copiaron los binarios de recursos al repositorio.
La existencia de todos estos candidatos no prueba aún su decodificación ni japonés
original íntegro; la política de sueltos del parche sigue en RESOURCE_LAYERS.md.

## Callbacks e imports: frontera de implementación

| Origen | Destino / contrato |
|---|---|
| WNDCLASS durante creación de ventana | 0x46DD70, callback con cuatro parámetros y RET 16 |
| Registro 0x46DD60, slot 0x026AB018 | 0x438D70; invocado por procedimiento de ventana; tratamiento de retorno propio, no sustituir por LRESULT sin revisión |
| DialogBoxParamA, recurso 109 | 0x4243E0; inicialización, comandos, timer y EndDialog |
| Ventana y mensajes | USER32/GDI32: creación, foco, Translate/DispatchMessage y DefWindowProc |
| Memoria/archivos/proceso | KERNEL32 y CRT: heap, archivos, handles, sincronización y SEH |
| Gráficos/entrada/audio | DDRAW, DINPUT8, DSOUND, WINMM; vtables/objetos y errores son obligaciones del runtime |
| Vídeo y COM | CoInitialize/Uninitialize y ruta de reproducción; no suprimir el vídeo por comodidad |
| Tiempo | QueryPerformanceCounter/Frequency, Sleep y gates de dibujo/cálculo; contrato 60/120 todavía corresponde a F2/F3 |

Los sitios indirectos de servicios y objetos quedan enumerados en los metadatos.
Su implementación, resolución de cada vtable y equivalencia ABI pertenecen a F2/F3;
no se ha afirmado que estén ya traducidos ni que todo el programa esté mapeado.
Se localizaron las entradas, registros, despachos, recursos y fronteras del camino
objetivo; eso cierra el entregable de auditoría F1, no el de ejecución F4.

## Verificación y reproducción

- Catorce tablas de salto revisadas: **420/420 índices válidos normalizados**
  coinciden con referencia x86 aislada del despacho. Handlers no ejecutados por esa prueba.
- Mapa ampliado: 1.098 raíces, profundidad de llamadas 3, máximo 1.500 raíces y
  2.500 instrucciones/raíz; no alcanzó presupuesto ni truncó raíces. El recorrido
  sigue siendo parcial ante indirectas y contiene 398 registros de esos sitios.
- Veintitrés raíces acotadas del camino objetivo y diecisiete anchors de llamadas
  verificados; siete nombres de recursos y catorce fondos localizados por índice.
- Diez tests Python pasan, incluido switch directo con normalización negativa.
- Fuente comprobada por hash antes/después; no se ejecuta el juego ni se escribe en OG.

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/map_base_startup.py --source '<copia>\rbo.exe' --output out/startup-map/nuevo --depth 3 --max-functions 1500
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/build_startup_contracts.py --source '<copia>\rbo.exe' --output out/startup-contracts/nuevo
```

Desensamblados/derivados permanecen bajo out ignorado. Los JSON públicos contienen
metadatos de auditoría; la aceptación visual y jugable se hará con el usuario según
el protocolo de referencia cuando exista el programa construido que pueda recorrerlo.
