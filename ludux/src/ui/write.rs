//! Reglas de escritura en iCloud, sin ventana para poder probarlas.
use gtk::glib;

/// Listas en las que se puede escribir mientras el candado esté puesto.
const TEST_LISTS: [&str; 2] = ["Prueba Ludux", "Prueba Ludux PC"];

/// El candado está puesto salvo que exista el archivo `sin-candado`.
pub(super) fn writable(list: &str) -> bool {
    allowed(list, crate::data_dir().join("sin-candado").exists())
}

fn allowed(list: &str, unlocked: bool) -> bool {
    unlocked || TEST_LISTS.contains(&list)
}

/// Fecha que se muestra en el panel; con hora, el día local.
pub(super) fn shown_date(due_date: Option<&str>, due_utc: Option<i64>) -> String {
    due_date.map(String::from).unwrap_or_else(|| {
        due_utc
            .and_then(|at| glib::DateTime::from_unix_local(at).ok())
            .and_then(|at| at.format("%Y-%m-%d").ok())
            .map_or_else(String::new, Into::into)
    })
}

/// Apple usa 0 ninguna, 1 alta, 5 media y 9 baja.
pub(super) fn priority_index(value: i64) -> u32 {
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
        (Ok(year), Ok(month), Ok(day)) if y.len() == 4 => {
            glib::DateTime::from_local(year, month, day, 0, 0, 0.0).is_ok()
        }
        _ => false,
    }
}

/// Los campos del panel.
#[derive(Clone, PartialEq)]
pub(super) struct Fields {
    pub title: String,
    pub notes: String,
    pub date: String,
    /// Posición en la lista de prioridades del panel.
    pub priority: u32,
    pub done: bool,
}

/// Opciones de cada llamada a `icloud reminders edit`, solo con lo que cambió.
///
/// Completar va en una llamada aparte: icloud-cli ignora el resto de
/// opciones cuando recibe `--complete` o `--incomplete`.
pub(super) fn edits(old: &Fields, new: &Fields) -> Result<Vec<Vec<String>>, &'static str> {
    let mut fields = Vec::new();
    let title = new.title.trim();
    if !title.is_empty() && title != old.title {
        fields.push(format!("--title={title}"));
    }
    if new.notes != old.notes {
        fields.push(format!("--notes={}", new.notes));
    }
    let date = new.date.trim();
    if date != old.date {
        if date.is_empty() {
            fields.push("--clear-due".into());
        } else if valid_date(date) {
            fields.push(format!("--due={date}"));
        } else {
            return Err("Fecha no válida: usa AAAA-MM-DD");
        }
    }
    if new.priority != old.priority {
        let name = ["none", "low", "medium", "high"]
            .get(new.priority as usize)
            .ok_or("Prioridad no válida")?;
        fields.push(format!("--priority={name}"));
    }
    let mut calls = Vec::new();
    if !fields.is_empty() {
        calls.push(fields);
    }
    if new.done != old.done {
        let flag = if new.done {
            "--complete"
        } else {
            "--incomplete"
        };
        calls.push(vec![flag.into()]);
    }
    Ok(calls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Fields {
        Fields {
            title: "Pan".into(),
            notes: String::new(),
            date: "2026-12-30".into(),
            priority: 0,
            done: false,
        }
    }

    #[test]
    fn completing_does_not_drop_other_changes() {
        let mut new = fields();
        new.title = "Pan integral".into();
        new.done = true;
        assert_eq!(
            edits(&fields(), &new).unwrap(),
            vec![vec!["--title=Pan integral"], vec!["--complete"]]
        );
    }

    #[test]
    fn only_changes_are_sent() {
        assert!(edits(&fields(), &fields()).unwrap().is_empty());
        let mut new = fields();
        new.date.clear();
        new.priority = 3;
        assert_eq!(
            edits(&fields(), &new).unwrap(),
            vec![vec!["--clear-due", "--priority=high"]]
        );
    }

    #[test]
    fn bad_dates_are_rejected() {
        for bad in ["2026-02-30", "26-01-01", "mañana"] {
            let mut new = fields();
            new.date = bad.into();
            assert!(edits(&fields(), &new).is_err(), "{bad}");
        }
    }

    #[test]
    fn lock_only_allows_test_lists() {
        assert!(allowed("Prueba Ludux", false));
        assert!(!allowed("Compras", false));
        assert!(allowed("Compras", true));
    }

    #[test]
    fn timed_reminders_show_their_local_day() {
        let at = glib::DateTime::from_local(2026, 12, 30, 23, 30, 0.0).unwrap();
        assert_eq!(shown_date(None, Some(at.to_unix())), "2026-12-30");
        assert_eq!(shown_date(Some("2027-01-02"), None), "2027-01-02");
        assert_eq!(shown_date(None, None), "");
    }
}
