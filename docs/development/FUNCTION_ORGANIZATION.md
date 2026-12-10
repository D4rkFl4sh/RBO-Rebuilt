# Organización y comentarios de funciones

Regla solicitada por el usuario: agrupar funciones por responsabilidad y comentar
lo que hacen. Se aplica al análisis y generación a partir de esta etapa.

Grupos actuales: preparación CRT, entrada de aplicación, inicialización del juego,
ventana/mensajes, registro de callbacks, gráficos, archivos/configuración, tiempo,
actualización de estados y no clasificado. Los grupos se amplían con evidencia;
audio/entrada no se atribuyen por proximidad a otra rutina.

Cada función conserva la dirección como identificador trazable y añade nombre
descriptivo, grupo, evidencia y grado de certeza. Documentar argumentos, retorno,
efectos, precondiciones y límites cuando se hayan identificado. Un nombre provisional
no sustituye al símbolo por dirección ni afirma recuperar el nombre original.

La primera función traducida con memoria se emite ahora en
`groups/state_updates/bounded_state_update.inc`, con comentario de contrato;
`generated.c` separa soporte de prueba y harness y la incluye sin reescribir su cuerpo.
No se dividen arbitrariamente bloques internos en funciones C: eso cambiaría el flujo
y exigiría nuevas comprobaciones de flags, pila y retornos. Los grupos reúnen rutinas
completas conservando la traducción comprobada.

Los 243 registros del mapa de inicio llevan grupo y comentario de certeza. Las
rutinas sin propósito identificado permanecen en `unclassified` con su dirección;
sus archivos locales lo indican expresamente. No se inventan nombres de jugabilidad.

Cuerpos traducidos y desensamblado permanecen bajo `out`, ignorados. El código propio
del generador y los metadatos de organización se mantienen aparte. La prueba agrupada
`out/real-function/grouped-001` vuelve a pasar 361/361 casos y cubre 33 instrucciones.
No se modifica retrospectivamente el código de los experimentos archivados.


## Extensiones Rust AOT de F3

Los módulos generados actuales son Rust, agrupados bajo `src/groups` del build
local. El `.inc` C anterior corresponde únicamente al experimento histórico F2.
Los comentarios generados conservan dirección, entradas (CPU/pila/memoria), efectos
y certeza del intervalo decodificado. Los nombres descriptivos no son símbolos
originales. Los contratos específicos de lectores están en
[SYS/configuración](../reverse-engineering/SYSTEM_CONFIGURATION.md).

| Grupo | Funciones por dirección | Efectos comprobados / límite |
|---|---|---|
| system_save | 0x4318B0, 0x431880, 0x431740, 0x431780, 0x4317E0, 0x4317B0 | Lectura/defaults de doce palabras; sin semántica de campos atribuida |
| data_transform | 0x460190, 0x45F5D0 | Transformación/estado/checksum de fixture propia |
| system_configuration | 0x402E30, 0x402EB0, 0x403230, 0x4031F0, 0x402FB0 | Defaults/lectura/getters; no normalizar opciones |
| configuration_application | 0x40D6A0, 0x40D6B0 | Copia de parámetro a dos destinos; significado funcional pendiente |
| ime_initialization | 0x46C770, 0x46C7D0 | Obtención/desasociación/liberación observadas; no texto japonés general |
| ime_import_thunks | 0x46FDC6..0x46FDE4 | Saltos a contratos IMM32 tipados; el intervalo no es una función única |
| engine_messages | 0x438D70, 0x438D50, 0x46DD60 | Handler parcial, marca de transición y registro; destinos restantes fallan |

`ime_session.rs` es código propio de plataforma, no un cuerpo recuperado. Su
contrato requiere ventana/hilo propios, tokens de tipo conocido y callbacks sin
préstamos vivos. `0x46FDE4` es una frontera propia de liberación de heap acotado,
separada de los thunks IMM32 y explícitamente distinta del allocator CRT general.

Los builds de prueba conservan fallos de generación y errores de prueba en sus
logs locales. Un intervalo que no decodifica se rechaza; no se redondea ni añade
un fallback. Cada nueva familia debe contrastar efectos antes de ampliar el corte.
