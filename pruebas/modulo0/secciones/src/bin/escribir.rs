//! ESCRIBE en iCloud. Candado: solo la lista de prueba creada desde el PC.
//! Uso: escribir <uuid-del-recordatorio> <nombre-de-seccion>
use icloud_api::session::{default_session_path, load_session, SecretsBackend};
use icloud_api::CloudKitClient;
use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::time::{SystemTime, UNIX_EPOCH};

const LIST: &str = "List/413D58D7-2733-4195-ABA1-8DDC56111CB9";
/// Identificador fijo de este equipo en los relojes por campo de Apple.
const REPLICA: &str = "7B1D2C3E-4F50-4A61-9B72-8C93DA04EB15";
const MEMBERS: &str = "MembershipsOfRemindersInSectionsAsData";
const CHECKSUM: &str = "MembershipsOfRemindersInSectionsChecksum";
const BASE: &str = "database/1/com.apple.reminders/production/private";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn check(v: &Value) -> Res<()> {
    let bad = v["records"].as_array().into_iter().flatten().find(|r| r["serverErrorCode"].is_string());
    match bad {
        Some(r) => Err(format!("iCloud: {} {}", r["serverErrorCode"], r["reason"]).into()),
        None => Ok(()),
    }
}

/// Segundos desde 2001-01-01, como usa Apple.
fn apple_now() -> Res<f64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64() - 978_307_200.0)
}

/// Sube los contadores de nuestros dos campos sin tocar los demas.
fn bump(current: Option<&str>, now: f64) -> Res<String> {
    let mut doc: Value = match current {
        Some(s) => serde_json::from_str(s)?,
        None => json!({"map": {}}),
    };
    let max = doc["map"].as_object().into_iter().flatten()
        .filter_map(|(_, v)| v["counter"].as_i64()).max().unwrap_or(0);
    for key in ["membershipsOfRemindersInSectionsAsData", "membershipsOfRemindersInSectionsChecksum"] {
        doc["map"][key] = json!({"counter": max + 1, "modificationTime": now, "replicaID": REPLICA});
    }
    Ok(doc.to_string())
}

#[tokio::main]
async fn main() -> Res<()> {
    let mut args = std::env::args().skip(1);
    let (Some(reminder), Some(section_name)) = (args.next(), args.next()) else {
        return Err("uso: escribir <uuid> <seccion>".into());
    };
    let session = load_session(&default_session_path(), SecretsBackend::Keychain)?;
    let ck = CloudKitClient::new(session, "com.apple.reminders", "Reminders")?;
    let owner = ck.get_owner_id().await?;
    let zone = json!({"zoneName": "Reminders", "ownerRecordName": owner});

    // el recordatorio tiene que ser de la lista de prueba
    let rec = ck.lookup_records(&owner, &[&format!("Reminder/{reminder}")], &["List"]).await?;
    check(&rec)?;
    if rec["records"][0]["fields"]["List"]["value"]["recordName"] != LIST {
        return Err("ese recordatorio no es de la lista de prueba: no toco nada".into());
    }

    // 1. seccion: reutilizar la de ese nombre o crearla
    let all = ck.sync_zone_changes(&mut None, &["DisplayName", "List", "Deleted"], Some(&["ListSection"]), &owner).await?;
    let found = all.iter().find(|r| {
        r["fields"]["List"]["value"]["recordName"] == LIST
            && r["fields"]["DisplayName"]["value"] == section_name.as_str()
            && r["fields"]["Deleted"]["value"] != 1
    });
    let section = match found.and_then(|r| r["recordName"].as_str()) {
        Some(id) => id.trim_start_matches("ListSection/").to_string(),
        None => {
            let id = uuid::Uuid::new_v4().to_string().to_uppercase();
            let op = json!({"operationType": "create", "record": {
                "recordType": "ListSection",
                "recordName": format!("ListSection/{id}"),
                "fields": {
                    "DisplayName": {"value": section_name, "type": "STRING", "isEncrypted": true},
                    "Deleted": {"value": 0},
                    "List": {"type": "REFERENCE", "value": {"recordName": LIST, "action": "VALIDATE", "zoneID": zone}},
                }
            }});
            check(&ck.modify_records(&owner, vec![op]).await?)?;
            println!("seccion creada");
            id
        }
    };

    // 2. pertenencias: conservar las demas entradas
    let list = ck.lookup_records(&owner, &[LIST], &[MEMBERS, "ResolutionTokenMap"]).await?;
    check(&list)?;
    let list = &list["records"][0];
    let tag = list["recordChangeTag"].as_str().ok_or("lista sin etiqueta de cambio")?;
    let mut doc: Value = match list["fields"][MEMBERS]["value"]["downloadURL"].as_str() {
        Some(u) => reqwest::get(u.replace("${f}", "data")).await?.error_for_status()?.json().await?,
        None => json!({"minimumSupportedVersion": 20230430, "memberships": []}),
    };
    let now = apple_now()?;
    let entries = doc["memberships"].as_array_mut().ok_or("formato inesperado")?;
    entries.retain(|m| m["memberID"] != reminder.as_str());
    entries.push(json!({"memberID": reminder, "groupID": section, "modifiedOn": now}));
    let body = serde_json::to_vec(&doc)?;

    // 3. subir el archivo y enlazarlo
    let up = ck.post(&format!("{BASE}/assets/upload"), &json!({"zoneID": zone, "tokens": [
        {"recordName": LIST, "recordType": "List", "fieldName": MEMBERS}]})).await?;
    let url = up["tokens"][0]["url"].as_str().ok_or("sin direccion de subida")?;
    let receipt: Value = reqwest::Client::new().post(url).header("Content-Type", "text/plain")
        .body(body.clone()).send().await?.error_for_status()?.json().await?;
    let hash: String = Sha512::digest(&body).iter().map(|b| format!("{b:02x}")).collect();
    let tokens = bump(list["fields"]["ResolutionTokenMap"]["value"].as_str(), now)?;
    let op = json!({"operationType": "update", "record": {
        "recordType": "List", "recordName": LIST, "recordChangeTag": tag,
        "fields": {
            MEMBERS: {"type": "ASSETID", "value": receipt["singleFile"]},
            CHECKSUM: {"type": "STRING", "value": hash, "isEncrypted": true},
            "ResolutionTokenMap": {"type": "STRING", "value": tokens},
        }
    }});
    check(&ck.modify_records(&owner, vec![op]).await?)?;
    println!("recordatorio colocado en la seccion");
    Ok(())
}
