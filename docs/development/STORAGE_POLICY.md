# Conservación y almacenamiento de RBO Native

Autorización del usuario: 2026-11-24. La limpieza clasificada reemplaza la
prohibición anterior de borrar cualquier archivo antes de una versión funcional.
El desarrollo F4 sigue pausado; mantenimiento no significa reanudarlo.

| Clase | Regla |
|---|---|
| A — imprescindible | Conservar código propio, scripts, pruebas, documentación, historial Git, manifiestos, hashes, configuraciones necesarias, checkpoints y evidencia única. |
| B — regenerable | Sólo retirar con entradas, herramientas y configuración conservadas. Cachés incrementales no constituyen checkpoints; conservar sus manifiestos y ejecutables. |
| C — redundante | Exigir SHA-256 idéntico, copia canónica conservada y ausencia de consumidores afectados. Registrar cómo restaurar las rutas. |
| D — obsoleto | Exigir sustitución validada y ausencia de evidencia única; la antigüedad no basta. |
| E — incierto | Conservar; no adivinar utilidad ni descartar por tamaño. |

## Construcciones

`scripts/build_initialization.ps1` utiliza un target compartido en
`target/aot-shared-rust-1.100.0`. Cargo conserva sus controles de compatibilidad de
compilador, paquetes y características. No copiar fingerprints entre compilaciones.
Cada experimento recibe copias regulares independientes del EXE y PDB en sus rutas
históricas `target/debug`; una compilación posterior no reemplaza su ejecutable.
Un bloqueo exclusivo propio cubre compilación, copia y probe del target compartido;
otro builder simultáneo falla sin reemplazar el artefacto del primero.
`-IsolatedTarget` permite una compilación separada cuando sea necesario.

Los scripts de construcción y desarrollo deshabilitan la caché incremental durante
su ejecución y restauran la variable de entorno al terminar. El usuario retiró
el límite fijo de 150 GB el 2026-11-30. La prioridad es mantener la carpeta
ordenada y liviana conservando evidencia y progreso. Los scripts comprueban el
espacio libre real del volumen: 1 GiB para los probes acotados actuales y 3 GiB
para preparar el vídeo. Estas reservas de operación no limitan el tamaño total
del proyecto; revisar su suficiencia antes de una generación mucho mayor.

## Semillas y temporales

No compartir mediante enlaces físicos archivos de configuración modificables.
Los comparadores crean copias regulares aisladas por prueba.
Después de una comparación completa aprobada, `seed_storage.py` sólo retira las
copias nuevas de TARanking.sav idénticas a la semilla externa conservada. Primero
escribe `ranking-copy-retention.json` con rutas y hashes de restauración. Conservar
variantes modificadas, archivos enlazados y todos los datos de ejecuciones fallidas.
Para restaurar una copia retirada, verificar el hash de la semilla indicado en el
registro y copiarla normalmente a la ruta registrada; no crear un enlace físico.

Los rankings históricos sólo pueden consolidarse mediante un plan explícito de
claseC, con resultados aprobados, SHA idéntico, canónico privado estable y receta
de restauración. Mantener semillas referenciadas, configuration-0, local-config,
variantes únicas y fallos. Nunca usar el canónico como configuración viva ni
compartir datos modificables mediante enlaces físicos. Las pruebas antiguas y
sus trazas/manifiestos se conservan: siguen sirviendo como regresiones.

## Limpieza y recuperación

No borrar `out` ni una carpeta histórica completa. Los scripts de limpieza
requieren planes locales clasificados, validan rutas absolutas y rechazan enlaces.
Antes de aplicar un grupo: recuperación local, pruebas base, clasificación y
dependencias. Después: integridad y regresión; detener ante cambios inesperados.
Conservar ejecutables/PDB históricos, código generado, locks y manifiestos: no se
garantiza recompilar byte por byte versiones antiguas sin su código propio exacto.

La recuperación de código propio y la auditoría de esta operación están en
`out/maintenance/20261124-cleanup-001`. Restaurar el ZIP en otra carpeta y comprobar
su manifiesto antes de decidir cualquier sustitución del proyecto actual.
La recuperación no contiene la instalación original ni cuerpos generados del juego.
Las exclusiones existentes de `.gitignore` cubren `out`, `target`, `build`, logs y
cachés Python; no publicar las recuperaciones ni recursos derivados.


## Operación002 cerrada el2026-11-25

Ver MAINTENANCE_CHECKPOINT.md y out/maintenance/20261124-cleanup-002.
Los canónicos privados y las recetas son imprescindibles para las copiasC
retiradas: no eliminarlos por estar bajoout. .cargo/config.toml deshabilita
incremental globalmente para este proyecto. Caches de registroB sólo se retiran
con compilador, locks, configuración y archivos.crate verificados disponibles.
Bibliotecas propias históricas únicas y PDB/EXE siguen protegidos.

## Compresión transparente de evidencia — operación 003 (2026-11-30)

La evidencia local grande puede conservarse con compresión NTFS normal (LZNT1).
El contenido, nombre y ruta permanecen disponibles sin extracción. Esto reduce
el espacio **en disco**, no el tamaño lógico que muestra la suma de archivos ni
el tamaño de una copia a un sistema sin compresión. No utilizar enlaces físicos
para configuraciones ni convertir esta optimización en permiso para borrar
evidencia única. No se comprime la instalación original.

`scripts/compact_evidence.py` exige un plan local en `out/maintenance`, rutas bajo
`out` o `target`, archivos regulares y SHA-256 verificado antes
y después de cada operación. Rechaza enlaces simbólicos y recorridos fuera del proyecto;
registra los cambios en un diario. Ante un error se detiene sin continuar con
otros archivos. No modifica contenido ni ejecuta el juego.

Si una operación se interrumpe, conservar su diario y preparar otro plan sólo
para los archivos pendientes. No sobrescribir el registro parcial para reanudar.

Los directorios de salida indicados en el plan heredan la compresión para
archivos nuevos. Las copias de configuración continúan siendo independientes y
modificables. No hay limpieza automática de fallos, checkpoints ni variantes de
rankings. Para revertir la compresión de un archivo se puede usar `compact /U`
con su ruta exacta; requiere espacio para volver a almacenarlo sin compresión.
La lectura de archivos comprimidos puede consumir más CPU; las pruebas visuales
siguen a cargo del usuario.

Las configuraciones enlazadas no se comprimen con esta herramienta. Para los
artefactos inmutables que Cargo ya haya enlazado, el plan debe enumerar todos sus
alias existentes y demostrar que corresponden al mismo archivo dentro del
proyecto. Se comprime una sola vez ese archivo sin crear ni quitar enlaces; si
falta un alias o apunta fuera del proyecto, se conserva sin intervenir.

Las bibliotecas estáticas duplicadas sólo se retiran tras conservar una copia
privada por SHA-256. El plan de clase C guarda cada ruta y su canónico. Los
ejecutables, DLL, PDB, fuentes generadas, resultados, manifiestos y configuraciones
históricos siguen en sus rutas. Una ruta de biblioteca retirada puede restaurarse
con `scripts/restore_maintenance_copy.py --plan <plan> --path <ruta>`; se crea una
copia regular y nunca se sobreescribe una variante distinta.
