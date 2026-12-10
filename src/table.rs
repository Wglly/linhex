//! Small, dependency-free GPT/MBR reader.
//!
//! The parser is read-only and intentionally conservative: a broken checksum is
//! reported instead of being hidden, and malformed entries are skipped with a
//! warning. It is also used by the integration tests against synthetic images.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::model::{TableEntry, TableInfo};

pub fn sector_size(path: &Path) -> u64 {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let sys = format!("/sys/class/block/{name}/queue/logical_block_size");
        if let Ok(text) = std::fs::read_to_string(sys) {
            if let Ok(value) = text.trim().parse::<u64>() {
                if value >= 512 {
                    return value;
                }
            }
        }
    }
    512
}

pub fn device_size(path: &Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_file() {
        return Some(meta.len());
    }
    let name = path.file_name()?.to_str()?;
    let sys = format!("/sys/class/block/{name}/size");
    let sectors = std::fs::read_to_string(sys)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(sectors.saturating_mul(512))
}

/// Reads the partition table of a disk (or a disk image).
pub fn read_table(path: &Path) -> Result<TableInfo, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let sector = sector_size(path);
    let disk_size = device_size(path).unwrap_or(0);
    let mut mbr = vec![0u8; 512];
    file.read_exact(&mut mbr)
        .map_err(|e| format!("read MBR: {e}"))?;
    if mbr[510] != 0x55 || mbr[511] != 0xAA {
        return Ok(TableInfo {
            kind: "none".into(),
            sector_size: sector,
            disk_size,
            warnings: vec!["No MBR signature at LBA 0".into()],
            ..Default::default()
        });
    }

    let protective = (0..4).any(|i| {
        let offset = 446 + i * 16;
        mbr[offset + 4] == 0xEE
    });

    if protective {
        match read_gpt(&mut file, sector, disk_size) {
            Ok(info) => return Ok(info),
            Err(err) => {
                return Ok(TableInfo {
                    kind: "gpt".into(),
                    sector_size: sector,
                    disk_size,
                    warnings: vec![format!(
                        "Protective MBR found, but GPT is unreadable: {err}"
                    )],
                    ..Default::default()
                });
            }
        }
    }

    Ok(read_mbr(&mbr, sector, disk_size))
}

fn read_mbr(mbr: &[u8], sector: u64, disk_size: u64) -> TableInfo {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    for index in 0..4 {
        let offset = 446 + index * 16;
        let status = mbr[offset];
        let kind = mbr[offset + 4];
        let start_lba = u32::from_le_bytes(mbr[offset + 8..offset + 12].try_into().unwrap()) as u64;
        let sectors = u32::from_le_bytes(mbr[offset + 12..offset + 16].try_into().unwrap()) as u64;
        if kind == 0 || sectors == 0 {
            continue;
        }
        if matches!(kind, 0x05 | 0x0F | 0x85) {
            warnings.push(format!(
                "Extended partition {} is present; logical partitions are not expanded in this view.",
                index + 1
            ));
        }
        let end_lba = start_lba.saturating_add(sectors).saturating_sub(1);
        entries.push(TableEntry {
            index: index as u32 + 1,
            start_lba,
            end_lba,
            sectors,
            type_guid: format!("0x{kind:02X}"),
            type_name: mbr_type_name(kind).to_string(),
            unique_guid: String::new(),
            name: String::new(),
            attributes: 0,
            bootable: status == 0x80,
        });
    }
    TableInfo {
        kind: "dos".into(),
        sector_size: sector,
        disk_size,
        entries,
        warnings,
        ..Default::default()
    }
}

fn read_gpt(file: &mut File, sector: u64, disk_size: u64) -> Result<TableInfo, String> {
    file.seek(SeekFrom::Start(sector))
        .map_err(|e| format!("seek GPT header: {e}"))?;
    let mut header = [0u8; 92];
    file.read_exact(&mut header)
        .map_err(|e| format!("read GPT header: {e}"))?;
    if &header[0..8] != b"EFI PART" {
        return Err("missing 'EFI PART' signature".into());
    }
    let header_size = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
    if !(92..=512).contains(&header_size) {
        return Err(format!("implausible GPT header size {header_size}"));
    }
    let stored_crc = u32::from_le_bytes(header[16..20].try_into().unwrap());
    let mut crc_header = header[..header_size].to_vec();
    crc_header[16..20].fill(0);
    let header_crc_ok = crc32(&crc_header) == stored_crc;

    let entries_lba = u64::from_le_bytes(header[72..80].try_into().unwrap());
    let entry_count = u32::from_le_bytes(header[80..84].try_into().unwrap()) as usize;
    let entry_size = u32::from_le_bytes(header[84..88].try_into().unwrap()) as usize;
    let entries_crc = u32::from_le_bytes(header[88..92].try_into().unwrap());
    if entry_count == 0 || entry_size < 128 || entry_count > 4096 {
        return Err(format!(
            "implausible GPT entry table: {entry_count} entries of {entry_size} bytes"
        ));
    }

    let mut warnings = Vec::new();
    if !header_crc_ok {
        warnings.push("GPT header CRC32 mismatch; values shown as stored".into());
    }
    if entries_lba == 0 || entries_lba > disk_size / sector + 1 {
        warnings.push(format!(
            "GPT entry table LBA {entries_lba} is outside the disk"
        ));
    }
    file.seek(SeekFrom::Start(entries_lba.saturating_mul(sector)))
        .map_err(|e| format!("seek GPT entries: {e}"))?;
    let total = entry_count.saturating_mul(entry_size);
    let mut raw = vec![0u8; total];
    file.read_exact(&mut raw)
        .map_err(|e| format!("read GPT entries: {e}"))?;
    let entries_crc_ok = crc32(&raw) == entries_crc;
    if !entries_crc_ok {
        warnings.push("GPT entry table CRC32 mismatch; values shown as stored".into());
    }

    let mut entries = Vec::new();
    for index in 0..entry_count {
        let offset = index * entry_size;
        let slice = &raw[offset..offset + entry_size];
        let type_guid = guid_string(&slice[0..16]);
        if type_guid == "00000000-0000-0000-0000-000000000000" {
            continue;
        }
        let unique_guid = guid_string(&slice[16..32]);
        let first_lba = u64::from_le_bytes(slice[32..40].try_into().unwrap());
        let last_lba = u64::from_le_bytes(slice[40..48].try_into().unwrap());
        let attributes = u64::from_le_bytes(slice[48..56].try_into().unwrap());
        let name = utf16le_name(&slice[56..entry_size.min(128)]);
        entries.push(TableEntry {
            index: index as u32 + 1,
            start_lba: first_lba,
            end_lba: last_lba,
            sectors: last_lba.saturating_add(1).saturating_sub(first_lba),
            type_name: gpt_type_name(&type_guid).to_string(),
            type_guid,
            unique_guid,
            name,
            attributes,
            bootable: false,
        });
    }

    Ok(TableInfo {
        kind: "gpt".into(),
        sector_size: sector,
        disk_size,
        header_crc_ok: Some(header_crc_ok),
        entries_crc_ok: Some(entries_crc_ok),
        entries,
        warnings,
    })
}

fn utf16le_name(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn guid_string(bytes: &[u8]) -> String {
    if bytes.len() < 16 {
        return String::new();
    }
    let a = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let b = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
    let c = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
    format!(
        "{a:08X}-{b:04X}-{c:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn gpt_type_name(guid: &str) -> &'static str {
    match guid {
        "0FC63DAF-8483-4772-8E79-3D69D8477DE4" => "Linux filesystem",
        "0657FD6D-A4AB-43C4-84E5-0933C84B4F4F" => "Linux swap",
        "E6D6D379-F507-44C2-A23C-238F2A3DF928" => "Linux LVM",
        "A19D880F-05FC-4D3B-A006-743F0F84911E" => "Linux RAID",
        "21686148-6449-6E6F-744E-656564454649" => "BIOS boot",
        "C12A7328-F81F-11D2-BA4B-00A0C93EC93B" => "EFI system",
        "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7" => "Microsoft basic data",
        "E3C9E316-0B5C-4DB8-817D-F92DF00215AE" => "Microsoft reserved",
        "DE94BBA4-06D1-4D40-A16A-BFD50179D6AC" => "Windows recovery",
        "5808C8AA-7E8F-42E0-85D2-E1E90434CFB3" => "Windows LDM metadata",
        "48465300-0000-11AA-AA11-00306543ECAC" => "Apple HFS+",
        "7C3457EF-0000-11AA-AA11-00306543ECAC" => "Apple APFS",
        "FE3A2A5D-4F32-41A7-B725-ACCC3285A309" => "ChromeOS kernel",
        "3CB8E202-3B7E-47DD-8A3C-7FF2A13CFCEC" => "ChromeOS root",
        _ => "Unknown",
    }
}

fn mbr_type_name(kind: u8) -> &'static str {
    match kind {
        0x01 => "FAT12",
        0x04 => "FAT16 <32M",
        0x05 => "Extended",
        0x06 => "FAT16",
        0x07 => "NTFS / exFAT",
        0x0B => "FAT32",
        0x0C => "FAT32 LBA",
        0x0E => "FAT16 LBA",
        0x0F => "Extended LBA",
        0x82 => "Linux swap",
        0x83 => "Linux",
        0x85 => "Linux extended",
        0x8E => "Linux LVM",
        0xA5 => "FreeBSD",
        0xAF => "HFS / HFS+",
        0xEE => "GPT protective",
        0xEF => "EFI system",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_decoding() {
        let bytes = [
            0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E,
            0xC9, 0x3B,
        ];
        assert_eq!(guid_string(&bytes), "C12A7328-F81F-11D2-BA4B-00A0C93EC93B");
    }

    #[test]
    fn crc32_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn empty_image_is_not_a_table() {
        let path = std::env::temp_dir().join("linhex-empty.img");
        std::fs::write(&path, vec![0u8; 4096]).unwrap();
        let table = read_table(&path).unwrap();
        assert_eq!(table.kind, "none");
        let _ = std::fs::remove_file(path);
    }
}
