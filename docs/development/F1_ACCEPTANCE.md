# Cierre de F1 — Auditoría de la referencia

F1: **6/6 entregables, 100%** dentro del alcance definido en PROJECT_PHASES.md.
El denominador y los criterios no cambian. Avance global ponderado: **15/100**.
Jugabilidad verificada: **0%**; el juego recompilado aún no inicia.

| Entregable | Evidencia | Alcance del cierre |
|---|---|---|
| Inventario | installation-inventory-2026-11-16.json | Rutas/tamaños/SHA-256 de 183 archivos |
| Perfiles base/expansiones | EXECUTABLE_PROFILES.json | Identidades de EXE, sin certificar autenticidad comercial |
| Directorios PAC | RECOMP_FORMAT_CHECKS.json y RESOURCE_LAYERS.json | Doce archivos, 1.639 entradas, límites y continuidad |
| Capas y traducción | RESOURCE_LAYERS.md/JSON | Sueltos del parche, respaldos J, dependencias observadas y límites de procedencia |
| Inicio hasta título | STARTUP_TO_TITLE.md, STARTUP_CONTRACTS.json y BASE_STARTUP_MAP.json | Estados, callbacks, imports/fronteras, paquetes, aviso, boot, vídeo y carga/dibujo de título localizados estáticamente |
| Protocolo de referencia | REFERENCE_COMPARISON_PROTOCOL.md | Procedimiento y criterios definidos; capturas y validación del usuario aún pendientes |

Los archivos de evidencia anteriores están en docs/reverse-engineering salvo el
protocolo y este cierre en docs/development. Los puntos se conceden por los
entregables auditados, no por número de funciones, documentos ni casos de test.

Pasan a las siguientes fases las obligaciones registradas: implementación Win32/COM,
callbacks/ABI, generador definitivo, FPU/temporización, decodificación de recursos,
restauración japonesa validada, ejecución y comparación con referencia, y cobertura
de juego/expansiones. No se borran incertidumbres: los metadatos conservan sitios
indirectos y el mapa no es una recuperación de todas las funciones del binario.

El siguiente trabajo es F2: usar el camino identificado para elegir un corte de
inicialización traducible, comprobar su contexto/imports y resolver contratos de
FPU/tiempo antes de adoptar el generador/runtime. No requiere una decisión nueva
del usuario para dar por cerrada esta auditoría estática.
