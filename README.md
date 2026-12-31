# Ludux

<img src="assets/io.github.marianc.Ludux.png" width="128" alt="Icono de Ludux">

Recordatorios con tableros para Debian 13.

## Estado
- Ventana GTK 4 / libadwaita: listas inteligentes, vista de lista y de tablero, tema claro u oscuro.
- Trae recordatorios, secciones y subtareas de iCloud .
- Crea y edita recordatorios desde la ventana. Un candado limita la escritura a las listas «Prueba Ludux» y «Prueba Ludux PC»; se quita creando el archivo `~/.local/share/ludux/sin-candado`.

La sincronización usa una vía no oficial que Apple puede cambiar. Ver [PLAN.md](PLAN.md) y [CONTEXTO.md](CONTEXTO.md).

## Compilar

    sudo apt install libgtk-4-dev libadwaita-1-dev
    cargo build --release -p ludux
    cargo test

Para sincronizar hacen falta además las herramientas de `pruebas/` (ver `pruebas/modulo0/RESULTADO.md`).
