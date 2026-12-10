# Mapa inicial del arranque base

**Cierre posterior:** el mapa hasta título está auditado en
[STARTUP_TO_TITLE.md](STARTUP_TO_TITLE.md); F1 está completa en su alcance estático.
El JSON asociado refleja ahora el recorrido final (1.098 raíces, 14 switches).
Las secciones siguientes conservan la explicación del snapshot inicial de 247 raíces.

Fecha: 2026-11-16. Análisis estático, sin ejecutar el juego.
Fuente: base SHA-256 `961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3`.
Metadatos reproducibles: `BASE_STARTUP_MAP.json`. Nombres asignados por análisis;
no son símbolos recuperados del código fuente original.

## Cadena observada

```mermaid
flowchart TD
  A[0x471502 Entrada PE y preparación CRT] --> B[0x46DBD0 Entrada de aplicación]
  B --> C[RegisterClassA y CreateWindowExA]
  C --> D[ShowWindow, UpdateWindow y foco]
  D --> E[0x439B60 Inicialización y bucle principal]
  E --> F[COM, configuración y subsistemas]
  E --> G[0x46DAC0 / 0x46C730 Bomba de mensajes]
  G --> H[0x46DD70 Procedimiento de ventana]
  H --> I[Callback registrado 0x438D70]
  E --> J[Limpieza y CoUninitialize]
```

El diagrama combina llamadas directas y enlaces por callback revisados manualmente.
Es una estructura estática con ramas, no una traza de ejecución ni un camino
ya verificado hasta el título. Las llamadas a creación/actualización de ventana
pueden disparar mensajes antes de completar la inicialización.

| Grupo | Rutina | Evidencia y comentario |
|---|---|---|
| startup_crt | 0x471502 | Entrada PE; prólogo SEH, GetVersion, GetCommandLineA, GetStartupInfoA y llamada a aplicación |
| application_startup | 0x46DBD0 | Copia argumento, limpia tabla de 2.000 entradas, registra clase, crea/muestra ventana, llama inicialización y destruye ventana |
| callback_registry | 0x46DB90 | Comprueba índice menor que 2.000 y almacena puntero; significado completo de la tabla pendiente |
| game_initialization | 0x439B60 | CoInitialize, múltiples inicializaciones con ramas de fallo, bucles, procesamiento de mensajes y limpieza |
| callback_registry | 0x46DD60 | Guarda el argumento en 0x026AB018; recibe 0x438D70 desde 0x439BF3 |
| window_messages | 0x46DD70 | Dirección almacenada en el campo callback de WNDCLASS antes de RegisterClassA; lee 0x026AB018 y lo llama en 0x46DD91 |
| callback_registry | 0x438D70 | Destino del registro anterior; compara mensajes y tiene tablas de salto pendientes |
| window_messages | 0x46DAC0 | PeekMessageA, traducción/despacho, control de foco y Sleep en otra rama |
| window_messages | 0x46C730 | Bomba de mensajes con PeekMessageA/TranslateMessage/DispatchMessageA |
| graphics | 0x46E2C0 | Thunk mediante IAT hacia DirectDrawCreateEx; no es todo el renderizador |
| time_threads | 0x412F40 | Referencias a QueryPerformanceFrequency/Counter y Sleep; semántica temporal pendiente |
| files_configuration | 0x4234C0 / 0x423520 | Wrappers observados de CreateFileA / ReadFile |

## Dependencias y recursos observados

- Arranque CRT: SEH, memoria global y servicios de proceso. La entrada PE no puede
  sustituirse directamente por una llamada aislada sin inicializar ese estado.
- Ventana: USER32/GDI32, clase, icono/cursor y callback. Hay un icono 0x65 referido
  en 0x439C01; falta contrastar todos los recursos necesarios con su directorio PE.
- Configuración: el inicializador pasa los prefijos relativos `.\` y
  `.\_LocalConfig\` a 0x439ED0, con alternativa según retorno. Esa rutina llama
  wrappers de archivos. Los nombres completos, formato y precedencia efectiva
  requieren seguimiento; no se han leído/escrito configuraciones del juego.
- Gráficos/COM: CoInitialize/CoUninitialize y thunk de DirectDraw encontrado.
  Las interfaces COM, vtables, objetos y errores de inicialización no están resueltos.
- Reloj: QueryPerformanceCounter/Frequency no prueba la frecuencia de simulación;
  sigue pendiente reconciliar 60 dibujo/120 cálculo de la documentación.

No se ha localizado con certeza el aviso de actualización ni se ha modificado una
rama para omitirlo. MessageBoxA también aparece en una ruta de error; no debe
identificarse automáticamente con el aviso ni eliminarse sin más evidencia.

## Alcance de la herramienta

`scripts/map_base_startup.py` recorre instrucciones por flujo desde cinco semillas
documentadas (entrada PE, aplicación, inicialización y dos callbacks), con dos niveles
de llamadas directas y máximo 500 raíces/2.500 instrucciones por raíz. Una raíz de
recorrido no prueba un límite de función original; pueden existir solapamientos y
saltos de cola. No se siguen llamadas indirectas, jump tables, tablas de constructores
ni manejadores SEH automáticamente. Los callbacks añadidos como semillas requieren
evidencia manual y están identificados expresamente.

Resultado actualizado: **247 raíces**, 231 aún sin clasificación funcional, **166 sitios
indirectos sin resolver** en los registros de recorrido. Ningún límite de presupuesto
se alcanzó; eso no equivale a CFG completo, pues los saltos indirectos detienen ramas.
La clasificación automática de las otras rutinas solo refleja APIs directas.

Las salidas locales `out/startup-map/four-switches-001/groups/<grupo>/<dirección>.asm.txt`
contienen comentarios de identidad, grupo y certeza. Se conservan ignoradas por Git;
el JSON compartible contiene metadatos, sin bytes, recursos ni desensamblado completo.

```powershell
& 'C:\Decompiler\Projects\tools\rbo-native\python\Scripts\python.exe' scripts/map_base_startup.py --source '<copia del usuario>\rbo.exe' --output out/startup-map/nuevo
```

El hash del EXE se comprueba al inicio y al final; no cambió. No se instaló herramienta
nueva ni se ejecutó el juego. Cinco tests sintéticos verifican ramas, retorno,
indirectas, presupuestos e índices de tablas; siete tests Python totales pasan.

## Tablas de salto resueltas

Se añadieron cuatro descriptores tras revisar las cotas, normalización de índices,
tabla de bytes y tabla de punteros, asociados al hash base exacto:

| Sitio del salto | Tabla de punteros | Tabla de índices | Entradas comprobadas |
|---|---|---|---:|
| 0x46DDF3 | 0x46E13C | 0x46E154 | 28 |
| 0x438D93 | 0x438EF4 | 0x438F0C | 15 |
| 0x46E027 | 0x46E170 | 0x46E184 | 50 |
| 0x46E0CB | 0x46E1B8 | 0x46E1CC | 242 |

El lector exige índices dentro de la tabla de punteros y destinos en secciones
ejecutables. El recorrido exige el operando JMP indexado esperado. No es detección
automática general de switches y no se aplica a otros hashes.
Se contrastaron **335/335 índices normalizados válidos** contra Unicorn ejecutando
solo la carga de byte y el salto del original en memoria aislada, con registros
de índice inicializados. No se ejecutaron los handlers ni se comprobaron por esa
prueba las ramas previas para mensajes fuera de rango.

0x46DD70 pasa de 232 instrucciones del primer mapa a 316, sin jump tables pendientes
en ese recorrido; conserva diez sitios de llamadas indirectas. 0x438D70 llega a 111
instrucciones y no conserva indirectas en su recorrido. Aparecen cuatro raíces nuevas:
0x438D60, 0x415E60, 0x46C370 y 0x46C7D0. El total de indirectas sin resolver sigue
en 166 porque las ramas descubiertas aportan nuevas llamadas; no mide retroceso.

La revisión de 0x439ED0 identifica el patrón de concatenación de prefijo y nombre
y las referencias `NoBgmPlay.txt` y `_FCommand.Txt`. Se usan prefijos `.\\` y
`.\\_LocalConfig\\` desde el inicializador. No se ha validado aún su formato completo,
prioridad efectiva, contenido ni efecto en audio/jugabilidad; no se modificaron archivos.

## Próximo corte de trabajo

Resolver los destinos de callbacks aún indirectos de 0x46DD70; completar archivos
de 0x439ED0 y las inicializaciones que salen de 0x439B60. Después aislar un camino
de inicialización para traducirlo con contratos de imports y callbacks comprobables.
Estas eran las tareas pendientes del snapshot inicial; el cierre posterior de
STARTUP_TO_TITLE.md y F1_ACCEPTANCE.md registra la evidencia que las amplía.
