//! Lectura para la ventana e importacion de una copia de iCloud.
use crate::{one, Result, Store};
use rusqlite::params;
use std::collections::HashMap;

pub struct List {
    pub id: i64,
    pub name: String,
    pub board: bool,
    pub color: Option<String>,
    pub emblem: Option<String>,
}

pub struct Item {
    pub id: i64,
    pub list_id: i64,
    pub section_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub title: String,
    pub due_date: Option<String>,
    pub due_utc: Option<i64>,
    pub completed: bool,
}

/// Lo que solo se necesita al abrir un recordatorio.
pub struct Detail {
    pub remote_id: String,
    pub notes: String,
    pub priority: i64,
    pub repeats: bool,
}

/// Copia de iCloud. Las referencias usan identificadores remotos.
#[derive(Default)]
pub struct Snapshot {
    pub lists: Vec<(String, String)>,
    /// (id, lista, nombre) en orden de columnas
    pub sections: Vec<(String, String, String)>,
    pub items: Vec<RemoteItem>,
    /// (lista, color, emblema)
    pub styles: Vec<(String, Option<String>, Option<String>)>,
}

#[derive(Default)]
pub struct RemoteItem {
    pub id: String,
    pub list: String,
    pub section: Option<String>,
    pub parent: Option<String>,
    pub title: String,
    pub due_date: Option<String>,
    pub due_utc: Option<i64>,
    pub completed: bool,
    pub notes: String,
    pub priority: i64,
    /// «day», «week», «month» o «year»
    pub repeat: Option<String>,
}

impl Store {
    /// Reemplaza los datos locales. Se niega si hay cambios sin enviar.
    pub fn import(&mut self, snap: &Snapshot) -> Result<()> {
        if !self.pending()?.is_empty() {
            return Err(rusqlite::Error::InvalidParameterName(
                "hay cambios locales sin enviar".into(),
            ));
        }
        self.change(|tx| {
            let mut stmt = tx.prepare("SELECT remote_id, view FROM lists WHERE remote_id IS NOT NULL")?;
            let views: HashMap<String, String> =
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
            drop(stmt);
            tx.execute("DELETE FROM lists", [])?;
            let mut lists = HashMap::new();
            for (remote, name) in &snap.lists {
                let view = views.get(remote).map_or("list", String::as_str);
                tx.execute("INSERT INTO lists (remote_id, name, view) VALUES (?1, ?2, ?3)", params![remote, name, view])?;
                lists.insert(remote.as_str(), tx.last_insert_rowid());
            }
            let mut sections = HashMap::new();
            for (position, (remote, list, name)) in snap.sections.iter().enumerate() {
                let Some(list) = lists.get(list.as_str()) else { continue };
                tx.execute(
                    "INSERT INTO sections (remote_id, list_id, name, position) VALUES (?1, ?2, ?3, ?4)",
                    params![remote, list, name, position as i64],
                )?;
                sections.insert(remote.as_str(), tx.last_insert_rowid());
            }
            let mut items = HashMap::new();
            for i in &snap.items {
                let Some(list) = lists.get(i.list.as_str()) else { continue };
                let section = i.section.as_deref().and_then(|s| sections.get(s));
                tx.execute(
                    "INSERT INTO reminders (remote_id, list_id, section_id, title, due_date, due_utc, completed, notes, priority, repeat_unit)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![i.id, list, section, i.title, i.due_date, i.due_utc, i.completed, i.notes, i.priority, i.repeat],
                )?;
                items.insert(i.id.as_str(), tx.last_insert_rowid());
            }
            tx.execute("DELETE FROM list_styles", [])?;
            for (list, color, emblem) in &snap.styles {
                tx.execute(
                    "INSERT OR REPLACE INTO list_styles (remote_id, color, emblem) VALUES (?1, ?2, ?3)",
                    params![list, color, emblem],
                )?;
            }
            // los padres se enlazan cuando ya existen todos
            for i in &snap.items {
                if let (Some(child), Some(parent)) =
                    (items.get(i.id.as_str()), i.parent.as_deref().and_then(|p| items.get(p)))
                {
                    one(tx.execute("UPDATE reminders SET parent_id = ?1 WHERE id = ?2", params![parent, child])?)?;
                }
            }
            Ok(())
        })
    }

    pub fn lists(&self) -> Result<Vec<List>> {
        let mut stmt = self
            .db
            .prepare(
            "SELECT id, name, view, color, emblem FROM lists LEFT JOIN list_styles USING (remote_id)
             ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(List {
                id: r.get(0)?,
                name: r.get(1)?,
                board: r.get::<_, String>(2)? == "board",
                color: r.get(3)?,
                emblem: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn sections(&self, list: i64) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .db
            .prepare("SELECT id, name FROM sections WHERE list_id = ?1 ORDER BY position")?;
        let rows = stmt.query_map([list], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }

    pub fn detail(&self, id: i64) -> Result<Detail> {
        self.db.query_row(
            "SELECT COALESCE(remote_id, ''), notes, priority, repeat_unit IS NOT NULL FROM reminders WHERE id = ?1",
            [id],
            |r| Ok(Detail { remote_id: r.get(0)?, notes: r.get(1)?, priority: r.get(2)?, repeats: r.get(3)? }),
        )
    }

    pub fn items(&self) -> Result<Vec<Item>> {
        let mut stmt = self.db.prepare(
            "SELECT id, list_id, section_id, parent_id, title, due_date, due_utc, completed FROM reminders ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Item {
                id: r.get(0)?,
                list_id: r.get(1)?,
                section_id: r.get(2)?,
                parent_id: r.get(3)?,
                title: r.get(4)?,
                due_date: r.get(5)?,
                due_utc: r.get(6)?,
                completed: r.get(7)?,
            })
        })?;
        rows.collect()
    }
}
