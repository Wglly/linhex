//! Shared data types for the LinHex UI and the privileged helper.

use std::time::{SystemTime, UNIX_EPOCH};

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct Disk {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub model: String,
    pub serial: String,
    pub transport: String,
    pub rotational: bool,
    pub table_kind: String,
    pub partitions: Vec<Partition>,
    pub smart: Option<Smart>,
}

impl Disk {
    pub fn label(&self) -> &str {
        if self.model.is_empty() {
            &self.name
        } else {
            &self.model
        }
    }

    pub fn used_bytes(&self) -> u64 {
        self.partitions.iter().map(|p| p.size).sum()
    }

    pub fn mounted(&self) -> bool {
        self.partitions.iter().any(|p| !p.mountpoints.is_empty())
    }

    pub fn partition(&self, number: u32) -> Option<&Partition> {
        self.partitions.iter().find(|p| p.number == number)
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct Partition {
    pub name: String,
    pub path: String,
    pub number: u32,
    pub size: u64,
    pub fstype: String,
    pub label: String,
    pub uuid: String,
    pub part_type: String,
    pub part_uuid: String,
    pub part_label: String,
    pub mountpoints: Vec<String>,
    pub usage: Option<Usage>,
}

impl Partition {
    pub fn fs_label(&self) -> &str {
        if self.fstype.is_empty() {
            "unformatted"
        } else {
            &self.fstype
        }
    }

    pub fn mounted(&self) -> bool {
        !self.mountpoints.is_empty()
    }

    pub fn mount_summary(&self) -> String {
        if self.mountpoints.is_empty() {
            return String::new();
        }
        self.mountpoints.join(", ")
    }

    pub fn usage_percent(&self) -> f32 {
        self.usage.as_ref().map(|u| u.percent).unwrap_or(0.0)
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct Usage {
    pub size: u64,
    pub used: u64,
    pub available: u64,
    pub percent: f32,
    pub target: String,
}

#[derive(Clone, Debug, Default)]
pub struct Smart {
    pub model: String,
    pub serial: String,
    pub protocol: String,
    pub passed: Option<bool>,
    pub temperature_c: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub reallocated: Option<u64>,
    pub pending: Option<u64>,
    pub wear_level: Option<f64>,
    pub attributes: Vec<SmartAttribute>,
    pub raw_json: String,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct SmartAttribute {
    pub id: u32,
    pub name: String,
    pub value: i64,
    pub worst: i64,
    pub threshold: i64,
    pub raw: String,
}

#[derive(Clone, Debug, Default)]
pub struct ScanCandidate {
    pub offset: u64,
    pub fs: String,
    pub size: Option<u64>,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub device: String,
    pub scanned_bytes: u64,
    pub candidates: Vec<ScanCandidate>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct TableInfo {
    pub kind: String,
    pub sector_size: u64,
    pub disk_size: u64,
    pub header_crc_ok: Option<bool>,
    pub entries_crc_ok: Option<bool>,
    pub entries: Vec<TableEntry>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct TableEntry {
    pub index: u32,
    pub start_lba: u64,
    pub end_lba: u64,
    pub sectors: u64,
    pub type_guid: String,
    pub type_name: String,
    pub unique_guid: String,
    pub name: String,
    pub attributes: u64,
    pub bootable: bool,
}

impl TableEntry {
    pub fn offset_bytes(&self, sector_size: u64) -> u64 {
        self.start_lba.saturating_mul(sector_size)
    }

    pub fn size_bytes(&self, sector_size: u64) -> u64 {
        self.sectors.saturating_mul(sector_size)
    }
}

/// Formats a byte count using binary units, the convention used by Linux tools.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

/// Compact variant for table cells: no space, one decimal at most.
pub fn format_bytes_short(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "K", "M", "G", "T", "P"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value >= 10.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Parses user input such as `512M`, `10 GiB`, `1T` or a plain byte count.
pub fn parse_size(input: &str) -> Result<u64, String> {
    let text = input.trim().replace(' ', "");
    if text.is_empty() {
        return Err("size is empty".into());
    }
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, suffix) = text.split_at(split);
    let value: f64 = number
        .parse()
        .map_err(|_| format!("invalid number in '{input}'"))?;
    if !value.is_finite() || value < 0.0 {
        return Err(format!("invalid size '{input}'"));
    }
    let multiplier: u64 = match suffix.to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        "t" | "tb" | "tib" => 1u64 << 40,
        "p" | "pb" | "pib" => 1u64 << 50,
        other => return Err(format!("unknown size unit '{other}'")),
    };
    let bytes = value * multiplier as f64;
    if bytes > u64::MAX as f64 {
        return Err("size is too large".into());
    }
    Ok(bytes as u64)
}

pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn time_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_parsing() {
        assert_eq!(parse_size("512M").unwrap(), 512 << 20);
        assert_eq!(parse_size("1 GiB").unwrap(), 1 << 30);
        assert_eq!(parse_size("1024").unwrap(), 1024);
        assert!(parse_size("12XB").is_err());
    }

    #[test]
    fn byte_formatting() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1024), "1.00 KiB");
        assert_eq!(format_bytes_short(1 << 30), "1.0 G");
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileHit {
    pub index: usize,
    pub name: String,
    pub kind: String,
    pub extension: String,
    pub offset: u64,
    pub size: Option<u64>,
    pub sector: u64,
    pub cluster: u64,
    pub cluster_size: u64,
    pub confidence: String,
    pub preview: String,
    pub signature: String,
    pub entropy: f64,
    pub method: String,
}

#[derive(Clone, Debug, Default)]
pub struct FileScanReport {
    pub device: String,
    pub start: u64,
    pub length: u64,
    pub scanned_bytes: u64,
    pub cluster_size: u64,
    pub files: Vec<FileHit>,
    pub truncated: bool,
    pub warnings: Vec<String>,
}
