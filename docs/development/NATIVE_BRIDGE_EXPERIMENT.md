# F2 — Puente guest32 ↔ Windows x64

Resultado: prueba técnica correcta en Windows x64, sin archivos del juego ni ventana
visible. Evidencia propia: NATIVE_BRIDGE_RESULTS.json; crate privado
`rbo-bridge-experiment`, ejemplo `native_bridge`. No es arranque de RBO.

## Contratos comprobados

- Import GetModuleHandleA(NULL): argumento y retorno en frame guest32, llamada a
  Windows real, retorno en token de 32 bits y limpieza stdcall de cuatro bytes.
  Es el contrato de módulo nulo observado en el primer camino de arranque base;
  nombres de módulos no nulos se rechazan en esta prueba.
- Tabla de handles por tipo: conserva el puntero nativo completo como usize y
  expone un token guest32, sin truncar ni reinterpretar el token como puntero.
  Tipos incorrectos y tokens retirados se rechazan. Test separado con usize::MAX-16.
- Registro de callbacks: direcciones guest se resuelven a funciones Rust compiladas.
  No se interpretan bytes x86 ni se ejecuta una dirección no registrada.
- Windows invoca un WNDPROC extern system de x64 en una ventana message-only propia;
  sus mensajes de prueba se convierten a cuatro argumentos guest32 y se despachan
  a procedimientos sintéticos con la forma RET 16 observada en el callback de RBO.
- El puente comprueba retorno, limpieza de pila y registros no volátiles; restaura
  registros/flags/PC del llamador interrumpido y conserva efectos en memoria guest.
  Suma 1234+5678 retorna 6912 y otro callback retorna -5, con extensión de signo.
- Imports/destinos desconocidos fallan con diagnóstico; argumento nativo mayor que
  u32 se rechaza. Ningún error se convierte en un salto a código original.
- La ventana se destruye y la clase se desregistra con resultado comprobado.
  Errores/panics del callback se capturan antes de atravesar FFI; el runner los evalúa.

## Límites que no deben confundirse con compatibilidad

Los procedimientos 0x401000/0x401010 son sintéticos propios, **no traducciones del
WNDPROC de RBO**. El mecanismo tiene la forma ABI necesaria; los mensajes normales
de creación/destrucción se manejan con DefWindowProcA y no pasan por un guest RBO.
Se prueban mensajes propios WM_APP, no todos los structs/punteros de Windows.

RegisterClassA/CreateWindowExA del ejemplo usan estructuras x64 propias. F3 todavía
debe implementar conversión de WNDCLASS guest32, mensajes con punteros, mensajes
de ciclo de vida, reentradas con imports desde guest, COM/vtables y errores por API.
El import de prueba cubre GetModuleHandleA(NULL), no un loader universal de DLLs.
Una HWND de prueba no cuenta como título visible ni suma puntos F4.

El núcleo del puente prohíbe unsafe. El ejemplo limita unsafe a llamadas tipadas
de windows-sys con argumentos propios y callback de vida controlada; cada bloque
documenta su precondición. No se adoptan punteros arbitrarios del juego como memoria
del host. Código no admitido, stack roto o excepción no resuelta detienen la prueba.

## Reproducción y fuentes primarias

```powershell
.\scripts\dev.ps1 bridge
.\scripts\dev.ps1 test
```

Windows-sys 0.61.2 y windows-link 0.2.1 están fijados en Cargo.lock; licencias
MIT/Apache retenidas, caché en tools/rbo-native/rust/cargo. Solo es una dependencia
experimental del ejemplo; no incorpora gráficos/audio ni datos del juego.

Documentación primaria consultada: [CreateWindowExA en windows-sys](https://docs.rs/windows-sys/0.61.2/windows_sys/Win32/UI/WindowsAndMessaging/fn.CreateWindowExA.html),
[SendMessageA](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessagea)
y [ventanas message-only](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#message-only-windows).
La lectura describe el contrato de Windows; los resultados citados son ejecuciones
propias, no afirmaciones derivadas únicamente de documentación.
