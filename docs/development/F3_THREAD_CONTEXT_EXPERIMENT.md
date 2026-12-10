## Avance comprobado — creación desdecola fuente yprecisiónWin32

La llamadaCreateThread4182E9 ya cruza eldriverSession ycreaelworker417F20 con
laVMcompartida. La referenciax86 verificaABI6argumentos/stdcall24/IDout/handle y
registros/flags definidos. Clase/eventos propios; constructorcompleto/streaming y
GetExitCodeThread/cierre418490 desdeelmotor pendientes. No aceptaciónS4.
Cincuentaciclos conVMnueva mantienenhandles/GDI/USER; no prueban reutilizar los
16contextos deunProcess. FPUworker pasa aCW027F según48observacionesSDKWin32/
Win64 sinCRT, padrevariado yDLLsSystem32. Los diagnósticos no reproducen audio.

## Estado vigente — integración parcial, 2026-11-23

F3 **13/15**, S4 pendiente. Session yProcess usan **SharedMachine** como
propietario común deCPU/memoria. Process.advance/complete restauranresidente
tras cada corte/error/pánico. La guarda espera aotro hilo yrechaza recursión local
antes delock; no hay guardsduranteAPIs/esperas. 94Rust pasan.

Modo explícito --probe-window-audio-terminal enengine-shared-window-audio-001:
workerfuente417F20, CreateThread/eventosnativos,40callbacks deventana conhandler
**propioRust**, paradaestado2/ExitThread1 ycallbackposterior observa2. CPUprincipal
sin cambios yhandlescerrados. FuenteWndProc se mantiene verificada porregresión
separada3/3; no se afirma que estehandler de prueba sea eldel juego.

Falta conectarCreateThread desde418080 yvida/COM deaudio/streaming/errores/cierre.
La referencia inicial terminal por sísola no concedeS4. Las secciones siguientes
registran elestadohistórico antes de compartirMachine yrestaurarresidente.

# F3 — Contextos y sincronización experimental



Estado: evidencia parcial. S4 pendiente. No es reproducción de audio ni soporte

completo de hilos del juego. No modifica la decisión AOT de ADR-0003.



## Contratos comprobados



- `threads::Process` mantiene una sola memoria, heap e historial compartido.

  Cada contexto tiene registros, PC, flags, FPU, FS y pila/TEB propios.

- El bloqueo protege un bloque compilado o frontera de servicio; se libera antes

  de una espera host para que otro contexto pueda ejecutar y señalar.

- Eventos nativos propios conservan autoreset/manual, WaitAny/WaitAll, timeout,

  errores y cierre. Los handles guest son identidades, no punteros truncados.

- Wait mantiene referencias nativas duplicadas hasta retornar. Cerrar un handle

  fuente concurrentemente con una espera no tiene contrato de compatibilidad.

- CreateThread real arranca un callback Rust con contexto AOT; GetExitCodeThread,

  espera y cierre se verifican. Destino no traducido produce error visible.

- ExitThread del código fuente termina el contexto en el driver. No atraviesa

  frames Rust con un ExitThread nativo que omita destructores.



## Evidencia



58 pruebas Rust en `out/f3-init/final-tests-001.log`, incluidas las pruebas nuevas

de contexto compartido y eventos. Diez Python existentes también pasan.

`audio-thread-001` y `audio-thread-differential-001` contrastan el worker fuente

0x417F20 en el camino terminal: evento tercero → estado2 → ExitThread(1).

La fuente se ejecuta mediante AOT en hilo nativo y x86 aislado de referencia.

No se ejecuta el EXE original como proceso.



## Pendiente para S4



1. Conectar CreateThread/GetExitCodeThread/esperas al proceso del motor, sin perder

   callbacks, memoria, objetos y vida de los recursos del hilo principal.

2. Compartir archivos/COM necesarios para audio; el host experimental de hilo

   solo comparte eventos y rechaza servicios todavía ausentes.

3. Verificar ramas de streaming, errores y cierre del worker real, incluidos

   eventos de notificación DirectSound y recursos que permanecen en uso.

4. Evaluar la granularidad de ejecución: serializar por bloques no demuestra

   equivalencia de carreras o intercalado de instrucciones x86.



El experimento no concede avance automático: F3 conserva 12/15. No hay título,

reproducción de audio ni jugabilidad verificados.





## Revisión de integración — 2026-11-23



El motor gráfico continúa usando Session.machine como RefCell. Process.advance y

complete instalan el Context activo en la misma Machine y lo capturan al retornar;

no restauran por sí solos otro contexto principal. Sustituir solo el contenedor por

Mutex permitiría que un callback de ventana observara registros/stack del worker.

La integración debe instalar explícitamente el contexto propietario antes de cada

callback/avance y evitar mantener el bloqueo durante servicios/esperas nativas.



El host ya comparte archivos/configuración/eventos en sus experimentos, mientras

los registrosCOM del motor todavía son propios de Session. Deben definirse y probarse

vida/propiedad y uso por hilo de recursos de audio antes de conectarlos al worker.

Nada de esto está concedido por las pruebas nuevas de gráficos: S4 sigue pendiente.

