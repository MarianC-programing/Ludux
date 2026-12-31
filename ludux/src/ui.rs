//! Barra lateral, vista de lista y vista de tablero.
use adw::prelude::*;
use gtk::{gio, glib};
use ludux_core::view::Item;
use ludux_core::Store;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Today,
    Scheduled,
    All,
    Completed,
    List(i64),
}

mod detail;
mod write;

struct Ui {
    panel: adw::OverlaySplitView,
    store: RefCell<Store>,
    page: Cell<Page>,
    sidebar: gtk::Box,
    content: gtk::ScrolledWindow,
    title: adw::WindowTitle,
    board: gtk::ToggleButton,
    css: gtk::CssProvider,
    new: gtk::Entry,
    refresh: gtk::Button,
}

const PURPLE: &str = "7c5cd6";

/// Color de la lista como «rrggbb»; solo hexadecimal, porque acaba en CSS.
fn hex(color: Option<&str>) -> String {
    color
        .and_then(|c| c.strip_prefix('#'))
        .filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or(PURPLE)
        .to_ascii_lowercase()
}

/// Icono propio segun la familia del emblema de iCloud.
fn emblem_icon(emblem: Option<&str>) -> &'static str {
    let family = emblem
        .unwrap_or_default()
        .trim_end_matches(char::is_numeric);
    match family {
        "nature" => "ludux-hoja-symbolic",
        "location" => "ludux-pin-symbolic",
        "bookmarks" => "ludux-marcador-symbolic",
        "work" => "ludux-maletin-symbolic",
        "education" => "ludux-gorro-symbolic",
        _ => "view-list-bullet-symbolic",
    }
}

fn due_text(i: &Item) -> Option<String> {
    if let Some(d) = &i.due_date {
        return Some(d.clone());
    }
    let at = glib::DateTime::from_unix_local(i.due_utc?).ok()?;
    at.format("%d/%m/%Y %H:%M").ok().map(Into::into)
}

/// Tarjeta o fila de un recordatorio.
fn row(i: &Item, color: &str) -> gtk::Box {
    let out = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    out.set_margin_top(14);
    out.set_margin_bottom(14);
    out.set_margin_start(if i.parent_id.is_some() { 36 } else { 8 });
    out.set_margin_end(8);
    let check = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    check.add_css_class("check");
    if i.completed {
        check.add_css_class("done");
        check.add_css_class(&format!("c{color}"));
        let tick = gtk::Image::from_icon_name("object-select-symbolic");
        tick.set_pixel_size(12);
        tick.set_hexpand(true);
        check.append(&tick);
    }
    check.set_valign(gtk::Align::Start);
    out.append(&check);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let title = gtk::Label::builder()
        .label(&i.title)
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    if i.completed {
        title.add_css_class("dim-label");
    }
    text.append(&title);
    if let Some(due) = due_text(i) {
        let label = gtk::Label::builder().label(due).xalign(0.0).build();
        label.add_css_class("dim-label");
        label.add_css_class("caption");
        text.append(&label);
    }
    out.append(&text);
    out
}

/// Padres seguidos de sus subtareas.
fn ordered<'a>(items: &[&'a Item]) -> Vec<&'a Item> {
    let mut out = Vec::new();
    for i in items
        .iter()
        .filter(|i| !items.iter().any(|p| Some(p.id) == i.parent_id))
    {
        out.push(*i);
        out.extend(items.iter().filter(|c| c.parent_id == Some(i.id)));
    }
    out
}

fn card_list(items: &[&Item], color: &str, boxed: bool) -> gtk::ListBox {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .valign(gtk::Align::Start)
        .build();
    list.add_css_class(if boxed { "boxed-list" } else { "plain" });
    for i in ordered(items) {
        // al pulsar la fila se abren sus detalles
        let line = gtk::ListBoxRow::builder().child(&row(i, color)).build();
        line.set_action_name(Some("win.detail"));
        line.set_action_target_value(Some(&i.id.to_variant()));
        list.append(&line);
    }
    list
}

fn render(ui: &Ui) {
    let store = ui.store.borrow();
    let (Ok(lists), Ok(items)) = (store.lists(), store.items()) else {
        ui.title.set_subtitle("No se pudo leer la base de datos");
        return;
    };
    let page = ui.page.get();
    let shown: Vec<&Item> = items.iter().filter(|i| on_page(page, i)).collect();

    let current = lists.iter().find(|l| page == Page::List(l.id));
    let color = hex(current.and_then(|l| l.color.as_deref()));
    let color = color.as_str();
    let title = match page {
        Page::Today => "Hoy",
        Page::Scheduled => "Programados",
        Page::All => "Todos",
        Page::Completed => "Completados",
        Page::List(_) => current.map_or("", |l| l.name.as_str()),
    };
    ui.title.set_title("");
    ui.title.set_subtitle("");
    let big = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .margin_start(24)
        .margin_bottom(8)
        .build();
    big.add_css_class("bigtitle");
    big.add_css_class(&format!("t{color}"));
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.append(&big);
    ui.board.set_visible(current.is_some());
    ui.new
        .set_visible(current.is_some_and(|l| write::writable(&l.name)));

    match current {
        Some(list) if list.board => {
            ui.board.set_active(true);
            let columns = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            columns.set_margin_top(12);
            columns.set_margin_bottom(12);
            columns.set_margin_start(12);
            columns.set_margin_end(12);
            let mut sections: Vec<(Option<i64>, String)> = store
                .sections(list.id)
                .unwrap_or_default()
                .into_iter()
                .map(|(id, n)| (Some(id), n))
                .collect();
            if sections.is_empty() || shown.iter().any(|i| i.section_id.is_none()) {
                sections.insert(0, (None, "Sin sección".into()));
            }
            for (id, name) in sections {
                let cards: Vec<&Item> = shown
                    .iter()
                    .copied()
                    .filter(|i| i.section_id == id)
                    .collect();
                let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
                column.set_width_request(260);
                let head = gtk::Label::builder()
                    .label(format!("{name}  {}", cards.len()))
                    .xalign(0.0)
                    .build();
                head.add_css_class("heading");
                column.append(&head);
                let scroll = gtk::ScrolledWindow::builder()
                    .vexpand(true)
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .build();
                scroll.set_child(Some(&card_list(&cards, color, true)));
                column.append(&scroll);
                columns.append(&column);
            }
            columns.set_vexpand(true);
            frame.append(&columns);
        }
        _ => {
            ui.board.set_active(false);
            let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
            body.set_margin_top(12);
            body.set_margin_bottom(12);
            body.set_margin_start(24);
            body.set_margin_end(24);
            let heading = |text: &str| {
                let l = gtk::Label::builder().label(text).xalign(0.0).build();
                l.add_css_class("heading");
                l
            };
            if let Some(list) = current {
                let loose: Vec<&Item> = shown
                    .iter()
                    .copied()
                    .filter(|i| i.section_id.is_none())
                    .collect();
                if !loose.is_empty() {
                    body.append(&card_list(&loose, color, false));
                }
                for (id, name) in store.sections(list.id).unwrap_or_default() {
                    let mine: Vec<&Item> = shown
                        .iter()
                        .copied()
                        .filter(|i| i.section_id == Some(id))
                        .collect();
                    body.append(&heading(&name));
                    body.append(&card_list(&mine, color, false));
                }
            } else {
                for list in &lists {
                    let mine: Vec<&Item> = shown
                        .iter()
                        .copied()
                        .filter(|i| i.list_id == list.id)
                        .collect();
                    if !mine.is_empty() {
                        let name = heading(&list.name);
                        let color = hex(list.color.as_deref());
                        name.add_css_class(&format!("t{color}"));
                        name.set_margin_top(14);
                        body.append(&name);
                        body.append(&card_list(&mine, &color, false));
                    }
                }
            }
            frame.append(&body);
        }
    }
    ui.content.set_child(Some(&frame));
}

const STYLE: &str = "
.dot { border-radius: 999px; padding: 8px; color: white; }
.bigtitle { font-size: 2.1em; font-weight: 800; }
.smart { padding: 12px 14px; border-radius: 14px; background: @card_bg_color; box-shadow: 0 1px 2px alpha(black, 0.12); }
.smart:checked { background: alpha(#7c5cd6, 0.35); }
.smart .name { font-weight: 700; opacity: 0.6; }
.count { font-size: 1.8em; font-weight: 800; }
.mine { padding: 12px 14px; font-weight: normal; border-radius: 0; }
.mine:checked { background: alpha(currentColor, 0.14); }
.group { border-radius: 14px; }
.check { min-width: 20px; min-height: 20px; border-radius: 999px; border: 2px solid alpha(currentColor, 0.3); }
.check.done { border-color: transparent; color: white; }
list.plain { background: transparent; }
list.plain > row { border-bottom: 1px solid alpha(currentColor, 0.1); }
";

/// Reglas de color para los circulos (c) y los textos (t).
fn palette(colors: impl IntoIterator<Item = String>) -> String {
    colors
        .into_iter()
        .map(|c| format!(".c{c} {{ background: #{c}; }} .t{c} {{ color: #{c}; }}\n"))
        .collect()
}

fn dot(icon: &str, color: &str) -> gtk::Image {
    let image = gtk::Image::from_icon_name(icon);
    image.add_css_class("dot");
    image.add_css_class(&format!("c{color}"));
    image.set_halign(gtk::Align::Start);
    image
}

/// Boton de la barra que abre una pagina; todos forman un solo grupo.
fn entry(
    ui: &Rc<Ui>,
    page: Page,
    child: &gtk::Box,
    class: &str,
    group: &mut Option<gtk::ToggleButton>,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::builder().child(child).build();
    button.add_css_class(class);
    if class == "mine" {
        button.add_css_class("flat");
    }
    match group {
        Some(first) => button.set_group(Some(first)),
        None => *group = Some(button.clone()),
    }
    button.set_active(ui.page.get() == page);
    let ui = ui.clone();
    button.connect_clicked(move |_| {
        ui.page.set(page);
        ui.panel.set_show_sidebar(false);
        render(&ui);
    });
    button
}

fn fill_sidebar(ui: &Rc<Ui>) {
    while let Some(child) = ui.sidebar.first_child() {
        ui.sidebar.remove(&child);
    }
    let (lists, items) = {
        let store = ui.store.borrow();
        (
            store.lists().unwrap_or_default(),
            store.items().unwrap_or_default(),
        )
    };
    let smart_colors = ["2f86eb", "e2486b", PURPLE, "2eae68"];
    let colors = lists.iter().map(|l| hex(l.color.as_deref()));
    ui.css.load_from_string(&format!(
        "{STYLE}{}",
        palette(colors.chain(smart_colors.map(String::from)))
    ));
    let mut group = None;
    let grid = gtk::Grid::builder()
        .row_spacing(10)
        .column_spacing(10)
        .column_homogeneous(true)
        .build();
    let smart = [
        (
            Page::Today,
            "Hoy",
            "x-office-calendar-symbolic",
            smart_colors[0],
        ),
        (
            Page::Scheduled,
            "Programados",
            "alarm-symbolic",
            smart_colors[1],
        ),
        (
            Page::All,
            "Todos",
            "view-list-bullet-symbolic",
            smart_colors[2],
        ),
        (
            Page::Completed,
            "Completados",
            "object-select-symbolic",
            smart_colors[3],
        ),
    ];
    for (n, (page, name, icon, color)) in smart.into_iter().enumerate() {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        top.append(&dot(icon, color));
        let count = items
            .iter()
            .filter(|i| on_page(page, i))
            .count()
            .to_string();
        let number = gtk::Label::builder()
            .label(count)
            .hexpand(true)
            .xalign(1.0)
            .build();
        number.add_css_class("count");
        top.append(&number);
        card.append(&top);
        let label = gtk::Label::builder().label(name).xalign(0.0).build();
        label.add_css_class("name");
        card.append(&label);
        grid.attach(
            &entry(ui, page, &card, "smart", &mut group),
            (n % 2) as i32,
            (n / 2) as i32,
            1,
            1,
        );
    }
    ui.sidebar.append(&grid);
    let heading = gtk::Label::builder()
        .label("Mis listas")
        .xalign(0.0)
        .margin_top(20)
        .margin_bottom(8)
        .build();
    heading.add_css_class("heading");
    ui.sidebar.append(&heading);
    let rows = gtk::Box::new(gtk::Orientation::Vertical, 0);
    rows.add_css_class("card");
    rows.add_css_class("group");
    rows.set_overflow(gtk::Overflow::Hidden);
    ui.sidebar.append(&rows);
    for (n, list) in lists.into_iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&dot(
            emblem_icon(list.emblem.as_deref()),
            &hex(list.color.as_deref()),
        ));
        row.append(
            &gtk::Label::builder()
                .label(&list.name)
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        let page = Page::List(list.id);
        let count = items
            .iter()
            .filter(|i| on_page(page, i))
            .count()
            .to_string();
        let number = gtk::Label::new(Some(&count));
        number.add_css_class("dim-label");
        row.append(&number);
        if n > 0 {
            let line = gtk::Separator::new(gtk::Orientation::Horizontal);
            line.set_margin_start(58);
            rows.append(&line);
        }
        rows.append(&entry(ui, page, &row, "mine", &mut group));
    }
}

/// Indica si un recordatorio se ve en una pagina.
fn on_page(page: Page, i: &Item) -> bool {
    let now = glib::DateTime::now_local().ok();
    let day = |d: &glib::DateTime| d.format("%Y-%m-%d").map(String::from).ok();
    let today = now.as_ref().and_then(day).unwrap_or_default();
    let is_today = || {
        let timed = i
            .due_utc
            .and_then(|u| glib::DateTime::from_unix_local(u).ok())
            .as_ref()
            .and_then(day);
        i.due_date.as_deref().is_some_and(|d| d <= today.as_str())
            || timed.is_some_and(|d| d <= today)
    };
    match page {
        Page::Today => !i.completed && is_today(),
        Page::Scheduled => !i.completed && (i.due_date.is_some() || i.due_utc.is_some()),
        Page::All => !i.completed,
        Page::Completed => i.completed,
        Page::List(id) => !i.completed && i.list_id == id,
    }
}

const ICLOUD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../pruebas/terceros/icloud-cli/target/release/icloud"
);

/// Nombre de la lista abierta, si hay una.
fn open_list(ui: &Ui) -> Option<String> {
    let Page::List(id) = ui.page.get() else {
        return None;
    };
    let lists = ui.store.borrow().lists().ok()?;
    lists.into_iter().find(|l| l.id == id).map(|l| l.name)
}

fn busy(ui: &Ui, on: bool, message: &str) {
    ui.refresh.set_sensitive(!on);
    ui.new.set_sensitive(!on);
    ui.title.set_subtitle(message);
}

/// Ejecuta un programa sin pasar por un shell y avisa si termino bien.
fn run(argv: &[&str], done: impl FnOnce(bool) + 'static) {
    let argv: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
    match gio::Subprocess::newv(&argv, gio::SubprocessFlags::NONE) {
        Ok(process) => process.wait_check_async(gio::Cancellable::NONE, move |r| done(r.is_ok())),
        Err(e) => {
            eprintln!("ludux: {e}");
            done(false);
        }
    }
}

/// Ejecuta las llamadas una tras otra y para en la primera que falle.
/// Devuelve cuántas salieron bien.
fn run_all(mut calls: Vec<Vec<String>>, ok_before: usize, done: Box<dyn FnOnce(usize)>) {
    if calls.is_empty() {
        return done(ok_before);
    }
    let call = calls.remove(0);
    let argv: Vec<&str> = call.iter().map(String::as_str).collect();
    run(&argv, move |ok| {
        if ok {
            run_all(calls, ok_before + 1, done);
        } else {
            done(ok_before);
        }
    });
}

/// Trae iCloud y vuelve a la misma lista.
fn reload(ui: &Rc<Ui>) {
    // tras importar cambian los identificadores
    ui.panel.set_show_sidebar(false);
    let keep = open_list(ui);
    busy(ui, true, "Actualizando…");
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/actualizar.sh");
    let ui = ui.clone();
    run(&["sh", script], move |ok| {
        if !ok {
            return busy(
                &ui,
                false,
                "No se pudo actualizar: revisa la sesión de iCloud",
            );
        }
        busy(&ui, false, "");
        // los identificadores cambian al importar: buscar la lista por su nombre
        if let Some(name) = keep {
            let lists = ui.store.borrow().lists().unwrap_or_default();
            let page = lists.iter().find(|l| l.name == name);
            ui.page.set(page.map_or(Page::All, |l| Page::List(l.id)));
        }
        fill_sidebar(&ui);
        render(&ui);
        ui.new.grab_focus();
    });
}

/// Crea el recordatorio escrito en la lista abierta.
fn add(ui: &Rc<Ui>) {
    let title = ui.new.text().trim().to_string();
    let Some(list) = open_list(ui) else { return };
    if title.is_empty() || !write::writable(&list) {
        return;
    }
    busy(ui, true, "Guardando en iCloud…");
    let argv = [
        ICLOUD,
        "reminders",
        "--secrets",
        "keychain",
        "add",
        "-l",
        &list,
        "--",
        &title,
    ];
    let ui = ui.clone();
    run(&argv, move |ok| {
        if !ok {
            // el texto se queda en la caja para no perderlo
            return busy(
                &ui,
                false,
                "No se pudo guardar. Actualiza antes de reintentar",
            );
        }
        ui.new.set_text("");
        reload(&ui);
    });
}

pub fn window(app: &adw::Application) {
    let store = match crate::open() {
        Ok(s) => s,
        Err(e) => return eprintln!("ludux: {e}"),
    };
    let ui = Rc::new(Ui {
        store: RefCell::new(store),
        page: Cell::new(Page::All),
        sidebar: gtk::Box::new(gtk::Orientation::Vertical, 2),
        content: gtk::ScrolledWindow::new(),
        title: adw::WindowTitle::new("Todos", ""),
        board: gtk::ToggleButton::builder().label("Tablero").build(),
        css: gtk::CssProvider::new(),
        panel: adw::OverlaySplitView::new(),
        new: gtk::Entry::builder()
            .placeholder_text("Nuevo recordatorio (Enter para guardar)")
            .primary_icon_name("list-add-symbolic")
            .margin_start(24)
            .margin_end(24)
            .margin_top(8)
            .margin_bottom(12)
            .build(),
        refresh: gtk::Button::from_icon_name("view-refresh-symbolic"),
    });
    ui.sidebar.set_margin_start(10);
    ui.sidebar.set_margin_end(10);
    ui.sidebar.set_margin_bottom(10);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &ui.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        gtk::IconTheme::for_display(&display)
            .add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/iconos"));
    }

    let theme_file = crate::data_dir().join("tema");
    let dark = std::fs::read_to_string(&theme_file).is_ok_and(|t| t == "oscuro");
    let scheme = |dark: bool| {
        if dark {
            adw::ColorScheme::ForceDark
        } else {
            adw::ColorScheme::ForceLight
        }
    };
    adw::StyleManager::default().set_color_scheme(scheme(dark));
    let theme = gtk::Button::from_icon_name("weather-clear-night-symbolic");
    theme.set_tooltip_text(Some("Claro u oscuro"));
    theme.connect_clicked(move |_| {
        let manager = adw::StyleManager::default();
        let dark = !manager.is_dark();
        manager.set_color_scheme(scheme(dark));
        if let Err(e) = std::fs::write(&theme_file, if dark { "oscuro" } else { "claro" }) {
            eprintln!("ludux: {e}");
        }
    });
    ui.refresh.set_tooltip_text(Some("Traer cambios de iCloud"));
    let header = adw::HeaderBar::builder().title_widget(&ui.title).build();
    header.pack_start(&ui.refresh);
    header.pack_end(&ui.board);
    let main = adw::ToolbarView::new();
    main.add_top_bar(&header);
    main.add_css_class("view");
    main.set_content(Some(&ui.content));
    main.add_bottom_bar(&ui.new);
    let side = adw::ToolbarView::new();
    let side_header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new("Ludux", ""))
        .build();
    side_header.pack_end(&theme);
    side.add_top_bar(&side_header);
    side.set_content(Some(
        &gtk::ScrolledWindow::builder().child(&ui.sidebar).build(),
    ));
    let split = adw::NavigationSplitView::new();
    split.set_min_sidebar_width(290.0);
    split.set_sidebar(Some(&adw::NavigationPage::new(&side, "Ludux")));
    ui.panel.set_content(Some(&main));
    ui.panel.set_sidebar_position(gtk::PackType::End);
    ui.panel.set_show_sidebar(false);
    ui.panel.set_min_sidebar_width(320.0);
    split.set_content(Some(&adw::NavigationPage::new(&ui.panel, "Recordatorios")));

    let state = ui.clone();
    ui.board.connect_clicked(move |button| {
        if let Page::List(id) = state.page.get() {
            if let Err(e) = state
                .store
                .borrow_mut()
                .set_board_view(id, button.is_active())
            {
                eprintln!("ludux: {e}");
            }
            render(&state);
        }
    });
    let state = ui.clone();
    ui.refresh.connect_clicked(move |_| reload(&state));
    let state = ui.clone();
    ui.new.connect_activate(move |_| add(&state));

    fill_sidebar(&ui);
    render(&ui);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Ludux")
        .default_width(1100)
        .default_height(760)
        .content(&split)
        .build();
    let action = gio::SimpleAction::new("detail", Some(glib::VariantTy::INT64));
    let state = ui.clone();
    action.connect_activate(move |_, id| {
        if let Some(id) = id.and_then(|v| v.get::<i64>()) {
            detail::show(&state, id);
        }
    });
    window.add_action(&action);
    window.present();
    // sin borde de foco en «Hoy» al abrir
    GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
}
