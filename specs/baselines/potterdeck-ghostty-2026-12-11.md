# Comparación de memoria · 11 de diciembre de 2026

Apple M4 Pro con 24 GiB y macOS 27.0.1. PotterDeck 0.1.0 compilado en release, Ghostty 1.4.0 y el mismo binario de Fresh 0.5.11 en ambos.

La prueba recreó la distribución 2 × 2 de `mbv2` en instancias nuevas. Cada `zsh` imprimió las mismas 1.000 líneas y Fresh abrió el mismo proyecto temporal de 48 archivos. Los paneles de PotterDeck fueron de 16 × 59 celdas. Los de Ghostty tuvieron 15 filas y 58–59 columnas. Fresh se midió a 32 × 120 en ambos. La muestra de 580 MiB del día anterior corresponde a una sesión de Ghostty con más de tres días abierta.

Huella física por proceso registrada en MiB con `proc_pid_rusage`. Tres ejecuciones por emulador y cinco muestras por estado. Cada valor es la mediana de las medianas por ejecución. El total suma el emulador, los cuatro `zsh` y Fresh cuando está abierto.

| Estado | PotterDeck solo | Ghostty solo | PotterDeck total | Ghostty total |
|---|---:|---:|---:|---:|
| Cuatro splits antes de Fresh | 45,3 | 235,1 | 54,7 | 244,4 |
| Cuatro shells y Fresh abierto | 55,7 | 254,2 | 119,2 | 317,6 |
| Cuatro splits tras cerrar Fresh | 58,6 | 235,3 | 68,0 | 244,6 |

Fresh utilizó 53,9 MiB bajo PotterDeck y 53,5 MiB bajo Ghostty. Se cerró con `SIGTERM` en ambas pruebas. El muestreo posterior empezó unos 2 s después de su salida y se comprobaron los cuatro PID de shell y tamaños originales. El recorrido usa repos y configuración de shell temporales, sin carga de servidores del proyecto.
