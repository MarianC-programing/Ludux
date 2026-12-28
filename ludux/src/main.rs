//! Ventana de Ludux. Por ahora solo muestra: no cambia nada en iCloud.
mod import;
mod ui;

use adw::prelude::*;
use ludux_core::Store;
use std::path::PathBuf;

fn data_dir() -> PathBuf {
    gtk::glib::user_data_dir().join("ludux")
}

fn open() -> Result<Store, Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(Store::open(&dir.join("ludux.db"))?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, reminders, lists, sections] = args.as_slice() {
        if flag == "--importar" {
            open()?.import(&import::snapshot(reminders, lists, sections)?)?;
            println!("importado");
            return Ok(());
        }
    }
    let app = adw::Application::builder()
        .application_id("io.github.marianc.Ludux")
        .build();
    app.connect_activate(ui::window);
    app.run_with_args::<&str>(&[]);
    Ok(())
}
