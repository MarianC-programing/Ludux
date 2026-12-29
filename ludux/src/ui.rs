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

struct Ui {
    store: RefCell<Store>,
    page: Cell<Page>,
    sidebar: gtk::Box,
    content: gtk::ScrolledWindow,
    title: adw::WindowTitle,
    board: gtk::ToggleButton,
}

fn due_text(i: &Item) -> Option<String> {
    if let Some(d) = &i.due_date {
        return Some(d.clone());
    }
    let at = glib::DateTime::from_unix_local(i.due_utc?).ok()?;
    at.format("%d/%m/%Y %H:%M").ok().map(Into::into)
}

/// Tarjeta o fila de un recordatorio.
fn row(i: &Item, note: Option<&str>) -> gtk::Box {
    let out = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    out.set_margin_top(6);
    out.set_margin_bottom(6);
    out.set_margin_start(if i.parent_id.is_some() { 36 } else { 8 });
    out.set_margin_end(8);
    let mark = if i.completed {
        "object-select-symbolic"
    } else {
        "radio-symbolic"
    };
    let icon = gtk::Image::from_icon_name(mark);
    icon.set_valign(gtk::Align::Start);
    out.append(&icon);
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
    let detail: Vec<String> = [due_text(i), note.map(Into::into)]
        .into_iter()
        .flatten()
        .collect();
    if !detail.is_empty() {
        let label = gtk::Label::builder()
            .label(detail.join(" · "))
            .xalign(0.0)
            .build();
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

fn card_list(items: &[&Item]) -> gtk::ListBox {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .valign(gtk::Align::Start)
        .build();
    list.add_css_class("boxed-list");
    for i in ordered(items) {
        list.append(&row(i, None));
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
    ui.title.set_title(match page {
        Page::Today => "Hoy",
        Page::Scheduled => "Programados",
        Page::All => "Todos",
        Page::Completed => "Completados",
        Page::List(_) => current.map_or("", |l| l.name.as_str()),
    });
    ui.title
        .set_subtitle(&format!("{} recordatorios", shown.len()));
    ui.board.set_visible(current.is_some());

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
                scroll.set_child(Some(&card_list(&cards)));
                column.append(&scroll);
                columns.append(&column);
            }
            ui.content.set_child(Some(&columns));
        }
        _ => {
            ui.board.set_active(false);
            let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
            body.set_margin_top(12);
            body.set_margin_bottom(12);
            body.set_margin_start(12);
            body.set_margin_end(12);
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
                    body.append(&card_list(&loose));
                }
                for (id, name) in store.sections(list.id).unwrap_or_default() {
                    let mine: Vec<&Item> = shown
                        .iter()
                        .copied()
                        .filter(|i| i.section_id == Some(id))
                        .collect();
                    body.append(&heading(&name));
                    body.append(&card_list(&mine));
                }
            } else {
                for list in &lists {
                    let mine: Vec<&Item> = shown
                        .iter()
                        .copied()
                        .filter(|i| i.list_id == list.id)
                        .collect();
                    if !mine.is_empty() {
                        body.append(&heading(&list.name));
                        body.append(&card_list(&mine));
                    }
                }
            }
            ui.content.set_child(Some(&body));
        }
    }
}

const STYLE: &str = "
.dot { border-radius: 999px; padding: 6px; color: white; }
.c0 { background: #7c5cd6; } .c1 { background: #3b7ddd; } .c2 { background: #e0842c; }
.c3 { background: #2f9e6e; } .c4 { background: #d0506e; } .c5 { background: #b59a1f; }
.smart { padding: 10px; border-radius: 14px; }
.smart:checked { background: alpha(#7c5cd6, 0.45); }
.count { font-size: 1.5em; font-weight: bold; }
.mine { padding: 6px 8px; font-weight: normal; }
.mine:checked { background: alpha(#7c5cd6, 0.45); }
";

fn dot(icon: &str, color: usize) -> gtk::Image {
    let image = gtk::Image::from_icon_name(icon);
    image.add_css_class("dot");
    image.add_css_class(&format!("c{}", color % 6));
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
    let mut group = None;
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(8)
        .column_homogeneous(true)
        .build();
    let smart = [
        (Page::Today, "Hoy", "x-office-calendar-symbolic", 1),
        (Page::Scheduled, "Programados", "alarm-symbolic", 4),
        (Page::All, "Todos", "view-list-bullet-symbolic", 0),
        (Page::Completed, "Completados", "object-select-symbolic", 3),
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
        card.append(&gtk::Label::builder().label(name).xalign(0.0).build());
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
        .margin_top(14)
        .margin_bottom(4)
        .build();
    heading.add_css_class("heading");
    ui.sidebar.append(&heading);
    for (n, list) in lists.into_iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.append(&dot("view-list-bullet-symbolic", n));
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
        ui.sidebar
            .append(&entry(ui, page, &row, "mine", &mut group));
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
    });
    ui.sidebar.set_margin_start(10);
    ui.sidebar.set_margin_end(10);
    ui.sidebar.set_margin_bottom(10);
    let css = gtk::CssProvider::new();
    css.load_from_string(STYLE);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh.set_tooltip_text(Some("Traer cambios de iCloud"));
    let header = adw::HeaderBar::builder().title_widget(&ui.title).build();
    header.pack_start(&refresh);
    header.pack_end(&ui.board);
    let main = adw::ToolbarView::new();
    main.add_top_bar(&header);
    main.set_content(Some(&ui.content));
    let side = adw::ToolbarView::new();
    side.add_top_bar(
        &adw::HeaderBar::builder()
            .title_widget(&adw::WindowTitle::new("Ludux", ""))
            .build(),
    );
    side.set_content(Some(
        &gtk::ScrolledWindow::builder().child(&ui.sidebar).build(),
    ));
    let split = adw::NavigationSplitView::new();
    split.set_min_sidebar_width(270.0);
    split.set_sidebar(Some(&adw::NavigationPage::new(&side, "Ludux")));
    split.set_content(Some(&adw::NavigationPage::new(&main, "Recordatorios")));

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
    refresh.connect_clicked(move |button| {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/actualizar.sh");
        let Ok(process) = gio::Subprocess::newv(
            &["sh".as_ref(), script.as_ref()],
            gio::SubprocessFlags::NONE,
        ) else {
            return state.title.set_subtitle("No se pudo actualizar");
        };
        button.set_sensitive(false);
        state.title.set_subtitle("Actualizando…");
        let (state, button) = (state.clone(), button.clone());
        process.wait_check_async(gio::Cancellable::NONE, move |result| {
            button.set_sensitive(true);
            if result.is_err() {
                return state
                    .title
                    .set_subtitle("Falló: quizá la sesión de iCloud caducó");
            }
            // los identificadores cambian al importar
            state.page.set(Page::All);
            fill_sidebar(&state);
            render(&state);
        });
    });

    fill_sidebar(&ui);
    render(&ui);
    adw::ApplicationWindow::builder()
        .application(app)
        .title("Ludux")
        .default_width(1000)
        .default_height(680)
        .content(&split)
        .build()
        .present();
}
