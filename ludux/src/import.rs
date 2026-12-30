//! Convierte la salida de icloud-cli y `exportar` en una copia para el nucleo.
use gtk::glib;
use ludux_core::view::{RemoteItem, Snapshot};
use serde_json::Value;
use std::error::Error;

fn read(path: &str) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn uuid(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

/// «AAAA-MM-DD HH:MM» en hora local, o solo la fecha.
fn due(text: &str) -> (Option<String>, Option<i64>) {
    let parsed = || {
        let (date, time) = text.split_once(' ')?;
        let mut d = date.split('-').map(|n| n.parse::<i32>().ok());
        let mut t = time.split(':').map(|n| n.parse::<i32>().ok());
        let at = glib::DateTime::from_local(
            d.next()??,
            d.next()??,
            d.next()??,
            t.next()??,
            t.next()??,
            0.0,
        )
        .ok()?;
        Some(at.to_unix())
    };
    match parsed() {
        Some(utc) => (None, Some(utc)),
        None => (Some(text.to_string()), None),
    }
}

pub fn snapshot(reminders: &str, lists: &str, sections: &str) -> Result<Snapshot, Box<dyn Error>> {
    let (reminders, extra) = (read(reminders)?, read(sections)?);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut snap = Snapshot::default();
    // salida de `reminders lists`: nombre y, al final, el identificador
    for line in std::fs::read_to_string(lists)?.lines() {
        if let Some(at) = line.rfind("List/") {
            snap.lists
                .push((line[at..].trim().to_string(), line[..at].trim().to_string()));
        }
    }
    for s in extra["sections"].as_array().ok_or("sin secciones")? {
        snap.sections
            .push((text(&s["id"]), text(&s["list"]), text(&s["name"])));
    }
    for (list, style) in extra["styles"].as_object().into_iter().flatten() {
        // el color llega como texto JSON
        let color = style["color"]
            .as_str()
            .and_then(|c| serde_json::from_str::<Value>(c).ok())
            .and_then(|c| c["daHexString"].as_str().map(String::from));
        let emblem = style["emblem"].as_str().map(String::from);
        snap.styles.push((list.clone(), color, emblem));
    }
    for r in reminders.as_array().ok_or("sin recordatorios")? {
        let id = text(&r["id"]);
        let (due_date, due_utc) = r["due"].as_str().map(due).unwrap_or_default();
        // todo el dia: Apple guarda la fecha como medianoche UTC
        let all_day = extra["allday"][uuid(&id)]
            .as_i64()
            .and_then(|ms| glib::DateTime::from_unix_utc(ms / 1000).ok())
            .and_then(|d| d.format("%Y-%m-%d").ok());
        let (due_date, due_utc) = match all_day {
            Some(date) => (Some(date.to_string()), None),
            None => (due_date, due_utc),
        };
        snap.items.push(RemoteItem {
            section: extra["members"][uuid(&id)].as_str().map(Into::into),
            list: text(&r["list_ref"]),
            parent: r["parent_ref"].as_str().map(Into::into),
            title: text(&r["title"]),
            completed: r["completed"] == true,
            notes: text(&r["notes"]),
            priority: r["priority"].as_i64().unwrap_or(0),
            repeat: extra["repeats"][uuid(&id)].as_str().map(Into::into),
            due_date,
            due_utc,
            id,
        });
    }
    Ok(snap)
}
