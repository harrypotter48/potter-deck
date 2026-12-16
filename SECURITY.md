# Seguridad

Si encuentras una vulnerabilidad, **no abras un issue público**. Usa los avisos privados de GitHub: pestaña **Security → Report a vulnerability** de este repositorio.

Incluye qué ocurre, cómo reproducirlo y el commit (`git rev-parse HEAD`) o la versión publicada. Es un proyecto personal: se responde en cuanto se puede y no hay plazos garantizados.

## Qué importa especialmente

- El socket Unix privado de los hechizos (permisos del directorio y quién puede escribir).
- La descarga de Fresh (versión fijada y SHA-256) y, cuando exista, la actualización de PotterDeck.
- Lo que un programa de la terminal puede provocar con secuencias de escape (portapapeles, enlaces OSC 8, notificaciones).

## Versiones

Solo se da soporte a la última versión publicada.
