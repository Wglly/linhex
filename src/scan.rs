//! Read-only lost-partition scanner.
//!
//! DiskGenius' headline feature is recovering deleted partitions. A full port of
//! its recovery engine is out of scope for this project, but the most useful
//! first step is a signature scan: locate filesystem superblocks/boot sectors
//! that are no longer referenced by the current partition table.
//!
//! Only the first and last regions of a disk are scanned by default. That keeps
//! the operation quick and bounded while still finding the common cases (a
//! deleted partition at the start, or a backup superblock near the end).

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::model::{ScanCandidate, ScanReport};
use crate::table;

const CHUNK: u64 = 4 * 1024 * 1024;
const HEAD_LIMIT: u64 = 256 * 1024 * 1024;
const TAIL_LIMIT: u64 = 128 * 1024 * 1024;
const MAX_CANDIDATES: usize = 64;

pub fn scan(path: &Path, limit_mb: Option<u64>) -> Result<ScanReport, String> {
    let size =
        table::device_size(path).ok_or_else(|| "cannot determine device size".to_string())?;
    let head = limit_mb
        .map(|mb| mb.saturating_mul(1024 * 1024))
        .unwrap_or(HEAD_LIMIT)
        .min(size);
    let tail = if size > head {
        TAIL_LIMIT.min(size - head)
    } else {
        0
    };

    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let mut warnings = Vec::new();
    let mut scanned = 0u64;

    scan_range(
        &mut file,
        0,
        head,
        &mut candidates,
        &mut seen,
        &mut warnings,
    )?;
    scanned += head;
    if tail > 0 {
        let start = size - tail;
        scan_range(
            &mut file,
            start,
            tail,
            &mut candidates,
            &mut seen,
            &mut warnings,
        )?;
        scanned += tail;
    }

    candidates.sort_by_key(|c| c.offset);
    candidates.truncate(MAX_CANDIDATES);
    Ok(ScanReport {
        device: path.display().to_string(),
        scanned_bytes: scanned,
        candidates,
        warnings,
    })
}

fn scan_range(
    file: &mut File,
    base: u64,
    length: u64,
    out: &mut Vec<ScanCandidate>,
    seen: &mut HashSet<(String, u64)>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let mut offset = 0u64;
    while offset < length && out.len() < MAX_CANDIDATES {
        let take = CHUNK.min(length - offset);
        let mut buffer = vec![0u8; take as usize];
        file.seek(SeekFrom::Start(base + offset))
            .map_err(|e| format!("seek: {e}"))?;
        if let Err(e) = file.read_exact(&mut buffer) {
            warnings.push(format!("read at offset {}: {e}", base + offset));
            break;
        }
        scan_chunk(base + offset, &buffer, out, seen);
        offset += take;
    }
    Ok(())
}

fn scan_chunk(
    base: u64,
    buffer: &[u8],
    out: &mut Vec<ScanCandidate>,
    seen: &mut HashSet<(String, u64)>,
) {
    // Boot-sector signatures every 512 bytes.
    let mut i = 0usize;
    while i + 512 <= buffer.len() {
        let sec = &buffer[i..i + 512];
        let abs = base + i as u64;
        if &sec[3..11] == b"NTFS    " {
            let bps = u16::from_le_bytes([sec[0x0B], sec[0x0C]]) as u64;
            let total = u64::from_le_bytes(sec[0x28..0x30].try_into().unwrap());
            if (512..=4096).contains(&bps) && bps.is_power_of_two() {
                push(
                    out,
                    seen,
                    abs,
                    "NTFS",
                    Some(total.saturating_mul(bps)),
                    "NTFS boot sector",
                );
            }
        }
        let jump = sec[0] == 0xEB || sec[0] == 0xE9;
        if jump && &sec[0x52..0x5A] == b"FAT32   " {
            let bps = u16::from_le_bytes([sec[0x0B], sec[0x0C]]) as u64;
            let total = u32::from_le_bytes(sec[0x20..0x24].try_into().unwrap()) as u64;
            if bps.is_power_of_two() && bps >= 512 {
                push(
                    out,
                    seen,
                    abs,
                    "FAT32",
                    Some(total.saturating_mul(bps)),
                    "FAT32 boot sector",
                );
            }
        }
        if &sec[3..11] == b"EXFAT   " {
            let bps_shift = sec[0x6C] as u64;
            let total = u64::from_le_bytes(sec[0x58..0x60].try_into().unwrap());
            if bps_shift < 16 {
                push(
                    out,
                    seen,
                    abs,
                    "exFAT",
                    Some(total.saturating_mul(1u64 << bps_shift)),
                    "exFAT boot sector",
                );
            }
        }
        if &sec[0..4] == b"XFSB" {
            let block = u32::from_be_bytes(sec[0x04..0x08].try_into().unwrap()) as u64;
            let blocks = u64::from_be_bytes(sec[0x08..0x10].try_into().unwrap());
            if block.is_power_of_two() && block >= 512 && blocks > 0 {
                push(
                    out,
                    seen,
                    abs,
                    "XFS",
                    Some(block.saturating_mul(blocks)),
                    "XFS superblock",
                );
            }
        }
        if &sec[0..4] == b"LUKS" && sec[4] == 0xBA && sec[5] == 0xBE {
            push(out, seen, abs, "LUKS", None, "LUKS encrypted volume header");
        }
        i += 512;
    }

    // ext superblocks sit at 1024 + n * block size.
    let mut i = 1024usize;
    while i + 64 <= buffer.len() {
        let sb = &buffer[i..i + 64];
        if sb[56] == 0x53 && sb[57] == 0xEF {
            let inodes = u32::from_le_bytes(sb[0..4].try_into().unwrap());
            let blocks = u32::from_le_bytes(sb[4..8].try_into().unwrap()) as u64;
            let log_block = u32::from_le_bytes(sb[24..28].try_into().unwrap());
            if inodes > 0 && blocks > 0 && log_block <= 6 {
                let block_size = 1024u64 << log_block;
                push(
                    out,
                    seen,
                    base + i as u64 - 1024,
                    "ext2/3/4",
                    Some(blocks.saturating_mul(block_size)),
                    "ext superblock",
                );
            }
        }
        i += 4096;
    }

    // btrfs superblocks are 64 KiB aligned and carry their magic at +0x40.
    let mut i = 0usize;
    while i + 0x50 <= buffer.len() {
        let sb = &buffer[i..i + 0x50];
        if &sb[0x40..0x48] == b"_BHRfS_M" {
            let total = u64::from_le_bytes(sb[0x70..0x78].try_into().unwrap());
            push(
                out,
                seen,
                base + i as u64,
                "Btrfs",
                if total > 0 { Some(total) } else { None },
                "Btrfs superblock",
            );
        }
        i += 65536;
    }
}

fn push(
    out: &mut Vec<ScanCandidate>,
    seen: &mut HashSet<(String, u64)>,
    offset: u64,
    fs: &str,
    size: Option<u64>,
    detail: &str,
) {
    if out.len() >= MAX_CANDIDATES {
        return;
    }
    // Backup superblocks repeat every few MiB; keep one candidate per MiB and fs.
    let bucket = offset / (1024 * 1024);
    if !seen.insert((fs.to_string(), bucket)) {
        return;
    }
    out.push(ScanCandidate {
        offset,
        fs: fs.to_string(),
        size: size.filter(|s| *s > 0),
        detail: detail.to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_ntfs_boot_sector() {
        let path = std::env::temp_dir().join("linhex-scan-ntfs.img");
        let mut image = vec![0u8; 4096];
        image[3..11].copy_from_slice(b"NTFS    ");
        image[0x0B..0x0D].copy_from_slice(&512u16.to_le_bytes());
        image[0x28..0x30].copy_from_slice(&8192u64.to_le_bytes());
        std::fs::write(&path, &image).unwrap();
        let report = scan(&path, Some(1)).unwrap();
        assert!(report.candidates.iter().any(|c| c.fs == "NTFS"));
        let _ = std::fs::remove_file(path);
    }
}
