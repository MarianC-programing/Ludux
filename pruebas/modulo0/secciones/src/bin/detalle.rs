//! SOLO LECTURA: vuelca los registros crudos de UNA lista de prueba.
use icloud_api::session::{default_session_path, load_session, SecretsBackend};
use icloud_api::CloudKitClient;
use serde_json::Value;

const KEYS: &[&str] = &[
    "Name", "Deleted", "DisplayName", "List", "ParentReminder", "Reminder", "DueDate", "AllDay",
    "TimeZone", "RecurrenceRuleIDs", "Frequency", "Interval", "SectionIDsOrderingAsData",
    "MembershipsOfRemindersInSectionsAsData",
];

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let list = std::env::args().nth(1).ok_or("uso: detalle List/<id>")?;
    let session = load_session(&default_session_path(), SecretsBackend::Keychain)?;
    let ck = CloudKitClient::new(session, "com.apple.reminders", "Reminders")?;
    let owner = ck.get_owner_id().await?;
    let records = ck.sync_zone_changes(&mut None, KEYS, None, &owner).await?;

    let of_list = |r: &&Value| r["fields"]["List"]["value"]["recordName"] == list.as_str();
    let mine: Vec<&str> = records
        .iter()
        .filter(of_list)
        .filter_map(|r| r["recordName"].as_str())
        .collect();
    for r in &records {
        let owner_ref = r["fields"]["Reminder"]["value"]["recordName"].as_str();
        if r["recordName"] == list.as_str() || of_list(&r) || owner_ref.is_some_and(|i| mine.contains(&i)) {
            let mut fields = r["fields"].clone();
            // no imprimir direcciones firmadas de descarga
            if let Some(map) = fields.as_object_mut() {
                for v in map.values_mut() {
                    if let Some(url) = v["value"]["downloadURL"].as_str().map(|u| u.replace("${f}", "data")) {
                        *v = reqwest::get(url).await?.error_for_status()?.json().await?;
                    }
                }
            }
            println!("{} {} {}", r["recordType"], r["recordName"], fields);
        }
    }
    Ok(())
}
