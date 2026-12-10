# Registro de documentos revisados

Fecha: 2026-11-16. Rutas relativas a la carpeta de referencia del usuario.

64 fuentes: 51 documentos/datasets y 13 logs. Todos leídos localmente; los volcados extensos se analizaron por estructura y puntos relevantes, no se verificó cada función. El CSV se procesó completo. Véase RECOMP_DOCUMENT_REVIEW.md para método, hallazgos y límites.

| Fuente | Bytes | Evaluación |
|---|---:|---|
| `Analisis/01_inventario.md` | 25202 | Inventario de otra instalación; hashes parcialmente coincidentes, cifras no aplicables globalmente a OG. |
| `Analisis/02_dependencias.md` | 32058 | Imports de cinco binarios; separar Ex3 histórico modificado, Ex3 japonés y Ex3 OG. |
| `Analisis/03_datos.md` | 30909 | Cabeceras, muestras y heurísticas; evidencia orientativa, no especificación de todos los formatos. |
| `Analisis/03b_pac_nombres.txt` | 0 | Archivo vacío; no proporciona un directorio PAC. |
| `Analisis/03b_pac_toc.md` | 9566 | Hipótesis XOR fijo sin tabla válida; superada por el índice variable posterior. |
| `Analisis/03c_pac_coincidencias.txt` | 288617 | Listado completo procesado por estructura; nombres candidatos, falsos positivos y referencias internas, no índice. |
| `Analisis/03c_pac_escaneo.md` | 18586 | Escaneo de cadenas; conserva evidencia exploratoria pero no determina entradas PAC. |
| `Analisis/04a_acceso_archivos.md` | 15429 | Resumen histórico; recuentos contrastados con el CSV completo. |
| `Analisis/06_ghidra_paso4-6_deepseek.md` | 7528 | Identifica binario japonés por hash; métricas estáticas no garantizan facilidad de reconstrucción. |
| `Analisis/07_formato_pac_deepseek.md` | 6427 | Índice reproducido en 12 PAC actuales; flag=0 y lecturas parciales pendientes. |
| `Analisis/08_formato_dat_deepseek.md` | 5781 | Error crítico: offsets y longitudes confundidos con secciones; revisar semántica y tamaños. |
| `Analisis/09_patrones_dat_deepseek.md` | 4356 | Tabla incompleta y límite DAT erróneo; 1000 posiciones, unidades de 0x5C; semántica pendiente. |
| `Analisis/DOCUMENTACION_deepseek.md` | 10969 | Consolidación histórica que propaga errores DAT y decisiones ya reemplazadas. |
| `Analisis/Ghidra_RBO_Ex3_deepseek/script_deepseek.log` | 192 | Una entrada de generación del conteo de llamadas; no prueba de juego. |
| `Analisis/Procmon.CSV` | 30996672 | 168340 eventos procesados íntegramente; dos sesiones históricas, contiene entorno privado. |
| `Analisis/RBO_Ex3_launch_flow.txt` | 88159 | Arranque y salida normal con valor 1; funciones repetidas por referencias, no ensayos nuevos. |
| `Analisis/RBO_Ex3_startup_xrefs.txt` | 149830 | Instalación/cliente/rutas; nombre del EXE insuficiente sin hash en la cabecera del volcado. |
| `Analisis/RBO_Roadmap.md` | 8663 | Recompilación estática y alcance antiguo; no sustituye el contexto maestro de RBO Native. |
| `Analisis/ghidra_capa_archivos_deepseek.log` | 4767 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_capa_archivos_deepseek.txt` | 8124 | Mapa de seis envoltorios; guía de navegación, sin garantía de cobertura de E/S de todas las bibliotecas. |
| `Analisis/ghidra_chara_deepseek.log` | 4757 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_dat_deepseek.log` | 4838 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_dat_firmas_deepseek.txt` | 73 | Búsqueda de inmediatos sin coincidencias; no prueba ausencia de validación. |
| `Analisis/ghidra_dat_marca_deepseek.txt` | 73 | Búsqueda de marca sin coincidencias; no prueba ausencia de validación. |
| `Analisis/ghidra_datmarca_deepseek.log` | 4862 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_datparser2_deepseek.log` | 4782 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_datparser_deepseek.log` | 4777 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_decompilado_chara_deepseek.txt` | 5200 | Cadena DAT/FOB y llamadas de comandos; salida decompilada, no código propio reutilizable. |
| `Analisis/ghidra_decompilado_dat_deepseek.txt` | 101 | Cabecera solamente; cero funciones, no implementación DAT. |
| `Analisis/ghidra_decompilado_datmarca_deepseek.txt` | 101 | Cabecera solamente; cero funciones, no implementación DAT. |
| `Analisis/ghidra_decompilado_datparser2_deepseek.txt` | 8980 | Evidencia de 1000 posiciones y división por 0x5C; tipos y pila sin recuperar completamente. |
| `Analisis/ghidra_decompilado_datparser_deepseek.txt` | 3210 | Selección/carga de datos; distinción entre código de retorno y semántica pendiente. |
| `Analisis/ghidra_decompilado_loader_deepseek.txt` | 4001 | Carga y comandos set_command_check_data/CharaSeLoad; no especificación de máquina FOB completa. |
| `Analisis/ghidra_decompilado_nucleo_deepseek.txt` | 54137 | Índice PAC y capa de lectura; contrastados puntos centrales, no auditoría de todas las funciones. |
| `Analisis/ghidra_decompilado_pac2_deepseek.txt` | 8614 | Registro de archivos, rutas y auxiliares; abrir archivos no determina toda su precedencia. |
| `Analisis/ghidra_decompilado_pac_deepseek.txt` | 17942 | Candidatos de carga gráfica/scripts; no todos son funciones del formato PAC. |
| `Analisis/ghidra_headless_deepseek.log` | 18540 | Registra importación de EXE histórico de backups y análisis; identidad vinculada al informe 06. |
| `Analisis/ghidra_inmediatos_3d_deepseek.txt` | 1729 | 24 coincidencias diversas; ADD 0x3D en lector PAC es la pista relevante. |
| `Analisis/ghidra_llamadas_directx_deepseek.txt` | 8735 | Conteos de sitios de llamadas/imports, no frecuencias temporales ni cobertura COM completa. |
| `Analisis/ghidra_loader_deepseek.log` | 4762 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_nucleo_deepseek.log` | 4869 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_pac2_deepseek.log` | 4753 | Registro auxiliar de ejecución de scripts; éxito de guardado no demuestra éxito de cada script. |
| `Analisis/ghidra_pac_cadenas_deepseek.txt` | 16169 | Rutas y referencias para navegación; no prueba uso de cada ruta ni orden total de carga. |
| `Analisis/ghidra_pac_deepseek.log` | 18769 | Incluye dos intentos fallidos de compilación y ejecución posterior del script; conservar la secuencia. |
| `Analisis/ghidra_xor3d_deepseek.txt` | 71 | Cero XOR inmediatos; transformación PAC usa cálculo previo de clave. |
| `Assets_Documentation.md` | 6111 | Catálogo útil para orientación; conteos erróneos y compresión no demostrada. |
| `GAME_ASSETS.md` | 1335 | Resumen del catálogo; repite conteos no coincidentes con inventario actual. |
| `GameCopy/DATA/_NOTICE.TXT` | 3394 | Información Ex3 traducida; material de terceros separado del código MIT. |
| `GameCopy/DATA/etc/_dammy_etc.txt` | 258 | Explica marcadores de conversión Ex2 a Ex3; no tratarlos como basura a borrar. |
| `GameCopy/RBO.txt` | 9400 | Consejos/controles chinos; GB18030, build no fijado y afirmaciones secundarias. |
| `GameCopy/RBO_ex1.txt` | 9460 | Consejos chinos de expansión y controles; GB18030, versión no demostrada. |
| `GameCopy/Translation Patch Readme.txt` | 1975 | Parche inglés v9, exclusivo Ex3, restricciones del autor; no reutilizar traducción como MIT. |
| `GameCopy/launcher.log` | 801 | Dos sesiones con wrapper de tres y nueve segundos; retorno 1 no diagnostica la causa. |
| `GameCopy/manual/index.htm` | 309 | Contenedor HTML de marcos; remite al contenido y navegación. |
| `GameCopy/manual/main.htm` | 56472 | Manual primario: controles/progresión/replays, 60 dibujo y 120 cálculo; parte de comandos está en imágenes. |
| `GameCopy/manual/sub.htm` | 2053 | Índice del manual y atribuciones; no especificación de formatos. |
| `GameCopy/manual_ex1/index.htm` | 5624 | Dependencia de base, balance/conversión y pérdida de replays; diferencias de edición relevantes. |
| `GameCopy/manual_ex2/index.htm` | 6143 | Requiere base y Ex1; actualización secuencial y mapa añadido. |
| `GameCopy/manual_ex3/index.htm` | 5713 | Requiere base y Ex1/Ex2; Amatsu y tamaños de pantalla; dependencia de ediciones previas. |
| `Launcher/CHANGELOG.md` | 1682 | Historial 0.1.0–0.2.0; funcionalidades del lanzador y aclaración del cap de presentación. |
| `Launcher/README.md` | 5207 | Uso, perfiles y límites del lanzador; README atrasado frente a notas finales. |
| `RAGNAROK_BATTLE_OFFLINE_GUIDE.pdf` | 685039 | 14 páginas: clases, comandos, requisitos y desbloqueos; casos de prueba candidatos, sin fórmulas verificadas. |
| `README.md` | 1686 | Presenta lanzador, no motor nativo; estado resumido anterior a las últimas pruebas. |
| `TECHNICAL_NOTES.md` | 15385 | Cronología más completa: éxito directo sin wrapper e interacción problemática con dgVoodoo2. |

Material auxiliar adicional inspeccionado: los dos scripts `Analisis/pac_dir_deepseek.py` y `Analisis/dat_sec2_deepseek.py`, sin ejecutarlos. No se auditó todo el código PowerShell/Java/C# de la carpeta. Proyectos Ghidra, PML, ejecutables y assets binarios no forman parte de los 64 documentos.
