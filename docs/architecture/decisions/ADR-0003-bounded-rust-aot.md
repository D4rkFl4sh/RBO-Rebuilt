# ADR-0003 — Generación AOT Rust incremental y servicios host tipados



- Estado: decisión técnica de implementación dentro de ADR-0002; experimental,

  revisable según pruebas, sin alterar los requisitos aprobados del usuario.

- Alcance: paso de viabilidad F2 a implementación de runtime F3, Windows x64.



## Decisión



Usar **generación Rust AOT por funciones/bloques identificados**, con estado guest32

explícito, memoria comprobada, operaciones numéricas verificables y wrappers host

tipados. No usar los runtimes sin cambios de Theseus/pcrecomp como implementación

fiel de todo RBO ni usar un fallback que ejecute o interprete código original.



La herramienta de producción continúa en Rust (inspector/iced-x86 y Cargo ya

existentes). Los scripts Python/Capstone son harnesses de investigación y generación

acotada; deberán portarse o integrarse de forma fijada antes de declarar el pipeline

final reproducible del producto. El código generado que se ejecuta en la prueba

actual es Rust compilado. No se exige que una herramienta experimental ya soporte

todos los opcodes para concederle cobertura que aún no tiene.



Mantener los principios comprobados en `rbo-x87-experiment` y `rbo-bridge-experiment`:

conversiones de 80 bits sin f64 intermedio, flags definidos explícitos, rechazo de

operaciones no soportadas, tablas guest→función compilada y guest→handle host completo.

Evaluar rustc_apfloat como base numérica software y extenderla solo con pruebas;

el soporte completo de FPU no se declara implementado por adoptar esa biblioteca.



Los imports se implementan como contratos por API y perfil, con marshaling explícito

de punteros/estructuras y reglas de retorno/limpieza. No llamar una función x64

como si su frame/struct/COM pointer tuviera layout x86. Los callbacks entran por

trampolines host y resuelven únicamente destinos AOT registrados.



## Evidencia que fundamenta la elección



| Ruta evaluada | Evidencia | Consecuencia |

|---|---|---|

| Theseus fijado | 6/10 casos enteros, diferencias AF; 1/6 casos x87 completos | Útil como referencia de arquitectura, runtime sin cambios no satisface contrato observado |

| pcrecomp fijado | 10/10 enteros, función real 361/361; 3/6 x87 y helper real 6/96 | Buen contraste independiente; double/control fijo no es base fiel sin cambios mayores |

| Rust propio acotado | Generación de helper real con 692/692 observaciones combinadas; memoria/flags/control comprobados | Elegir este camino incremental, con cobertura declarada y operaciones desconocidas como error |

| Servicios Windows propios | GetModuleHandleA real, callback vía ventana message-only, pila stdcall, handles y fallos visibles | Mecanismo suficiente para iniciar F3; aún no integra el callback de RBO ni todos los mensajes |



La comparación x87 descubrió un límite del oráculo: en 603 casos los bits de excepción

de Unicorn difieren de hardware. Se conserva el desacuerdo y se usa una segunda

referencia propia para esos bits, sin cambiar los resultados originales. Los 692

casos no significan 692 funciones ni cobertura de toda la CPU.



## Consecuencias y trabajo F3



1. Construir imagen de datos guest32 por perfil, segmentos/CRT/SEH y contexto de

   hilos; el arena de 1,3 MiB del experimento no es el mapa de memoria del juego.

2. Introducir representación intermedia/CFG con límites identificados y generación

   determinista de funciones/bloques Rust; resolver ramas/indirectas registradas.

3. Implementar el primer corte de inicio de STARTUP_TO_TITLE.md: imports precisos,

   callbacks de ciclo de vida y contratos de objetos; detenerse ante rutas ausentes.

4. Extender operaciones enteras y FPU (PC, RC, status/tags, instrucciones y casos

   especiales) mediante tests diferenciales y referencias independientes.

5. Resolver ticks/gates y servicios de archivos siguiendo el mapa; no forzar 60 Hz

   ni cambiar reglas o tratamiento de errores sin evidencia y criterio documentado. No se adoptó un decodificador IMG/FOB completo.

6. Conservar agrupación, nombres por dirección, comentarios y separación de derivados.



Los límites de código, performance del backend software, operaciones trascendentales,

reentradas y cantidad de wrappers siguen siendo riesgos. Si el primer corte revela

un impedimento, revisar este ADR con evidencia; no introducir un intérprete silencioso.

No cambia base/expansiones, idioma, fidelidad, distribución, launcher ni publicación.



Esto cierra la decisión de estrategia de F2; **no demuestra viabilidad ya verificada

de todo el juego**, arranque ni aceptación estable. Es el punto de partida técnico

para implementar F3 y comprobar progresivamente el mapa hasta título en F4.





## Extensión numérica acotada — 2026-11-23



El bloque fuente0x412EE0 requiere FMUL32/FSIN/FCOS/FPTAN. Se incorpora el crate

rbo-numeric-x87 como frontera unsafe aislada para esas operaciones fijas de

hardwarex86-64. No ejecuta bytes originales, no interpreta x86 y no cambia la

estrategiaAOT. Runtime conserva forbid(unsafe_code) y estado guest explícito.



Entrada/salida80bits sin f64 intermedio; FNSAVE/FRSTOR preservan entorno/stack

host y se comprueba con valores vivos. Solo excepciones enmascaradas, PCválido,

operandos finitos dentro del rango de la tabla; otros casos fallan antes de efectos.

La precisión trascendental es la del procesador host y no implica identidad con

todas las CPU históricas.12.960 valores+control/status coinciden con referencias

C compiladas x86/x64 en estehost. Unicorn coincide en tablas pero omite flag de

precisión; el comparador exige referenciaC para ese estado y conserva los fallos.

No se da por implementada una FPU completa ni la cadencia efectiva del juego.


## Contexto residente y cortes de worker — 2026-11-23

Process debe conservar laCPU residente mientras ejecuta un Context deworker.
Cadaadvance/complete guarda el residente, instala elworker, captura su resultado
yrestaura residente antes de liberarMutex, también ante error/pánico capturado.
Memoria,allocator,presupuesto yefectos deservicios siguen compartidos; no rollback.
Esto corrige el experimento dehilos. No integra por sísoloSession/RefCell con
Process ni garantiza carreras/intercalado x86; S4 requiere integración ypruebas.

## Memoria compartida entreSession yProcess — 2026-11-23

SharedMachine pasa a ser el propietario común (Arc/Mutex), conguardas propias.
Una adquisición desdeotro hilo espera a que termine elcorteCPU yse restaure el
residente; una adquisición recursiva desdeel mismo hilo se rechaza antes de
bloquear, mediante registro local alhilo. No se sostiene guardaduranteAPIs/esperas.
Session mantiene su propia vida/UI nativa ysu propiedad deobjetos; no se haceSend
suRc/RefCell deCOM. Process puede construirse desdeel mismopropietario. Extraer
Machine exige propiedad única, de modo que unworker activo no quede huérfano.

Esto conecta elpropietario deCPU/memoria, no los registrosCOM deaudio ni eldriver
deCreateThread delmotor. Debe validarse regresión decallbacks antes de ejecutar
unworker dentro deSession; estados compartidos ysu granularidad siguen acotados.

## Controlx87 deentradaWin32 delworker — 2026-11-23

Referencia sinCRTstartup (entrypropio/WinAPI) mideCreateThread enx86/x64 con12
controlesPC/RC delpadre. Elhijo siempre iniciaCW027F (PC53/nearest),MXCSR1F80;
no heredaCWpadre ni usaFNINIT037F. Se repite cargandoDLLsSystem32 DSOUND/DDRAW/
DINPUT8/IMM32 conigualresultado. Process.create_context proyectaCW027F para el
hijo, manteniendoCPUresidente ydatos compartidos. ElmodeloSSE no se amplía por
medirMXCSR; no se ejecutó elentorno deDLLs originales deljuego.


## I4: composición de servicios en una misma sesión nativa

Prueba explícita posterior al corte439D10, sin iniciar el bucle del juego: se
conservan ventana/dispositivos y se ejecutan constructor/Play/refill/Stop fuente
con actor PCM propio. Callbacks WM_NULL usan el WndProc fuente y la misma VM.
Archivo de diagnóstico sólo lectura en namespace F5000001, separado de original
F1000001 y configuración F3000001; nunca sustituye sus registros ni redirige
OpenRead ordinario. Se comparte con el worker sólo al activar esta prueba.
La región propia72000000/4096bytes se identifica como fixture; stacks/TEB y
Lock temporales deben retirarse. Esto comprueba coexistencia y cleanup, no
audio del juego, reproducción visual, medición perceptual o todos los imports.


## F4 — 2026-11-24: capacidad de memoria del intro

La carga de fuentes más imágenes de escena8 excede el límite experimental8MiB.
Se amplía a32MiB el arena30000000..32000000, sin cambiar base, orden de
allocaciones, comprobación de spans liberados ni contenido fuente. El oráculo
de ventana usa el mismo límite. No hay coincidencia con regiones PE/stack/COM
ni shadows7B/7C. Los builds históricos retienen su presupuesto previo.
No se declara allocator completo: sigue bump limitado y no recicla spans;
antes de juego completo debe revisarse uso/reutilización y fallo de memoria.


## F4 — consultas del escritorio durante el arranque visual

El marshaler conserva únicamente identidades no mapeadas para cargas de
mensajes cuyo tramo fuente sólo reenvía a DefWindowProc. NativeFrame mantiene
los parámetros nativos y el servicio exige que los argumentos guest sean los
del callback activo antes de llamar a Windows. Nunca se trunca ni se copia un
puntero host para exponerlo al código traducido. Un intento de leer la identidad
no mapeada falla. No se interpreta el significado de estas cargas.

Para DIRECTINPUT_NOTIFICATION_MSGSTRING se observaron tags1/2 conlNULL. Para
UiaServerConnection_HookMessage se observaron ambas formas de notificación y
se conservan las dos cargas opacas, identificando el nombre mediante registro
de mensajes, no porID numérico fijo. CB_GETCOMBOBOXINFO164/w0/lnoNULL conserva
COMBOBOXINFO nativa sólo en el frame de forwarding. Estos mensajes alcanzan
el default de46DD70/438D70 sin lectura de carga, verificado en fuente identificada.
Otros mensajes noNULL sin esquema siguen rechazados. No equivale a marshalling
general de estructuras ni a soporte de controles guest oproveedoresUIA.

WM_GETTITLEBARINFOEX33F sigue el mismo contrato de forwarding que164; la tabla
fuente33F apunta46DDA5. WM_GETTEXT conserva capacidad32 ybuffer nativo opaco.
Hit-test84/w0 yNCmouseA0..A9/AB..AD transportan escalares de32bits exactos,
sin reinterpretar coordenadas comoHWND. Referencia de33F:
https://learn.microsoft.com/en-us/windows/win32/menurc/wm-gettitlebarinfoex
