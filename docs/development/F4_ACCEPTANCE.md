# F4 — Aceptación parcial (2026-11-30)

F4 permanece en curso. Criterios/pesos sin cambios: PROJECT_PHASES.md.

| Entregable | Puntos aceptados | Evidencia y límites |
| --- | ---: | --- |
| Arranque traducido hasta título original | 5/5 | Usuario confirma título/menú, también saltando Caution, con candidato title-text-20261130-001. Base rbo.exe identificado por SHA961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3; cuerpos Rust AOT y fronteras host, sin ejecutar original. |
| Comparación gráfica/animación/encuadre | 0/4 | Referencia y avances parciales; falta contraste completo. Usuario confirma arrastre sin fallo con fixed-window-20261130-001. |
| Sonido/música/vídeo de la secuencia | 0/3 | Opening validado y navegación de menú confirmada; falta aceptación completa del sonido de la secuencia. |
| Primer launcher/configuración/cierre | 0/3 | Launcher único y tamaños 1024×768/1280×720 probados; W/S y arrastre confirmados. Cierre limpio completo pendiente. |
| Total | 5/15 | Navegación y arrastre confirmados; entrada a partida y jugabilidad pendientes. |

Fuentes: feedback directo del usuario y registros menu-20261130-011519-f365182a
(fin deopening y fallo WM_MOUSEACTIVATE) y011754-4d11a93b (Play0 rechazado al
usar menú). El cierre por error deja stdout vacío; no se inventan snapshots de
escena inexistentes. La confirmación de apariencia del menú proviene del usuario.

Feedback posterior del 2026-11-30: puede mover la ventana y navegar arriba/abajo.
Start Game y View Ranking fallan en la liberación compartida del título, entrada
46BB30 (registros 014527-931b34e5 y 015251-9d569576). El candidato preparatorio
menu-release-20261130-001 compila esa liberación; las pantallas siguientes todavía
necesitan traducción. No se acepta una transición por el solo hecho de compilar.

F5 comienza al desarrollar el recorrido jugable desde selección/carga hacia una
sección del base. Entrar al primer nivel es un hito dentro deF5; detectar teclas
en el menú no cambia por sí solo de fase. No hay jugabilidad aceptada todavía.
