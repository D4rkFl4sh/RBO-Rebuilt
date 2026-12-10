# F4 — Contrato preliminar de subida de texturas

Análisis del ejecutable base identificado, 2026-11-23. Nombres descriptivos,
no símbolos originales. Estado inicial conservado abajo; avances verificados se detallan en
F4_CHECKPOINT.md. Lock/Unlock de texturas, conversión y dibujo UV de comando3
están implementados en su alcance; Present/título y otros comandos pendientes.

## Recorrido observado

46AF90 carga UV_TEST.IMG mediante423FD0/423EA0. El corte probado46AFDD
retiene formato2,256×256 y262144 bytes leídos del CG.PAC del usuario.
40E290 crea la superficie de textura; está seleccionada desde F3, donde sólo
se verificaron texturas temporales de conversión y descripción/liberación.
No atribuir a aquella prueba una subida de imágenes del juego.

En46B02F se llama412710 para copiar/convertir píxeles. Su entrada llama4141B0
para bloquear la superficie y obtener descriptor/puntero. La copia elige ramas
de16/32 bits del descriptor, recorre filas con pitch y llama412610 para leer
componentes del formato fuente. La salida llama414240 para desbloquear.
414590 prepara tablas de conversión de canales en la rama16 bits.

## ABI fuente observado

- 4141B0 borra31 DWORD del descriptor y fija dwSize=124 antes de Lock.
- Lock: slot25 de IDirectDrawSurface7; argumentos object,RECT=NULL,
  descriptor32,flags=0x4800,event=NULL; limpieza stdcall20.
- En éxito lee lpSurface en offset36 del descriptor32. El consumidor usa pitch,
  profundidad y máscaras del descriptor. Un puntero de64 bits no cabe allí.
- Unlock: slot32; argumentos object,RECT=NULL; limpieza stdcall8.
- La fuente reintenta varios errores; distingue887601C2 en Lock/Unlock y
  88760248 en Unlock. No reemplazar sus errores por éxitos simulados ni asumir
  que el camino de reintento termina sin medirlo.

El SDK local ddraw.h identifica0x4800 como DDLOCK_NOSYSLOCK|DDLOCK_DONOTWAIT.
No contiene DDLOCK_WRITEONLY,DDLOCK_DISCARDCONTENTS ni DDLOCK_WAIT.
d3d9types.h conserva los valores0x800/0x4000, pero eso no prueba que cualquier
recurso D3D9 admita los mismos flags o devuelva HRESULT equivalentes.

## Trabajo necesario

El contrato inicial exigía los siguientes pasos. Ver checkpoint para evidencia
actual de Lock/Unlock, pitch, readback y calibración; no extender ese alcance
a subrectángulos, escritura de targets o comandos no implementados:

1. Medir con fixture propio SDK i686/x64 el LockRect/UnlockRect real de los
   formatos ya soportados y flags observados. Validar pitch y readback de
   patrones propios; documentar diferencias de API en el adaptador revisado.
2. Añadir servicio tipado y memoria guest32 temporal comprobada. Nunca truncar
   lpSurface nativo. Definir límites, propiedad, duplicación de Lock, rechazo de
   spans inválidos y liberación al cerrar, fallar o destruir la textura.
3. No sobrescribir ni eliminar padding de filas por suponer pitch=ancho×bpp.
   Preservar contenido y flags según el contrato realmente implementado.
4. Contrastar412610/412710 y conversiones contra referencia antes de usar sus
   resultados para juzgar colores/transparencias. Verificar limpieza nativa.
5. Recorrer la prueba UV completa antes del título:46AF90 también prepara una
   superficie640×480 y ejecuta un ajuste limitado a600 iteraciones. Leer la
   imagen no equivale a completar esa función ni a presentar un frame.

Los mapas completos derivados permanecen sólo en out/f4-startup. Las pruebas
manuales del usuario siguen pendientes de una secuencia visual real.
