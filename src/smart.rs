//! SMART parsing on top of `smartctl --json`.
//!
//! smartmontools is available for Arch, Debian and Fedora. It usually needs
//! root, so the UI calls it through the privileged helper.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::model::{Smart, SmartAttribute};

pub fn read_smart(path: &Path) -> Result<Smart, String> {
    let output = Command::new("smartctl")
        .args(["-j", "-a"])
        .arg(path)
        .output()
        .map_err(|e| format!("failed to run smartctl: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim().is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(if stderr.trim().is_empty() {
            format!("smartctl exited with {}", output.status)
        } else {
            stderr.trim().to_string()
        });
    }
    let value: Value =
        serde_json::from_str(&stdout).map_err(|e| format!("failed to parse smartctl JSON: {e}"))?;
    Ok(parse_smart(&value, stdout.to_string()))
}

pub fn parse_smart(value: &Value, raw: String) -> Smart {
    let mut smart = Smart {
        model: text(value, &["model_name"]),
        serial: text(value, &["serial_number"]),
        protocol: text(value, &["device", "protocol"]),
        raw_json: raw,
        ..Default::default()
    };

    smart.passed = value
        .get("smart_status")
        .and_then(|v| v.get("passed"))
        .and_then(Value::as_bool);
    smart.temperature_c = number(value, &["temperature", "current"])
        .or_else(|| number(value, &["nvme_smart_health_information_log", "temperature"]));
    smart.power_on_hours = number(value, &["power_on_time", "hours"])
        .or_else(|| {
            number(
                value,
                &["nvme_smart_health_information_log", "power_on_hours"],
            )
        })
        .map(|v| v as u64);
    smart.power_cycles = number(value, &["power_cycle_count"])
        .or_else(|| {
            number(
                value,
                &["nvme_smart_health_information_log", "power_cycles"],
            )
        })
        .map(|v| v as u64);

    if let Some(used) = number(
        value,
        &["nvme_smart_health_information_log", "percentage_used"],
    ) {
        smart.wear_level = Some(used);
    }

    if let Some(attributes) = value
        .get("ata_smart_attributes")
        .and_then(|v| v.get("table"))
        .and_then(Value::as_array)
    {
        for attribute in attributes {
            let id = attribute.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
            let name = attribute
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let raw_value = attribute
                .get("raw")
                .and_then(|v| v.get("string"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    attribute
                        .get("raw")
                        .and_then(|v| v.get("value"))
                        .map(|v| v.to_string())
                })
                .unwrap_or_default();
            let parsed = SmartAttribute {
                id,
                name,
                value: attribute.get("value").and_then(Value::as_i64).unwrap_or(0),
                worst: attribute.get("worst").and_then(Value::as_i64).unwrap_or(0),
                threshold: attribute.get("thresh").and_then(Value::as_i64).unwrap_or(0),
                raw: raw_value,
            };
            if id == 5 {
                smart.reallocated = raw_number(&parsed.raw);
            }
            if id == 197 || id == 198 {
                smart.pending = smart.pending.or_else(|| raw_number(&parsed.raw));
            }
            smart.attributes.push(parsed);
        }
    }
    if let Some(media_errors) = number(
        value,
        &["nvme_smart_health_information_log", "media_errors"],
    ) {
        smart.reallocated = Some(media_errors as u64);
    }
    smart
}

fn text(value: &Value, path: &[&str]) -> String {
    let mut node = value;
    for key in path {
        match node.get(*key) {
            Some(next) => node = next,
            None => return String::new(),
        }
    }
    node.as_str().unwrap_or_default().to_string()
}

fn number(value: &Value, path: &[&str]) -> Option<f64> {
    let mut node = value;
    for key in path {
        node = node.get(*key)?;
    }
    node.as_f64()
        .or_else(|| node.as_i64().map(|v| v as f64))
        .or_else(|| node.as_u64().map(|v| v as f64))
}

fn raw_number(raw: &str) -> Option<u64> {
    raw.split_whitespace()
        .next()
        .and_then(|v| v.trim_matches(',').parse::<u64>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvme_shape() {
        let raw = r#"{
            "model_name": "WD PC SN540",
            "serial_number": "ABC",
            "device": {"protocol": "NVMe"},
            "smart_status": {"passed": true},
            "temperature": {"current": 41},
            "power_on_time": {"hours": 1234},
            "nvme_smart_health_information_log": {"percentage_used": 7, "media_errors": 0}
        }"#;
        let smart = parse_smart(&serde_json::from_str(raw).unwrap(), raw.to_string());
        assert_eq!(smart.model, "WD PC SN540");
        assert_eq!(smart.passed, Some(true));
        assert_eq!(smart.temperature_c, Some(41.0));
        assert_eq!(smart.wear_level, Some(7.0));
    }

    #[test]
    fn parses_ata_table() {
        let raw = r#"{
            "smart_status": {"passed": true},
            "ata_smart_attributes": {"table": [
                {"id": 5, "name": "Reallocated_Sector_Ct", "value": 100, "worst": 100, "thresh": 10, "raw": {"value": 0, "string": "0"}},
                {"id": 197, "name": "Current_Pending_Sector", "value": 100, "worst": 100, "thresh": 0, "raw": {"value": 2, "string": "2"}}
            ]}
        }"#;
        let smart = parse_smart(&serde_json::from_str(raw).unwrap(), raw.to_string());
        assert_eq!(smart.pending, Some(2));
        assert_eq!(smart.attributes.len(), 2);
    }
}
