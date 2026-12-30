//! SOLO LECTURA: secciones (en orden) y pertenencias, como JSON.
use icloud_api::session::{default_session_path, load_session, SecretsBackend};
use icloud_api::CloudKitClient;
use serde_json::{json, Map, Value};

async fn asset(fields: &Value, key: &str) -> Result<Option<Value>, reqwest::Error> {
    let Some(url) = fields[key]["value"]["downloadURL"].as_str() else { return Ok(None) };
    let url = url.replace("${f}", "data");
    Ok(Some(reqwest::get(url).await?.error_for_status()?.json().await?))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let session = load_session(&default_session_path(), SecretsBackend::Keychain)?;
    let ck = CloudKitClient::new(session, "com.apple.reminders", "Reminders")?;
    let owner = ck.get_owner_id().await?;
    let keys = ["DisplayName", "Deleted", "List", "SectionIDsOrderingAsData", "MembershipsOfRemindersInSectionsAsData", "Reminder", "Frequency", "AllDay", "DueDate", "Color", "BadgeEmblem"];
    let records = ck.sync_zone_changes(&mut None, &keys, Some(&["List", "ListSection", "RecurrenceRule", "Reminder"]), &owner).await?;
    let alive = |r: &&Value| r["deleted"] != true && r["fields"]["Deleted"]["value"] != 1;

    let mut sections = Vec::new();
    let mut members = Map::new();
    let mut styles = Map::new();
    for list in records.iter().filter(alive).filter(|r| r["recordType"] == "List") {
        let f = &list["fields"];
        if let Some(id) = list["recordName"].as_str() {
            styles.insert(id.into(), json!({"color": f["Color"]["value"], "emblem": f["BadgeEmblem"]["value"]}));
        }
        let mut mine: Vec<(String, Value)> = records
            .iter()
            .filter(alive)
            .filter(|r| r["recordType"] == "ListSection" && r["fields"]["List"]["value"]["recordName"] == list["recordName"])
            .filter_map(|r| {
                let id = r["recordName"].as_str()?.rsplit('/').next()?.to_string();
                Some((id, r["fields"]["DisplayName"]["value"].clone()))
            })
            .collect();
        let order = asset(f, "SectionIDsOrderingAsData").await?.unwrap_or_default();
        let order: Vec<&str> = order["orderedIdentifiers"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        mine.sort_by_key(|(id, _)| order.iter().position(|o| o == id).unwrap_or(usize::MAX));
        for (id, name) in mine {
            sections.push(json!({"id": id, "list": list["recordName"], "name": name}));
        }
        if let Some(m) = asset(f, "MembershipsOfRemindersInSectionsAsData").await? {
            for e in m["memberships"].as_array().into_iter().flatten() {
                if let (Some(who), Some(group)) = (e["memberID"].as_str(), e["groupID"].as_str()) {
                    members.insert(who.into(), group.into());
                }
            }
        }
    }
    let mut repeats = Map::new();
    for r in records.iter().filter(alive).filter(|r| r["recordType"] == "RecurrenceRule") {
        let unit = match r["fields"]["Frequency"]["value"].as_i64() {
            Some(0) => "day",
            Some(2) => "month",
            Some(3) => "year",
            _ => "week",
        };
        if let Some(id) = r["fields"]["Reminder"]["value"]["recordName"].as_str() {
            repeats.insert(id.rsplit('/').next().unwrap_or(id).into(), unit.into());
        }
    }
    // la lista de icloud-cli no distingue «todo el dia»
    let mut allday = Map::new();
    for r in records.iter().filter(alive).filter(|r| r["recordType"] == "Reminder" && r["fields"]["AllDay"]["value"] == 1) {
        if let (Some(id), Some(ms)) = (r["recordName"].as_str(), r["fields"]["DueDate"]["value"].as_i64()) {
            allday.insert(id.rsplit('/').next().unwrap_or(id).into(), ms.into());
        }
    }
    println!("{}", json!({"allday": allday, "repeats": repeats, "sections": sections, "members": members, "styles": styles}));
    Ok(())
}
