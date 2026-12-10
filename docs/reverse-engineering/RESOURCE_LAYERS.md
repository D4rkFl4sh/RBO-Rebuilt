# F1 — Capas de recursos y traducción de la copia identificada

La auditoría es un mapa de procedencia y requisitos observados, no una certificación
de autenticidad ni una recuperación ya probada del japonés. Evidencia reproducible:
`RESOURCE_LAYERS.json`, inventario y `scripts/audit_resource_layers.py`.

## Resultado de la inspección

Los 183 archivos y sus SHA-256 coinciden con el inventario inicial (2.869.708.558
bytes). Los doce directorios PAC se validan de nuevo sin extraer payloads a disco.
Todos los archivos tienen categoría y hash en el JSON; no se incluyen sus contenidos.

El readme local de traducción identifica un parche para Ex3 y describe ejecutables
japoneses de respaldo. La inspección de unpatch.bat confirma que reemplazaría los
dos EXE de Ex3 con sus variantes J y borraría recursos sueltos de CG/Chara/Script.
Ese script no se ejecutó: contiene operaciones destructivas incompatibles con OG
de solo lectura. Las instrucciones del parche son evidencia local, no garantía externa.

| Categoría | Archivos | Interpretación |
|---|---:|---|
| Recursos sueltos CG/Chara/Script | 45 | Objetivos de retirada del parche; excluir de una referencia japonesa candidata |
| EXE activos de Ex3/configurador | 2 | Variantes asociadas al parche por las instrucciones locales |
| Respaldos J de esos EXE | 2 | Candidatos japoneses; hash propio, no intercambiables implícitamente |
| PAC | 12 | Capas empaquetadas; sin copia comercial limpia independiente para certificar su origen |
| Estado local | 11 | Saves/configuración/marcadores; no usar como estado inicial canónico |
| Manuales | 79 | Documentación, no recursos para redistribuir |
| Otros | 32 | Identificados individualmente; no se certifican como originales por descarte |

Los 45 sueltos tienen al menos un candidato PAC con el mismo nombre. Se comparó
SHA-256 del payload empaquetado y del suelto: **42 no coinciden con ninguno de sus
candidatos; tres coinciden con alguno** (STAGE02/04/06.FOB). No se atribuye cada
diferencia exclusivamente a traducción: puede haber versiones distintas. El JSON
enumera todos los candidatos por capa, sin seleccionar precedencia por nombre.

## Requisitos base y expansiones

| Perfil | Capas candidatas observadas en sus literales de rutas |
|---|---|
| Base | BG01, BG02, BGM, CG, DATA01, DATA02, ETC, SE y Update01 |
| Ex1 | Capas compartidas anteriores sin literal Update01; añade Ex1Disc |
| Ex2 | Compartidas + Ex1Disc + Ex2Disc |
| Ex3 y Ex3J | Compartidas + Ex1Disc + Ex2Disc + Ex3Disc |

Todos los nombres corresponden a PAC existentes y con índice validado. La ausencia
de un literal no prueba ausencia de carga dinámica, ni presencia prueba necesidad
en toda ejecución. El build debe identificar el perfil y resolver su dependencia
exacta por flujo de carga; no mezclar las reglas de las expansiones con el base.

Para base hay evidencia adicional de flujo: 0x439B60 llama 0x438890 en 0x439C67.
La rutina 0x438890 prepara capacidad de nueve capas y llama al registro/apertura
0x4238B0 con estos IDs: 0 BGM, 1 SE, 2 BG01, 3 BG02, 4 DATA01, 5 DATA02,
6 ETC, 7 CG, 8 Update01. Las dos ramas de audio pueden omitir BGM/SE según bits
consultados a 0x4031E0. Esto acredita registro por perfil base; **los IDs no
establecen por sí solos orden de búsqueda/override**. La revisión posterior del
consumidor 0x423AA0 confirma sueltos primero y luego slots 8→0 en base;
STARTUP_TO_TITLE.md detalla esa política y los límites de otros lectores.

El inventario contiene DATA/Movie/opening.mpg; esto por sí solo no prueba una
dependencia del EXE base ni que sea requerido para todos los arranques. ETC contiene
seis entradas REP, evidencia de replays empaquetados, sin validar su reproducción.

## Decisiones para la construcción futura

1. Fuente identificada por hash; todos los derivados fuera de OG.
2. Base: nueve PAC candidatos registrados por la ruta descrita; expansiones
   permanecen en capas separadas y se incorporan con su perfil.
3. Referencia japonesa candidata: no aplicar sueltos asociados a retirada del
   parche; para Ex3 usar el respaldo J identificado, sin renombrarlo en OG.
   Esta selección es propuesta para una copia de trabajo, no referencia visual validada.
4. Separar saves/marcadores/configuración locales. No borrar ni heredar silenciosamente.
5. No certificar japonés íntegro ni compatibilidad hasta pruebas del usuario.
   La precedencia del consumidor base descrito está identificada; otros lectores
   y perfiles deben verificarse por separado. Las dudas están localizadas, no ocultas.

Con esto queda realizado el **mapa auditado** de recursos/capas de F1. La restauración
japonesa, precedencia de carga y soporte efectivo son trabajos de implementación
y validación posteriores; el hito no exige afirmar autenticidad comercial.

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/audit_resource_layers.py --source '<instalación original>' --output out/resource-audit/nuevo
```
