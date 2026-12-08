//! Versioned persistent application settings with forward-safe loading and migrations.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const ALLOWED_THRESHOLDS: [u8; 4] = [10, 15, 20, 30];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickPanelExpanded {
    pub eq: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub schema_version: u32,
    pub show_connect_card: bool,
    pub offer_pairing: bool,
    pub low_battery_alert: bool,
    pub low_battery_threshold: u8,
    pub noise_shortcut: bool,
    pub release_when_idle: bool,
    pub known_device_address: Option<u64>,
    pub quick_panel_expanded: QuickPanelExpanded,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            show_connect_card: true,
            offer_pairing: true,
            low_battery_alert: true,
            low_battery_threshold: 20,
            noise_shortcut: false,
            release_when_idle: true,
            known_device_address: None,
            quick_panel_expanded: QuickPanelExpanded::default(),
        }
    }
}

/// Snaps any battery alert threshold to the closest supported preset (`10 | 15 | 20 | 30`).
pub fn sanitize_threshold(value: u8) -> u8 {
    // Check `20` first so exact ties (e.g. 25) resolve toward the default threshold.
    [20u8, 10, 15, 30]
        .into_iter()
        .min_by_key(|&candidate| value.abs_diff(candidate))
        .unwrap_or(20)
}

fn migrate_v0_to_v1(raw: &mut Value) {
    let Some(obj) = raw.as_object_mut() else {
        *raw = json!({ "schemaVersion": 1 });
        return;
    };
    obj.insert("schemaVersion".into(), json!(1));
    obj.entry("showConnectCard").or_insert_with(|| json!(true));
    obj.entry("offerPairing").or_insert_with(|| json!(true));
    obj.entry("lowBatteryAlert").or_insert_with(|| json!(true));
    obj.entry("lowBatteryThreshold").or_insert_with(|| json!(20));
    obj.entry("noiseShortcut").or_insert_with(|| json!(false));
    obj.entry("releaseWhenIdle").or_insert_with(|| json!(true));
    obj.entry("knownDeviceAddress").or_insert(Value::Null);
    obj.entry("quickPanelExpanded")
        .or_insert_with(|| json!({ "eq": false }));
}

/// Migrates a parsed JSON `Value` through sequential schema upgrades without losing known keys.
pub fn migrate(mut raw: Value) -> Settings {
    let mut version = raw
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;

    while version < CURRENT_SCHEMA_VERSION {
        match version {
            0 => {
                migrate_v0_to_v1(&mut raw);
                version = 1;
            }
            _ => break,
        }
    }

    let mut parsed: Settings = serde_json::from_value(raw).unwrap_or_default();
    parsed.low_battery_threshold = sanitize_threshold(parsed.low_battery_threshold);
    parsed
}

impl Settings {
    /// Loads settings from disk. Corrupt JSON is backed up to `*.corrupt.json`;
    /// newer `schemaVersion` files are loaded non-destructively without overwriting.
    pub fn load(path: &Path) -> Self {
        let Ok(raw_text) = fs::read_to_string(path) else {
            return Self::default();
        };

        match serde_json::from_str::<Value>(&raw_text) {
            Ok(value) => migrate(value),
            Err(err) => {
                let backup = path.with_extension("corrupt.json");
                let _ = fs::copy(path, &backup);
                crate::log!("Corrupt settings at {} ({}); backed up to {}", path.display(), err, backup.display());
                Self::default()
            }
        }
    }

    /// Saves settings atomically via a temporary sibling file.
    pub fn save(&self, path: &Path) {
        let mut to_save = self.clone();
        to_save.schema_version = CURRENT_SCHEMA_VERSION;
        to_save.low_battery_threshold = sanitize_threshold(to_save.low_battery_threshold);

        let Some(parent) = path.parent() else {
            return;
        };
        if let Err(err) = fs::create_dir_all(parent) {
            crate::log!("Failed creating settings dir {}: {err}", parent.display());
            return;
        }
        let Ok(json) = serde_json::to_string_pretty(&to_save) else {
            return;
        };

        let tmp = path.with_extension("json.tmp");
        if let Err(err) = fs::write(&tmp, json) {
            crate::log!("Failed writing temporary settings {}: {err}", tmp.display());
            return;
        }

        if let Err(err) = fs::rename(&tmp, path) {
            // Older/locked Windows filesystems may reject renaming over an existing file.
            let _ = fs::remove_file(path);
            if let Err(err2) = fs::rename(&tmp, path) {
                crate::log!("Failed replacing settings {} ({err}; retry: {err2})", path.display());
                let _ = fs::remove_file(&tmp);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("xm4-settings-test-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_round_trip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("settings.json");

        let original = Settings {
            show_connect_card: false,
            offer_pairing: true,
            low_battery_alert: false,
            low_battery_threshold: 15,
            noise_shortcut: true,
            release_when_idle: false,
            known_device_address: Some(0x8099_E7F7_369C),
            quick_panel_expanded: QuickPanelExpanded { eq: true },
            ..Settings::default()
        };
        original.save(&path);

        let loaded = Settings::load(&path);
        assert_eq!(loaded, original);
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v0_legacy_file_migration() {
        let raw = json!({
            "showConnectCard": false,
            "finish": "silver",
            "noiseShortcut": true
        });
        let migrated = migrate(raw);
        assert_eq!(migrated.schema_version, 1);
        assert!(!migrated.show_connect_card);
        assert!(migrated.noise_shortcut);
        assert!(migrated.release_when_idle);
        assert!(migrated.offer_pairing);
        assert_eq!(migrated.low_battery_threshold, 20);
        assert_eq!(migrated.known_device_address, None);
    }

    #[test]
    fn future_schema_loads_non_destructively() {
        let dir = temp_dir("future");
        let path = dir.join("settings.json");
        let future_json = r#"{
  "schemaVersion": 99,
  "lowBatteryThreshold": 10,
  "someFutureSetting": { "nested": true }
}"#;
        fs::write(&path, future_json).unwrap();

        let loaded = Settings::load(&path);
        assert_eq!(loaded.schema_version, 99);
        assert_eq!(loaded.low_battery_threshold, 10);

        // File on disk must remain untouched (non-destructive load).
        let still_on_disk = fs::read_to_string(&path).unwrap();
        assert!(still_on_disk.contains("\"schemaVersion\": 99"));
        assert!(still_on_disk.contains("\"someFutureSetting\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_json_backs_up_and_returns_default() {
        let dir = temp_dir("corrupt");
        let path = dir.join("settings.json");
        let broken = "{ not valid json !!!";
        fs::write(&path, broken).unwrap();

        let loaded = Settings::load(&path);
        assert_eq!(loaded, Settings::default());

        let backup = path.with_extension("corrupt.json");
        assert!(backup.exists(), "expected corrupt settings backup");
        assert_eq!(fs::read_to_string(&backup).unwrap(), broken);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_threshold_snaps_to_allowed_presets() {
        assert_eq!(sanitize_threshold(0), 10);
        assert_eq!(sanitize_threshold(12), 10);
        assert_eq!(sanitize_threshold(14), 15);
        assert_eq!(sanitize_threshold(19), 20);
        assert_eq!(sanitize_threshold(25), 20);
        assert_eq!(sanitize_threshold(27), 30);
        assert_eq!(sanitize_threshold(99), 30);

        let migrated = migrate(json!({ "schemaVersion": 1, "lowBatteryThreshold": 14 }));
        assert_eq!(migrated.low_battery_threshold, 15);
    }
}
