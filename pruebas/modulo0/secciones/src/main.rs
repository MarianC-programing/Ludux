//! Sonda de SOLO LECTURA: listas y secciones de Recordatorios.
use icloud_api::session::{default_session_path, load_session, SecretsBackend};
use icloud_api::CloudKitClient;
use serde_json::Value;
use std::collections::HashMap;

const KEYS: &[&str] = &[
    "Name",
    "Deleted",
    "DisplayName",
    "CanonicalName",
    "List",
    "Reminder",
    "Frequency",
    "Interval",
    "SectionIDsOrderingAsData",
    "MembershipsOfRemindersInSectionsAsData",
];

/// Descarga el archivo JSON al que apunta un campo de CloudKit.
async fn asset(fields: &Value, key: &str) -> Option<Value> {
    let url = fields[key]["value"]["downloadURL"].as_str()?.replace("${f}", "data");
    let resp = reqwest::get(url).await.ok()?.error_for_status().ok()?;
    serde_json::from_slice(&resp.bytes().await.ok()?).ok()
}

fn text(fields: &Value, key: &str) -> Option<String> {
    fields[key]["value"].as_str().map(str::to_string)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let session = load_session(&default_session_path(), SecretsBackend::Keychain)?;
    let ck = CloudKitClient::new(session, "com.apple.reminders", "Reminders")?;
    let owner = ck.get_owner_id().await?;
    let mut token = None;
    let records = ck
        .sync_zone_changes(&mut token, KEYS, Some(&["List", "ListSection", "RecurrenceRule"]), &owner)
        .await?;

    let alive = |r: &&Value| {
        r["deleted"].as_bool() != Some(true) && r["fields"]["Deleted"]["value"].as_i64() != Some(1)
    };
    let mut sections = HashMap::new();
    for r in records.iter().filter(alive).filter(|r| r["recordType"] == "ListSection") {
        let f = &r["fields"];
        let name = text(f, "DisplayName").or_else(|| text(f, "CanonicalName"));
        if let (Some(id), Some(name)) = (r["recordName"].as_str(), name) {
            sections.insert(id.rsplit('/').next().unwrap_or(id).to_string(), name);
        }
    }
    println!("secciones encontradas: {}", sections.len());
    // las listas nuevas no traen archivo de orden: hay que saber de que lista es cada seccion
    let owners: Vec<(String, String)> = records
        .iter()
        .filter(alive)
        .filter(|r| r["recordType"] == "ListSection")
        .filter_map(|r| {
            let id = r["recordName"].as_str()?.rsplit('/').next()?.to_string();
            let list = r["fields"]["List"]["value"]["recordName"].as_str()?.to_string();
            Some((id, list))
        })
        .collect();

    for r in records.iter().filter(alive).filter(|r| r["recordType"] == "List") {
        let f = &r["fields"];
        // El nombre de la lista puede venir en claro o en base64
        let raw = text(f, "Name").unwrap_or_default();
        let name = if f["Name"]["type"] == "ENCRYPTED_BYTES" {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD
                .decode(&raw)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .unwrap_or(raw)
        } else {
            raw
        };
        let order = asset(f, "SectionIDsOrderingAsData").await;
        let members = asset(f, "MembershipsOfRemindersInSectionsAsData").await;
        let ids: Vec<&str> = order
            .as_ref()
            .and_then(|o| o["orderedIdentifiers"].as_array())
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        // una seccion borrada puede seguir en el archivo de orden
        let mut ids: Vec<&str> = ids.into_iter().filter(|id| sections.contains_key(*id)).collect();
        // las que no estan en el orden van al final
        for (id, list) in &owners {
            if r["recordName"] == list.as_str() && sections.contains_key(id) && !ids.contains(&id.as_str()) {
                ids.push(id);
            }
        }
        println!("\nLista: {name} ({} secciones)", ids.len());
        for id in ids {
            let count = members
                .as_ref()
                .and_then(|m| m["memberships"].as_array())
                .map(|a| a.iter().filter(|m| m["groupID"] == id).count())
                .unwrap_or(0);
            let title = &sections[id];
            println!("  - {title}: {count} recordatorios");
        }
    }
    println!("\nrepeticiones:");
    for r in records.iter().filter(alive).filter(|r| r["recordType"] == "RecurrenceRule") {
        let f = &r["fields"];
        // solo "semanal" esta comprobado contra el iPhone; el resto sigue el orden de EventKit
        let every = match f["Frequency"]["value"].as_i64() {
            Some(0) => "dias",
            Some(1) => "semanas",
            Some(2) => "meses",
            Some(3) => "anos",
            _ => "(desconocido)",
        };
        let n = f["Interval"]["value"].as_i64().unwrap_or(1);
        let id = f["Reminder"]["value"]["recordName"].as_str().unwrap_or("?");
        println!("  - {id}: cada {n} {every}");
    }
    Ok(())
}
