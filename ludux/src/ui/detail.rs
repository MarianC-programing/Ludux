//! Panel de detalles de un recordatorio.
use super::{busy, due_text, reload, run, Ui, ICLOUD};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

const PRIORITIES: [(&str, &str); 4] = [
    ("Ninguna", "none"),
    ("Baja", "low"),
    ("Media", "medium"),
    ("Alta", "high"),
];

/// Apple usa 0 ninguna, 1 alta, 5 media y 9 baja.
fn priority_index(value: i64) -> u32 {
    match value {
        0 => 0,
        1..=4 => 3,
        5 => 2,
        _ => 1,
    }
}

fn valid_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return false;
    };
    match (y.parse(), m.parse(), d.parse()) {
        (Ok(y), Ok(m), Ok(d)) if parts[0].len() == 4 => {
            glib::DateTime::from_local(y, m, d, 0, 0, 0.0).is_ok()
        }
        _ => false,
    }
}

pub(super) fn show(ui: &Rc<Ui>, id: i64) {
    let (item, detail, place, children) = {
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
        let section = store
            .sections(item.list_id)
            .unwrap_or_default()
            .into_iter()
            .find(|s| Some(s.0) == item.section_id);
        if let Some((_, name)) = section {
            place = format!("{place} · {name}");
        }
        (item, detail, place, children)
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
    let old_date = item.due_date.clone().unwrap_or_default();
    let date = adw::EntryRow::builder()
        .title("Fecha (AAAA-MM-DD)")
        .text(&old_date)
        .build();
    let priority = adw::ComboRow::builder()
        .title("Prioridad")
        .model(&gtk::StringList::new(&PRIORITIES.map(|p| p.0)))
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

    let ui_save = ui.clone();
    save.connect_clicked(move |button| {
        let ui = ui_save.clone();
        // solo se envia lo que cambio
        let mut changes = Vec::new();
        let new_title = title.text().trim().to_string();
        if !new_title.is_empty() && new_title != item.title {
            changes.push(format!("--title={new_title}"));
        }
        let buffer = notes.buffer();
        let new_notes = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string();
        if new_notes != detail.notes {
            changes.push(format!("--notes={new_notes}"));
        }
        let new_date = date.text().trim().to_string();
        if new_date != old_date {
            if new_date.is_empty() {
                changes.push("--clear-due".into());
            } else if valid_date(&new_date) {
                changes.push(format!("--due={new_date}"));
            } else {
                return ui.title.set_subtitle("Fecha no válida: usa AAAA-MM-DD");
            }
        }
        if priority.selected() != priority_index(detail.priority) {
            changes.push(format!(
                "--priority={}",
                PRIORITIES[priority.selected() as usize].1
            ));
        }
        if done.is_active() != item.completed {
            changes.push(
                if done.is_active() {
                    "--complete"
                } else {
                    "--incomplete"
                }
                .into(),
            );
        }
        if changes.is_empty() {
            return ui.panel.set_show_sidebar(false);
        }
        let uuid = detail.remote_id.rsplit('/').next().unwrap_or_default();
        let mut argv = vec![ICLOUD, "reminders", "--secrets", "keychain", "edit", uuid];
        argv.extend(changes.iter().map(String::as_str));
        busy(&ui, true, "Guardando en iCloud…");
        button.set_sensitive(false);
        let button = button.clone();
        run(&argv, move |ok| {
            if !ok {
                button.set_sensitive(true);
                return busy(
                    &ui,
                    false,
                    "No se pudo guardar. Actualiza antes de reintentar",
                );
            }
            reload(&ui);
        });
    });

    ui.panel.set_sidebar(Some(&view));
    ui.panel.set_show_sidebar(true);
}
