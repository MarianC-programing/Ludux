//! Panel de detalles de un recordatorio.
use super::write::{self, edits, priority_index, Fields};
use super::{busy, due_text, reload, run_all, Ui, ICLOUD};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

const PRIORITIES: [&str; 4] = ["Ninguna", "Baja", "Media", "Alta"];

pub(super) fn show(ui: &Rc<Ui>, id: i64) {
    let (item, detail, place, children, writable) = {
        let store = ui.store.borrow();
        let (Ok(items), Ok(detail), Ok(lists)) = (store.items(), store.detail(id), store.lists())
        else {
            return;
        };
        let children: Vec<String> = items
            .iter()
            .filter(|c| c.parent_id == Some(id))
            .map(|c| c.title.clone())
            .collect();
        let Some(item) = items.into_iter().find(|i| i.id == id) else {
            return;
        };
        let mut place = lists
            .iter()
            .find(|l| l.id == item.list_id)
            .map_or_else(String::new, |l| l.name.clone());
        let writable = write::writable(&place);
        let section = store
            .sections(item.list_id)
            .unwrap_or_default()
            .into_iter()
            .find(|s| Some(s.0) == item.section_id);
        if let Some((_, name)) = section {
            place = format!("{place} · {name}");
        }
        (item, detail, place, children, writable)
    };

    let title = adw::EntryRow::builder()
        .title("Título")
        .text(&item.title)
        .build();
    let notes = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(8)
        .bottom_margin(8)
        .left_margin(10)
        .right_margin(10)
        .build();
    notes.buffer().set_text(&detail.notes);
    let notes_box = gtk::ScrolledWindow::builder()
        .child(&notes)
        .min_content_height(110)
        .build();
    notes_box.add_css_class("card");

    // la biblioteca solo escribe fechas sin hora
    let old_date = write::shown_date(item.due_date.as_deref(), item.due_utc);
    let date = adw::EntryRow::builder()
        .title("Fecha (AAAA-MM-DD)")
        .text(&old_date)
        .build();
    let priority = adw::ComboRow::builder()
        .title("Prioridad")
        .model(&gtk::StringList::new(&PRIORITIES))
        .selected(priority_index(detail.priority))
        .build();
    let done = adw::SwitchRow::builder()
        .title("Completado")
        .active(item.completed)
        .build();
    if detail.repeats {
        done.set_sensitive(false);
        done.set_subtitle("Se repite: complétalo en el iPhone");
    }

    let group = adw::PreferencesGroup::new();
    group.add(&title);
    let second = adw::PreferencesGroup::new();
    second.add(&date);
    second.add(&priority);
    second.add(&done);
    if item.due_utc.is_some() {
        let timed = adw::ActionRow::builder()
            .title("Tiene hora")
            .subtitle(format!(
                "{} · escribir una fecha quita la hora",
                due_text(&item).unwrap_or_default()
            ))
            .build();
        second.add(&timed);
    }
    let info = adw::PreferencesGroup::new();
    info.add(
        &adw::ActionRow::builder()
            .title("Lista")
            .subtitle(glib::markup_escape_text(&place))
            .build(),
    );
    if !children.is_empty() {
        let list = adw::PreferencesGroup::builder().title("Subtareas").build();
        for child in &children {
            list.add(
                &adw::ActionRow::builder()
                    .title(glib::markup_escape_text(child))
                    .build(),
            );
        }
        info.add(&list);
    }

    let save = gtk::Button::with_label("Guardar");
    save.add_css_class("suggested-action");
    save.add_css_class("pill");
    let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for margin in [
        gtk::Widget::set_margin_start,
        gtk::Widget::set_margin_end,
        gtk::Widget::set_margin_bottom,
    ] {
        margin(body.upcast_ref(), 14);
    }
    body.append(&group);
    body.append(&gtk::Label::builder().label("Notas").xalign(0.0).build());
    body.append(&notes_box);
    body.append(&second);
    body.append(&info);
    body.append(&save);
    if !writable {
        save.set_sensitive(false);
        let hint = gtk::Label::builder()
            .label("Candado puesto: solo se guarda en las listas de prueba")
            .wrap(true)
            .build();
        hint.add_css_class("dim-label");
        body.append(&hint);
    }

    let close = gtk::Button::from_icon_name("window-close-symbolic");
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new("Detalles", ""))
        .show_end_title_buttons(false)
        .build();
    header.pack_end(&close);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&gtk::ScrolledWindow::builder().child(&body).build()));
    let panel = ui.panel.clone();
    close.connect_clicked(move |_| panel.set_show_sidebar(false));

    let old = Fields {
        title: item.title.clone(),
        notes: detail.notes.clone(),
        date: old_date,
        priority: priority_index(detail.priority),
        done: item.completed,
    };
    let ui_save = ui.clone();
    save.connect_clicked(move |button| {
        let ui = ui_save.clone();
        let buffer = notes.buffer();
        let new = Fields {
            title: title.text().into(),
            notes: buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .into(),
            date: date.text().into(),
            priority: priority.selected(),
            done: done.is_active(),
        };
        let changes = match edits(&old, &new) {
            Ok(changes) => changes,
            Err(message) => return ui.title.set_subtitle(message),
        };
        if changes.is_empty() {
            return ui.panel.set_show_sidebar(false);
        }
        let uuid = detail.remote_id.rsplit('/').next().unwrap_or_default();
        let base = [ICLOUD, "reminders", "--secrets", "keychain", "edit", uuid];
        let calls: Vec<Vec<String>> = changes
            .into_iter()
            .map(|flags| base.map(String::from).into_iter().chain(flags).collect())
            .collect();
        let total = calls.len();
        busy(&ui, true, "Guardando en iCloud…");
        button.set_sensitive(false);
        let button = button.clone();
        run_all(
            calls,
            0,
            Box::new(move |saved| {
                if saved == total {
                    return reload(&ui);
                }
                button.set_sensitive(true);
                let message = if saved == 0 {
                    "No se pudo guardar. Actualiza antes de reintentar"
                } else {
                    "Se guardó solo una parte. Actualiza antes de reintentar"
                };
                busy(&ui, false, message);
            }),
        );
    });

    ui.panel.set_sidebar(Some(&view));
    ui.panel.set_show_sidebar(true);
}
