# M1 — Auditoría inicial de la instalación de referencia

Fecha: 2026-11-16. Estado: inventario estático confirmado; formatos y ejecución pendientes.

Actualización posterior: la [revisión completa de los documentos de Recomp](RECOMP_DOCUMENT_REVIEW.md)
amplía este primer informe y corrige interpretaciones DAT de las fuentes antiguas.
El usuario ha pospuesto la subida a GitHub hasta disponer de algo funcional.

## Método y evidencia

Se inventarió la carpeta original indicada por el usuario, separada de RBO Native.
Se leyeron los archivos para calcular tamaños y SHA-256, sin ejecutar binarios,
extraer recursos ni escribir en la instalación. El informe no incluye contenido
de los archivos ni rutas absolutas del equipo.

Evidencia reproducible: [inventario JSON](installation-inventory-2026-11-16.json).
Herramienta propia: `tools/audit_installation.py`, Python 3.12.10, biblioteca estándar.

```powershell
python tools/audit_installation.py '<instalación original>' '<informe nuevo fuera de la instalación>.json'
python -m unittest discover -s tests/unit -p 'test_*.py'
```

La herramienta rechaza destinos dentro de la instalación y no sobrescribe informes.
Los enlaces se excluyen. Los hashes identifican esta copia, no certifican su
procedencia, integridad respecto a una edición comercial ni compatibilidad.

## Hechos confirmados

- 183 archivos; 2.869.708.558 bytes.
- 12 archivos PAC, 36 FOB, 9 IMG y un MPG.
- 14 ejecutables, incluidos configuradores y desinstaladores; ninguna DLL local.
- Hay ejecutables llamados `rbo.exe`, `rbo_ex1.exe`, `rbo_ex2.exe`,
  `RBO_Ex3.exe` y `RBO_Ex3J.exe`, además de manuales para base y tres expansiones.
- `RBO_Ex3.exe` y `RBO_Ex3J.exe` tienen tamaños y hashes distintos.
  No deben tratarse como binarios intercambiables durante la investigación.
- Existen archivos de guardado/configuración: cuatro RV4 y tres V4.

La presencia de estos nombres no prueba que cada edición esté completa o funcione.

## Documentación previa consultada

En el proyecto vecino `Ragnarok Battle Offline Recomp` se revisaron `README.md`,
la sección inicial de `TECHNICAL_NOTES.md`, `GAME_ASSETS.md`, la sección inicial
de `Assets_Documentation.md` y los informes históricos `Analisis/01_inventario.md`
y `Analisis/02_dependencias.md` (la salida de consulta de estos dos fue truncada).
No se incorporó código de ese proyecto ni recursos del juego.

- El README describe un lanzador que usa el ejecutable original. Ese enfoque
  no satisface el objetivo del motor nativo.
- Las notas identifican los inventarios históricos con otra ruta de instalación.
  Sus cifras difieren del inventario actual y no se adoptan como evidencia actual.
- Los catálogos atribuyen funciones a FOB/IMG y describen PAC como comprimidos;
  estas descripciones quedan pendientes de verificación independiente.
- Las notas registran dificultades de inicio del lanzador y limitaciones de las
  pruebas. No prueban ejecución del motor nativo ni un fallo reproducido aquí.
- Hay materiales históricos identificados con DeepSeek. No se utilizaron como
  fuente ni se invocó ese servicio.

## Hipótesis y siguientes verificaciones

1. Comparar metadatos PE e importaciones de los cinco ejecutables del juego,
   conservando sus hashes como identificadores. No asumir dependencias de los
   informes históricos ni confundir importaciones con llamadas ejecutadas.
2. Investigar el índice PAC con lecturas acotadas y pruebas sintéticas antes
   de implementar lectores; compresión y prioridades de archivos siguen abiertas.
3. Determinar diferencias entre variantes de expansión y traducción mediante
   evidencia; los sufijos de nombre por sí solos no establecen una versión.
4. Definir una prueba de referencia observable antes de implementar gameplay.

## Estado de M0 y límites

Git local inicializado en `main`. La licencia aún requiere titular y año.
GitHub privado sigue pendiente de acceso a la cuenta y selección de propietario.
La base se configuró con CMake y Visual Studio 2022, se compiló en Release con
MSVC 19.44 y se ejecutó su mensaje fundacional correctamente en Windows x64.
Las dos pruebas sintéticas del inventario pasaron. El flujo de GitHub Actions
incluye esas pruebas para Windows y Linux, pero no se ha ejecutado remotamente.
No se declara compatibilidad del juego base, expansiones, Linux ni ARM64.
