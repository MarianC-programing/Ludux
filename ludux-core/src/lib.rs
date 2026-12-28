//! Nucleo de Ludux: datos locales. Cada cambio se anota en la cola en la misma transaccion.
pub mod merge;
pub mod view;

use rusqlite::{params, Connection, Transaction};
use std::path::Path;

pub type Result<T> = rusqlite::Result<T>;

pub struct Store {
    db: Connection,
}

/// Listas inteligentes. «Hoy» recibe la fecha local y el fin del dia en UTC.
pub enum Smart<'a> {
    Today { date: &'a str, end_utc: i64 },
    Scheduled,
    All,
    Flagged,
    Completed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reminder {
    pub id: i64,
    pub title: String,
    pub section_id: Option<i64>,
    pub completed: bool,
}

fn enqueue(tx: &Transaction, entity: &str, id: i64, op: &str) -> Result<()> {
    let table = match entity {
        "list" => "lists",
        "section" => "sections",
        _ => "reminders",
    };
    // el identificador remoto se guarda en la cola para poder enviar un borrado
    tx.execute(
        &format!("INSERT INTO queue (entity, entity_id, remote_id, op) SELECT ?1, id, remote_id, ?2 FROM {table} WHERE id = ?3"),
        params![entity, op, id],
    )?;
    Ok(())
}

/// Falla si el cambio no toco exactamente una fila.
fn one(rows: usize) -> Result<()> {
    if rows == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::QueryReturnedNoRows)
    }
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(db: Connection) -> Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )?;
        db.execute_batch(include_str!("schema.sql"))?;
        Ok(Self { db })
    }

    fn change<T>(&mut self, f: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let tx = self.db.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    pub fn create_list(&mut self, name: &str) -> Result<i64> {
        self.change(|tx| {
            tx.execute("INSERT INTO lists (name) VALUES (?1)", [name])?;
            let id = tx.last_insert_rowid();
            enqueue(tx, "list", id, "create")?;
            Ok(id)
        })
    }

    /// La vista es una preferencia local: no se envia.
    pub fn set_board_view(&mut self, list: i64, board: bool) -> Result<()> {
        let view = if board { "board" } else { "list" };
        one(self.db.execute(
            "UPDATE lists SET view = ?1 WHERE id = ?2",
            params![view, list],
        )?)
    }

    pub fn create_section(&mut self, list: i64, name: &str) -> Result<i64> {
        self.change(|tx| {
            tx.execute(
                "INSERT INTO sections (list_id, name, position)
                 SELECT ?1, ?2, COALESCE(MAX(position), -1) + 1 FROM sections WHERE list_id = ?1",
                params![list, name],
            )?;
            let id = tx.last_insert_rowid();
            enqueue(tx, "section", id, "create")?;
            Ok(id)
        })
    }

    pub fn create_reminder(&mut self, list: i64, title: &str) -> Result<i64> {
        self.change(|tx| {
            tx.execute(
                "INSERT INTO reminders (list_id, title) VALUES (?1, ?2)",
                params![list, title],
            )?;
            let id = tx.last_insert_rowid();
            enqueue(tx, "reminder", id, "create")?;
            Ok(id)
        })
    }

    pub fn rename_reminder(&mut self, id: i64, title: &str) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET title = ?1 WHERE id = ?2",
                params![title, id],
            )?)?;
            enqueue(tx, "reminder", id, "update")
        })
    }

    pub fn set_completed(&mut self, id: i64, done: bool) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET completed = ?1 WHERE id = ?2",
                params![done, id],
            )?)?;
            enqueue(tx, "reminder", id, "update")
        })
    }

    pub fn set_flagged(&mut self, id: i64, flagged: bool) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET flagged = ?1 WHERE id = ?2",
                params![flagged, id],
            )?)?;
            enqueue(tx, "reminder", id, "update")
        })
    }

    /// Fecha de todo el dia; reemplaza a la fecha con hora.
    pub fn set_due_date(&mut self, id: i64, date: Option<&str>) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET due_date = ?1, due_utc = NULL, due_zone = NULL WHERE id = ?2",
                params![date, id],
            )?)?;
            enqueue(tx, "reminder", id, "update")
        })
    }

    pub fn set_due_time(&mut self, id: i64, utc: i64, zone: &str) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET due_utc = ?1, due_zone = ?2, due_date = NULL WHERE id = ?3",
                params![utc, zone, id],
            )?)?;
            enqueue(tx, "reminder", id, "update")
        })
    }

    /// Mueve a una seccion de la MISMA lista, o a «Sin seccion».
    pub fn move_to_section(&mut self, id: i64, section: Option<i64>) -> Result<()> {
        self.change(|tx| {
            one(tx.execute(
                "UPDATE reminders SET section_id = ?1 WHERE id = ?2 AND (?1 IS NULL OR
                 list_id = (SELECT list_id FROM sections WHERE id = ?1))",
                params![section, id],
            )?)?;
            enqueue(tx, "reminder", id, "move")
        })
    }

    /// Los recordatorios de la seccion pasan a «Sin seccion».
    pub fn delete_section(&mut self, id: i64) -> Result<()> {
        self.change(|tx| {
            enqueue(tx, "section", id, "delete")?;
            one(tx.execute("DELETE FROM sections WHERE id = ?1", [id])?)
        })
    }

    pub fn delete_reminder(&mut self, id: i64) -> Result<()> {
        self.change(|tx| {
            enqueue(tx, "reminder", id, "delete")?;
            one(tx.execute("DELETE FROM reminders WHERE id = ?1", [id])?)
        })
    }

    pub fn smart(&self, which: Smart) -> Result<Vec<Reminder>> {
        let (filter, args): (&str, Vec<rusqlite::types::Value>) = match which {
            Smart::Today { date, end_utc } => (
                "completed = 0 AND (due_date <= ?1 OR due_utc < ?2)",
                vec![date.to_string().into(), end_utc.into()],
            ),
            Smart::Scheduled => (
                "completed = 0 AND (due_date IS NOT NULL OR due_utc IS NOT NULL)",
                vec![],
            ),
            Smart::All => ("completed = 0", vec![]),
            Smart::Flagged => ("completed = 0 AND flagged = 1", vec![]),
            Smart::Completed => ("completed = 1", vec![]),
        };
        let sql = format!(
            "SELECT id, title, section_id, completed FROM reminders WHERE {filter} ORDER BY id"
        );
        let mut stmt = self.db.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), |r| {
            Ok(Reminder {
                id: r.get(0)?,
                title: r.get(1)?,
                section_id: r.get(2)?,
                completed: r.get(3)?,
            })
        })?;
        rows.collect()
    }

    pub fn pending(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self
            .db
            .prepare("SELECT entity, op FROM queue WHERE state = 'pending' ORDER BY id")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests;
