# Contexto de Ludux (actualizado 30 de diciembre de 2026)

- Plan: `PLAN.md`. Resultados: `pruebas/modulo0/RESULTADO.md`.
- Estado: módulo 0 en curso; 0b empezado (una lista creada desde el PC aparece en el iPhone). Lectura de listas, secciones, subtareas y repeticiones.
- Falta: revisar al día siguiente, orden de columnas, listas compartidas, cambios sin conexión y sesión caducada.
- Candado: las pruebas de escritura solo usan las listas «Prueba Ludux» y «Prueba Ludux PC». La ventana lo aplica (`ludux/src/ui/write.rs`) salvo que exista `~/.local/share/ludux/sin-candado`.
- Módulo 1 (`ludux-core`, en `main`): base SQLite, cola, listas inteligentes y unión de conflictos, con 7 pruebas (`cargo test`). Falta: etiquetas, subtareas y repeticiones en la API, guardar y resolver conflictos, escritor único por D-Bus y límites de recursos.
- Módulos 2 y 3 (en `main`): ventana con listas inteligentes, vista de lista y tablero. Colores reales e iconos propios según el emblema de iCloud (`assets/iconos`). Botón para traer iCloud (`scripts/actualizar.sh`, depende de `pruebas/`). Crear y editar escriben directo en iCloud, sin pasar por la cola de `ludux-core`. Falta arrastrar, y la lista inteligente Marcados.
- Los iconos aproximan los de iOS; falta compararlos con el iPhone.
- Si cambia `exportar.rs`, recompilar con `CARGO_TARGET_DIR` apuntando a `pruebas/terceros/icloud-cli/target`.
- Para compilar la ventana: `sudo apt install libgtk-4-dev libadwaita-1-dev`.
- `pruebas/terceros/` no se versiona. Para rehacerlo: clonar icloud-cli en b8a6762 y aplicar `pruebas/modulo0/icloud-cli.patch`.
- Git: todo push de commits nuevos va con su PR. Remoto público: no subir datos personales ni nombres de listas.
