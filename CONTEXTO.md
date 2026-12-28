# Contexto de Ludux (actualizado 24 de diciembre de 2026)

- Plan: `PLAN.md`. Resultados: `pruebas/modulo0/RESULTADO.md`.
- Estado: módulo 0 en curso; 0b empezado (una lista creada desde el PC aparece en el iPhone). Lectura de listas, secciones, subtareas y repeticiones.
- Falta: revisar al día siguiente, orden de columnas, listas compartidas, cambios sin conexión y sesión caducada.
- Candado: las pruebas de escritura solo usan las listas «Prueba Ludux» y «Prueba Ludux PC».
- Módulo 1 (`ludux-core`, rama `feat/modulo1-nucleo`): base SQLite, cola, listas inteligentes y unión de conflictos, con 7 pruebas (`cargo test`). Falta: etiquetas, subtareas y repeticiones en la API, guardar y resolver conflictos, escritor único por D-Bus y límites de recursos.
- Módulos 2 y 3 (rama `feat/modulo2-vista`): ventana de solo lectura con listas inteligentes, vista de lista y tablero; botón para traer iCloud (`scripts/actualizar.sh`, depende de `pruebas/`). Ventana: 72 MB de PSS medidos el 28 de diciembre. Falta crear, editar y arrastrar.
- Para compilar la ventana: `sudo apt install libgtk-4-dev libadwaita-1-dev`.
- `pruebas/terceros/` no se versiona. Para rehacerlo: clonar icloud-cli en b8a6762 y aplicar `pruebas/modulo0/icloud-cli.patch`.
- Git: todo push de commits nuevos va con su PR. Remoto público: no subir datos personales ni nombres de listas.
