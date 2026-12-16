# Spec 013 · Hechizo `scourgify` (Mac Cleaner)

> Estado: archivada · aceptada por el usuario tras probarla en la app instalada · Tier: story · DoD: normal · Repo: PotterDeck
> Origen: petición directa del usuario: un hechizo que abra la interfaz de terminal de Mac Cleaner.

## Requisitos

- RF-1: `scourgify [args]` (muggle: `term clean [args]`) sustituye el proceso del hechizo por `mac-cleaner-ui` con los mismos argumentos, en el panel donde se escribe. La interfaz usa el panel hasta que se cierra; su código de salida es el del hechizo.
- RF-2: `mac-cleaner-ui` se busca en `PATH` y, si no, en `~/.local/bin`. SI no existe, ENTONCES falla con un mensaje que dice qué falta y dónde dejar el enlace.
- RF-3: `hechizos` lo muestra en el grimorio.

## Fuera de alcance

- Abrirlo en pestaña o división propia; instalar o actualizar Mac Cleaner; integración con la paleta.

## Aceptación

1. `scourgify` en un panel abre la interfaz de Mac Cleaner; al salir vuelve el prompt.
2. Sin `mac-cleaner-ui` instalado, muestra el aviso y el panel sigue vivo.
