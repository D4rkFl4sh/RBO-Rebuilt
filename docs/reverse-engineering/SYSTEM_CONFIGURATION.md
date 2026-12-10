# Lectores iniciales del motor — alcance comprobado

Fuente identificada por SHA-256 en los manifiestos locales; no contiene cuerpos
derivados del juego. Los nombres siguientes son etiquetas de análisis propias.

| Grupo | Dirección | Entradas y efectos observados | Certeza y límite |
|---|---|---|---|
| SystemData | 0x4318B0 | Lee `.\Data\SaveData\SystemData.sav`; actualiza doce palabras en 0xAE2ED8 y estado auxiliar | Lectura/defaults/transformación contrastados; significado de los campos pendiente |
| Defaults de SystemData | 0x431880 | Inicializa las doce palabras a `0,1,2,0,0,0,0,0,0,0,0,0` | Comprobado incluso con estado previo envenenado |
| Transformación | 0x460190 / 0x45F5D0 | Búfer, longitud y estado entero; transforma datos y comprueba suma | Contrastado con instrucciones x86; no equivale a soporte de guardados del juego |
| Defaults de configuración | 0x402E30 | Escribe dieciocho palabras en 0x4940B0 | Defaults verificados; semántica de opciones no establecida |
| Lector de configuración | 0x402EB0 | Lee `.\Data\SaveData\SystemConfig.cnf`; copia dieciocho palabras solo con cabecera/lectura válidas | Probado con ausencia, corrupción, truncado y bytes sobrantes |
| Aplicación inicial | 0x403230 / 0x40D6A0 / 0x40D6B0 | Lee la última palabra y la copia a 0xA334CC/0xA334D0 | No asignar nombre de opción sin trazar consumidores |
| Parámetro de cadencia | 0x4031F0 / 0x4325C0 | Lee palabra de índice 14; conserva cero; `-1` selecciona 60 | No demuestra la cadencia efectiva de simulación/render |

SystemData exige 60 bytes, cabecera cero, datos transformados y checksum válido.
Las fixtures se construyen con palabras propias; el oráculo x86 aislado genera
su codificación. Un rechazo conserva el comportamiento observado, incluido el
estado auxiliar que pueda haber cambiado antes de rechazar el archivo.

SystemConfig contiene cabecera DWORD `2` y 72 bytes de palabras. El lector acepta
bytes sobrantes. Sus defaults son `1,1,0,0,16,16,16,16,16,16,2,2,1,0,60,0,0,0`.
No se corrigen rangos ni se normalizan valores al cargar. No se escribe ninguno
de estos archivos; todavía no se ha implementado persistencia.

La asignación/liberación del búfer temporal cruza una frontera propia acotada.
La referencia aplica el mismo contrato: estas pruebas no validan el allocator
CRT original, reutilización ni accesos después de liberar. Dichos accesos y las
liberaciones inválidas fallan explícitamente.

Evidencia local ignorada: `system-differential-001` (24/24),
`config-differential-002` (18/18), `config-combined-differential-001` (3/3),
bajo `out/f3-init`. Las respuestas Windows registradas se reproducen en x86;
la comparación prueba efectos AOT, no paridad independiente del sistema operativo.

## Siguiente frontera: contexto IME y handler

Después de 0x439BCE se copia el token de ventana a 0xD7CC60. Este campo es
precisamente objeto 0xD7CBE8 + 0x78, consultado por 0x46C770: la rama no debe
omitirse suponiendo que sigue en cero. El camino llama los thunks siguientes:

| Thunk | Import observado | Contrato implementado para el corte |
|---|---|---|
| 0x46FDD8 | ImmGetContext | Token HIMC de ancho host completo, asociado a ventana/hilo; conservar NULL |
| 0x46FDD2 | ImmSetOpenStatus | Cierre de IME y retorno BOOL sin simular éxito |
| 0x46FDCC | ImmAssociateContext | Desasociación con NULL, preservar contexto anterior |
| 0x46FDC6 | ImmGetDefaultIMEWnd | HWND auxiliar prestado; distinguir de ventana propia |
| 0x46FDDE | ImmReleaseContext | Balance con cada adquisición y limpieza de errores |

Microsoft requiere balancear adquisiciones con
[ImmReleaseContext](https://learn.microsoft.com/en-us/windows/win32/api/imm/nf-imm-immreleasecontext).
Implementar estas llamadas exige preservar identidad y vida de handles, permitir
reentrada sin préstamos vivos y limpiar solamente cambios/recursos de la sesión
de prueba. No constituye soporte de texto japonés ni valida el idioma original.

Luego 0x46DD60 registra 0x438D70 en 0x26AB018. Antes de bombear nuevos mensajes con
ese destino se deben traducir y verificar sus caminos y callbacks. La frontera IME observada ya está implementada y contrastada. El registro se
alcanza hasta 0x439BF8; el handler se ha contrastado solo en caminos seleccionados
(72 casos y seis mensajes nativos), con fallos explícitos en otros destinos.
No se permite extrapolar esta cobertura a todos los mensajes del motor.

La siguiente frontera es icono 101 del módulo original y WM_SETICON: los recursos
PE todavía no están reconstruidos en el módulo nativo. Se conserva un error
explícito para recursos de ese módulo pendientes de reconstrucción local.
