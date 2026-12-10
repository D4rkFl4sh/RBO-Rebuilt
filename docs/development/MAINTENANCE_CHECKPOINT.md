# Mantenimiento completado — operación 003 (2026-11-30)

Listo para retomar desarrollo. La limpieza termina aquí; no se reanuda F4
como parte del mantenimiento. Se conserva el candidato fixed-window-20261130-001
seleccionado en el launcher y el trabajo preparatorio menu-release-20261130-001.

## Resultado

GB decimales. Ocupación en disco medida por GetCompressedFileSizeW, contando una
sola vez cada identificador NTFS de archivo; no incluye metadatos MFT/directorios.
Los enlaces de Cargo ya existían y no se crearon enlaces nuevos.

| Medida | Inicial | Final aproximado |
|---|---:|---:|
| Tamaño lógico de todos los archivos | 68.55 GB | 68.58 GB |
| Contenido almacenado en disco, sin contar dos veces enlaces | 61.54 GB | 15.97 GB |

**Recuperado neto: aproximadamente 45.57 GB; reducción del espacio en disco: 74.05%.**
El neto incluye las nuevas pruebas, recuperación y auditoría. Los valores de la
medición completa están en `out/maintenance/20261130-cleanup-003/storage-final.json`;
la recuperación y este informe añaden aproximadamente 1 MB después de esa medición.
La compresión no reduce el tamaño lógico ni los requisitos de una copia a un
volumen sin compresión. El ahorro bruto de los diarios es 45.609460994 GB.

## Conservación y clasificación

- A: fuentes, scripts, documentación, configuraciones, checkpoints, ejecutables,
  símbolos, DLL, evidencias y trazas se conservan. Las rutas no cambian.
- B: las cachés actuales y la fixture propia regenerable se conservan; cuando
  corresponde se comprimen. No hay eliminaciones de clase B.
- C: no aparecieron bibliotecas estáticas independientes idénticas adicionales
  en la revisión por SHA-256. No hay eliminaciones de clase C.
- D: no se descartaron archivos por antigüedad ni por presunta obsolescencia.
- E: las bibliotecas históricas cuya reconstrucción exacta no está garantizada
  se mantienen con su contenido intacto, comprimidas cuando resulta aplicable.

Se comprimieron 3940 archivos físicos, equivalentes a 4404 rutas por alias
inmutables preexistentes. Se mantienen las 537 rutas de TARanking.sav y sus
100 variantes únicas. No se comparten configuraciones modificables mediante
enlaces físicos. No se eliminó ningún archivo.

## Validación y recuperación

- SHA-256 comprobado antes y después de cada archivo comprimido; cuatro planes
  y diarios completos. Catorce directorios heredan compresión para salidas nuevas.
- Las 21 rutas esenciales del checkpoint, preferencias y launcher conservan hashes.
- Los 183 archivos originales conservan sus hashes; el juego no se ejecuta.
- Pasan 69 pruebas Rust y 11 Python. Una prueba de enlaces simbólicos se omite
  por permisos. Se valida sintaxis de siete scripts sin ejecutar interfaces.
- `owned-before.zip` conserva 368 archivos propios previos; `owned-after.zip`
  conserva el estado propio al cierre. Ambos tienen manifiestos SHA-256 verificados.
- Git permanece local, sin commits ni archivos rastreados; no hay publicaciones.

Los planes, diarios, manifiestos y resultados están en
`out/maintenance/20261130-cleanup-003`. Los checkpoints y evidencias históricas
continúan en sus rutas; los informes anteriores se conservan debajo.

## Optimización permanente y límites

Se mantiene compresión NTFS normal, transparente y reversible. El coste posible
es más CPU durante lecturas. No se realiza prueba visual; el usuario conserva
ese papel. Para descomprimir un archivo: `compact /U` con su ruta exacta y espacio
libre suficiente. No hace falta extraer archivos para continuar el desarrollo.

El usuario retiró el techo fijo de 150 GB y la prohibición de avisos/uso de Codex.
No se reactiva ninguna automatización. La regla vigente es mantener la carpeta
ordenada y liviana sin sacrificar evidencia. Los scripts comprueban espacio libre
real para cada operación; no recorren todo el árbol para imponer un tamaño máximo.

La revisión automática bloqueó retirar una fixture propia de prueba, sin un
motivo más específico que «blocked by policy». Se conserva (0.15 MB en disco),
con receta de regeneración y resultado de prueba. No hay eliminaciones pendientes.

---

# Mantenimiento terminado — 2026-11-25

Operación002 completada. Trabajo detenido; F4 no se reanuda. El checkpoint de
F4 TITLE_PROGRESS_CHECKPOINT_20261124_002.json y el visor024 se conservan.
La carpeta de auditoría mantiene su identificador de inicio20261124-cleanup-002.

## Resultado de almacenamiento

Tamaños enGB decimales, suma lógica de archivos, sin seguir enlaces.

| Medida | GB |
|---|---:|
| Inicial | 92.486 |
| Final al cierre | 66.707 |
| Recuperado neto | 25.779 |

Reducción: **27.87%**. El neto incluye nuevas recuperaciones, canónicos,
resultados de validación y auditoría. Techo150GB respetado.

## Eliminaciones clasificadas

| Clase | Archivos ausentes al cierre | GB retirados |
|---|---:|---:|
| A, imprescindible | 0 | 0 |
| B, regenerable | 4662 | 8.667 |
| C, redundante | 231 | 17.507 |
| D, obsoleto | 0 | 0 |
| E, incierto | 0 | 0 |

B corresponde a .rlib/.rmeta de dependencias de registro:19 archivos.crate
verificados porchecksum, manifiestos/locks históricos y compilador1.100.0
conservados. Compilación de prueba independiente sin conexión aprobada.

C corresponde a112 bibliotecas idénticas y119 copias históricas de ranking.
Se retiraron inicialmente120 rankings; uno se restauró como prueba real y se
conservó, con almacenamiento independiente. Sólo se consolidaron hermanos de
comparaciones aprobadas idénticos porSHA256; configuration-0, local-config,
semillas referenciadas y resultados fallidos se conservaron.

## Conservación y recuperación

Se conservan98 variantes únicas de ranking, todos los EXE/PDB históricos,
bibliotecas propias históricas únicas (aproximadamente10.2GB), otras dependencias
con entradas inciertas, código generado, recursos derivados, trazas, resultados,
manifiestos, configuraciones, checkpoints y Git. No se borraron directorios
históricos completos ni archivos originales. No se publicó o subió material.
Git sigue enmain sin commits; todo código propio tiene respaldo local verificado.

- recovery-owned-before.zip:345 archivos propios antes de optimizar.
- recovery-owned-ready.zip:350 archivos propios y configuraciones antes de aplicar.
- recovery-owned-after.zip: recuperación del estado final; consultar su manifiesto.
- retained-artifacts/ y retained-rankings/: canónicos privados porSHA, fuera de
  cachés reutilizables y de configuraciones vivas.18 archivos/~0.171GB.
- plan-*.json y sus diarios: clasificación y rutas de cada eliminación.
- restore-compiled-C.json y plan-ranking-duplicates.json: recetas para restaurarC.

Restaurar una copia concreta con el Python externo del proyecto y
scripts/restore_maintenance_copy.py --plan <plan> --path <ruta relativa exacta>.
La herramienta compruebaSHA, rechaza enlaces/rutas fuera de salida y no
sobrescribe un destino diferente. Crea copias regulares, nunca enlaces físicos.
Las dependenciasB se reconstruyen desde sus locks y paquetes preservados.

## Optimizaciones permanentes

.cargo/config.toml deshabilita incremental también al invocarCargo directamente.
El builder conserva sus targets compartidos compatibles y EXE/PDB independientes.
Los comparadores de identifier/modes ahora retiran semillas frescas idénticas
sólo tras aprobar, dejando receta. Se mantiene la política equivalente del
comparador principal. .gitignore ya excluyeout/target/build/cachés correctamente.
Los ejecutores de limpieza validan rutas absolutas y entradas antes de mutar;
no admiten fuentes, originales, EXE/PDB o variantes únicas.

## Validaciones

- Antes:120Rust aprobadas,1 ignorada;15Python aprobadas.
- Después:120Rust aprobadas,1 ignorada;17Python aprobadas,1 omitida por no
  disponer de permisos para crear enlaces simbólicos en esa prueba.
-1526 verificaciones críticas pasan tras cada grupo: checkpoint, fuentes
  generadas y ejecutables018/024, scripts/configuraciones propios.
- Revisión completa:142569 archivos conservados,4893 ausencias clasificadas,
  1 metadato de caché regenerado; ningún cambio inesperado. Las modificaciones
  propias de mantenimiento se contrastaron contra recovery-owned-ready.json.
-183 archivos originales conservan sus hashes;98/98 variantes de ranking
  permanecen. Canónicos privados verificados y restauración real aprobada.
- Visor024: salida0, misma imagenSHAa305d528..., escena8, alpha255 y liberación
  gráfica sin referencias pendientes.67presentaciones frente a65 históricas:
  se conservó el fallo de la aserción inicial y su reevaluación documentada.
  El código fuente controla actualización/dibujo por temporizadores separados;
  no se usa un número fijo de presentaciones como aceptación de tiempo audiovisual.

## Límites y riesgos pendientes

La reconstrucción de cachés retiradas costará tiempo de compilación. No se
promete recompilar byte por byte todos los builds históricos; sus EXE/PDB
permanecen. No se amplió la aceptación deF4: título/película/jugabilidad siguen
pendientes. No quedan eliminaciones pendientes ni se inicia otra fase.

Detalles y hashes: out/maintenance/20261124-cleanup-002/FINAL_REPORT.json,
full-integrity-after.json y verification-after.jsonl. Las mediciones preceden
únicamente a los últimos metadatos y al ZIP final, de tamaño menor a0.01GB.

---

## Historial de la operación001 (estado de aquella pausa)

# Checkpoint de mantenimiento — pausa solicitada, 2026-11-24

Estado: PAUSADO. No continuar limpieza ni F4 sin reanudación explícita.

- Recuperación previa: out/maintenance/20261124-cleanup-001/recovery-owned.zip
  y recovery-owned.json;325 archivos propios, ZIP verificado. Git sin commits;
  historial y objetos conservados. No publicación remota.
- Tamaño inicial lógico:120.950231GB; al checkpoint:83.427977GB.
  Reducción neta:37.522254GB (31.02%).
- B:219 directorios incrementales,112691archivos,31.954741GB eliminados.
- C:5650 .rlib/.rmeta de dependencias de registro idénticas,6.302306GB;
  copias canónicas y fuentes/archivos.crate verificados conservados.
- Registros por ruta: deletion-plan-incremental.json, incremental-deletions.jsonl,
  deletion-plan-duplicate-dependencies.json, dependency-deletions.jsonl.
- No se borró ningún TARanking histórico:519rutas/84variantes,42.542089GB.
  No se borraron ejecutables/PDB históricos, código generado ni evidencia.
- Validación tras ambos grupos:111Rust/0fallos/1ignorada,15Python/0fallos.
  Checkpoint system-messages002 pasa3/3 en checkpoint-replay/results.json
  después del primer grupo. El último recorrido no equivale a título visible.
- Gestión futura: target compartido con copias EXE/PDB independientes, caché
  incremental deshabilitada en scripts y bloqueo exclusivo hasta copiar/probar.
  shared-build-a/b/c completan probe;A no cambió al construirB;copias nlink1.
  Segundo build0.91s;tercero1.17s. Prueba de bloqueo exclusivo pasa.
- seed_storage.py retira sólo semillas nuevas idénticas tras comparación
  aprobada, deja receta antes de borrar y conserva variantes modificadas/enlaces.
  Cinco tests de límites/preservación pasan. En checkpoint-replay retiró las
  tres copias recién creadas, nunca las históricas; no enlaces físicos nuevos.
- Guardado bajo150GB: builder mide bytes y reserva1GiB antes de crear build.
  STORAGE_POLICY.md documenta categorías y conservación. .gitignore existente
  ya excluye out/target/build/logs/cachés; no cambio artificial de exclusiones.
- La revisión SHA de todos los protegidos se interrumpió al pedir pausa.
  protected-before.json contiene54698 hashes. NO se declara auditoría final
  completa. Había pasado revisión de código propio salvo3scripts modificados
  deliberadamente y comprobación de presencia del checkpoint.

Al reanudar mantenimiento: terminar comparación de hashes de protegidos
(exceptuando cambios intencionales documentados y binarios raíz regenerados),
verificar firmas de checkpoints y completar informe final. Conservar todo E.
Los scripts nuevos y modificados deben incluirse en una nueva recuperación
posterior a las optimizaciones; la recuperación previa ya preserva el estado
anterior. No hay nuevas eliminaciones pendientes autorizadas automáticamente.
F4 sigue0/15 y pausado; siguiente desarrollo sigue escena/Present/bucle.
