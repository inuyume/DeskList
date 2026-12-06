use serde::Serialize;
use serde_json::Value;
use std::{fs, io, path::Path};
use tauri::Manager;

#[derive(Serialize)]
pub struct LegacyStores {
    found: bool,
    primary: Option<Value>,
    backup: Option<Value>,
}

// None means absent; Some(Null) means a file exists but has no usable payload.
// Never open these with plugin-store: it can create/save files as a side effect.
fn read_payload(path: &Path) -> Result<Option<Value>, String> {
    match fs::read(path) {
        Ok(bytes) => {
            let mut store = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
            Ok(Some(
                store
                    .get_mut("appData")
                    .map(Value::take)
                    .unwrap_or_default(),
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("无法读取旧数据 {}：{e}", path.display())),
    }
}

#[tauri::command(async)]
pub fn read_legacy_stores(app: tauri::AppHandle) -> Result<LegacyStores, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let primary = read_payload(&dir.join("desklist.json"))?;
    let backup = read_payload(&dir.join("desklist.backup.json"))?;
    Ok(LegacyStores {
        found: primary.is_some() || backup.is_some(),
        primary,
        backup,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_store_payload_without_changing_the_legacy_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desklist.json");
        assert_eq!(read_payload(&path).unwrap(), None);
        assert!(!path.exists());
        let bytes = br#"{"appData":{"version":1}}"#;
        fs::write(&path, bytes).unwrap();
        assert_eq!(
            read_payload(&path).unwrap(),
            Some(serde_json::json!({"version": 1}))
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(read_payload(&path).unwrap(), Some(Value::Null));
        assert_eq!(fs::read(&path).unwrap(), [0xff]);
    }
}
