//! Non-privileged disk discovery.
//!
//! Everything here comes from util-linux (`lsblk`, `df`), so the same code runs
//! on Arch, Debian and Fedora without linking against libblockdev or UDisks.

use std::collections::HashMap;
use std::process::Command;

use serde_json::Value;

use crate::model::{Disk, Partition, Usage};

const COLUMNS: &str = "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,UUID,PARTTYPE,PARTUUID,PARTLABEL,MOUNTPOINTS,MODEL,SERIAL,TRAN,ROTA,PTTYPE,PARTN";
const LEGACY_COLUMNS: &str =
    "NAME,PATH,SIZE,TYPE,FSTYPE,LABEL,UUID,PARTTYPE,PARTUUID,MOUNTPOINT,MODEL,SERIAL,TRAN,ROTA,PTTYPE,PARTN";

/// Enumerates physical disks and their partitions, plus mounted filesystem usage.
pub fn discover() -> Result<Vec<Disk>, String> {
    let json = lsblk_json(COLUMNS).or_else(|_| lsblk_json(LEGACY_COLUMNS))?;
    let usage = usage_map();
    let devices = json
        .get("blockdevices")
        .and_then(Value::as_array)
        .ok_or_else(|| "lsblk returned no blockdevices array".to_string())?;

    let mut disks = Vec::new();
    for device in devices {
        let name = str_field(device, "name");
        let kind = str_field(device, "type");
        if kind != "disk" {
            continue;
        }
        if name.starts_with("loop")
            || name.starts_with("zram")
            || name.starts_with("ram")
            || name.starts_with("sr")
        {
            continue;
        }
        let size = u64_field(device, "size");
        if size == 0 {
            continue;
        }

        let mut partitions = Vec::new();
        collect_partitions(device, &mut partitions);
        for part in &mut partitions {
            part.usage = usage
                .get(&part.path)
                .or_else(|| usage.get(part.path.trim_end_matches(|c: char| c.is_ascii_digit())))
                .cloned();
        }

        disks.push(Disk {
            name: name.clone(),
            path: non_empty(str_field(device, "path")).unwrap_or_else(|| format!("/dev/{name}")),
            size,
            model: str_field(device, "model").trim().to_string(),
            serial: str_field(device, "serial").trim().to_string(),
            transport: str_field(device, "tran").trim().to_string(),
            rotational: bool_field(device, "rota"),
            table_kind: str_field(device, "pttype"),
            partitions,
            smart: None,
        });
    }
    disks.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(disks)
}

fn lsblk_json(columns: &str) -> Result<Value, String> {
    let output = Command::new("lsblk")
        .args(["-J", "-b", "-o", columns])
        .output()
        .map_err(|e| format!("failed to run lsblk: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("failed to parse lsblk JSON: {e}"))
}

fn collect_partitions(node: &Value, out: &mut Vec<Partition>) {
    let Some(children) = node.get("children").and_then(Value::as_array) else {
        return;
    };
    for child in children {
        if str_field(child, "type") == "part" {
            let mountpoints = mountpoints_of(child);
            out.push(Partition {
                name: str_field(child, "name"),
                path: str_field(child, "path"),
                number: u64_field(child, "partn") as u32,
                size: u64_field(child, "size"),
                fstype: str_field(child, "fstype"),
                label: str_field(child, "label"),
                uuid: str_field(child, "uuid"),
                part_type: str_field(child, "parttype"),
                part_uuid: str_field(child, "partuuid"),
                part_label: str_field(child, "partlabel"),
                mountpoints,
                usage: None,
            });
        }
        // Extended partitions can contain logical partitions in lsblk's tree.
        collect_partitions(child, out);
    }
}

fn mountpoints_of(node: &Value) -> Vec<String> {
    if let Some(items) = node.get("mountpoints").and_then(Value::as_array) {
        return items
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
    }
    match node.get("mountpoint").and_then(Value::as_str) {
        Some(s) if !s.is_empty() => vec![s.to_string()],
        _ => Vec::new(),
    }
}

/// Maps `/dev/...` device paths to the usage of their first mounted filesystem.
fn usage_map() -> HashMap<String, Usage> {
    let Ok(output) = Command::new("df")
        .args(["-B1", "--output=source,size,used,avail,pcent,target"])
        .output()
    else {
        return HashMap::new();
    };
    if !output.status.success() {
        return HashMap::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut map: HashMap<String, Usage> = HashMap::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let mut source = fields[0];
        if let Some(idx) = source.find('[') {
            source = &source[..idx];
        }
        if !source.starts_with("/dev/") {
            continue;
        }
        let size = fields[1].parse::<u64>().unwrap_or(0);
        let used = fields[2].parse::<u64>().unwrap_or(0);
        let available = fields[3].parse::<u64>().unwrap_or(0);
        let percent = fields[4]
            .trim_end_matches('%')
            .parse::<f32>()
            .unwrap_or_else(|_| {
                if size > 0 {
                    used as f32 * 100.0 / size as f32
                } else {
                    0.0
                }
            });
        let target = fields[5..].join(" ");
        let candidate = Usage {
            size,
            used,
            available,
            percent,
            target: target.clone(),
        };
        match map.get(source) {
            Some(existing) if existing.target == "/" => {}
            Some(existing) if target != "/" && existing.size >= candidate.size => {}
            _ => {
                map.insert(source.to_string(), candidate);
            }
        }
    }
    map
}

fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn u64_field(value: &Value, key: &str) -> u64 {
    value
        .get(key)
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                .or_else(|| v.as_f64().map(|f| f as u64))
        })
        .unwrap_or(0)
}

fn bool_field(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn non_empty(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

/// Returns the unprivileged `/proc/mounts` entries as (source, target) pairs.
#[allow(dead_code)]
pub fn mounts() -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string("/proc/mounts") else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let source = fields.next()?.to_string();
            let target = fields.next()?.replace("\\040", " ");
            Some((source, target))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_runs() {
        // lsblk exists on every supported distribution; this also documents the
        // fact that discovery is deliberately unprivileged.
        let disks = discover().expect("discovery should work");
        assert!(!disks.is_empty(), "expected at least one disk");
        for disk in &disks {
            assert!(disk.path.starts_with("/dev/"));
        }
    }
}
