//! File-level signature carving for recovery scans.
//!
//! This is deliberately a *carver*, not a filesystem driver: it finds file
//! headers, estimates the extent, and reports the block/cluster coordinates.
//! Names are generated (`Recovered_0001.jpg`); original directory names need a
//! filesystem-specific parser (roadmap).

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::path::Path;

use crate::model::{FileHit, FileScanReport};

pub const MAX_SCAN: u64 = 16 * 1024 * 1024 * 1024;
pub const MAX_HITS: usize = 2000;
const CHUNK: usize = 8 * 1024 * 1024;
const OVERLAP: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Jpeg,
    Png,
    Gif,
    Pdf,
    Zip,
    Rar,
    SevenZip,
    Elf,
    Sqlite,
    Mp3,
    Mp4,
    Bmp,
    Tiff,
    Webp,
    Wav,
    Gzip,
    Xz,
    Ogg,
    Flac,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Jpeg => "JPEG image",
            Kind::Png => "PNG image",
            Kind::Gif => "GIF image",
            Kind::Pdf => "PDF document",
            Kind::Zip => "ZIP / Office",
            Kind::Rar => "RAR archive",
            Kind::SevenZip => "7-Zip archive",
            Kind::Elf => "ELF executable",
            Kind::Sqlite => "SQLite database",
            Kind::Mp3 => "MP3 audio",
            Kind::Mp4 => "MP4 video",
            Kind::Bmp => "BMP image",
            Kind::Tiff => "TIFF image",
            Kind::Webp => "WebP image",
            Kind::Wav => "WAV audio",
            Kind::Gzip => "GZip stream",
            Kind::Xz => "XZ stream",
            Kind::Ogg => "OGG stream",
            Kind::Flac => "FLAC audio",
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
            Kind::Gif => "gif",
            Kind::Pdf => "pdf",
            Kind::Zip => "zip",
            Kind::Rar => "rar",
            Kind::SevenZip => "7z",
            Kind::Elf => "elf",
            Kind::Sqlite => "sqlite",
            Kind::Mp3 => "mp3",
            Kind::Mp4 => "mp4",
            Kind::Bmp => "bmp",
            Kind::Tiff => "tif",
            Kind::Webp => "webp",
            Kind::Wav => "wav",
            Kind::Gzip => "gz",
            Kind::Xz => "xz",
            Kind::Ogg => "ogg",
            Kind::Flac => "flac",
        }
    }

    fn magic(self) -> &'static [u8] {
        match self {
            Kind::Jpeg => &[0xFF, 0xD8, 0xFF],
            Kind::Png => &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
            Kind::Gif => b"GIF8",
            Kind::Pdf => b"%PDF-",
            Kind::Zip => b"PK\x03\x04",
            Kind::Rar => b"Rar!\x1A\x07",
            Kind::SevenZip => &[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C],
            Kind::Elf => &[0x7F, b'E', b'L', b'F'],
            Kind::Sqlite => b"SQLite format 3",
            Kind::Mp3 => b"ID3",
            Kind::Mp4 => b"ftyp",
            Kind::Bmp => b"BM",
            Kind::Tiff => &[b'I', b'I', 0x2A, 0x00],
            Kind::Webp => b"RIFF",
            Kind::Wav => b"RIFF",
            Kind::Gzip => &[0x1F, 0x8B],
            Kind::Xz => &[0xFD, b'7', b'z', b'X', b'Z', 0x00],
            Kind::Ogg => b"OggS",
            Kind::Flac => b"fLaC",
        }
    }
}

pub fn scan(path: &Path, start: u64, length: u64) -> Result<FileScanReport, String> {
    let length = length.min(MAX_SCAN);
    if length == 0 {
        return Err("scan length is zero".into());
    }
    let file = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let cluster_size = detect_cluster_size(&file, start);
    let mut report = FileScanReport {
        device: path.display().to_string(),
        start,
        length,
        cluster_size,
        ..Default::default()
    };
    let mut seen = HashSet::new();
    let mut position = 0u64;
    let mut index = 0usize;
    let mut buffer = vec![0u8; CHUNK + OVERLAP];
    while position < length {
        let take = ((length - position) as usize).min(CHUNK);
        let want = take + OVERLAP;
        let read = file
            .read_at(&mut buffer[..want], start + position)
            .map_err(|e| format!("read scan range: {e}"))?;
        if read == 0 {
            break;
        }
        let usable = take.min(read);
        for offset in 0..usable {
            if report.files.len() >= MAX_HITS {
                report.truncated = true;
                break;
            }
            let absolute = start + position + offset as u64;
            let Some(kind) = detect(&buffer[offset..read]) else {
                continue;
            };
            if !seen.insert(absolute) {
                continue;
            }
            let size = estimate_size(&file, absolute, kind);
            let preview_bytes = read_at_limited(&file, absolute, 96);
            let preview = printable(&preview_bytes);
            let signature: Vec<String> = buffer[offset..read]
                .iter()
                .take(8)
                .map(|byte| format!("{byte:02X}"))
                .collect();
            let entropy = entropy(&read_at_limited(&file, absolute, 512));
            index += 1;
            let size_value = size;
            report.files.push(FileHit {
                index,
                name: format!("Recovered_{index:04}.{}", kind.ext()),
                kind: kind.label().to_string(),
                extension: kind.ext().to_string(),
                offset: absolute,
                size: size_value,
                sector: absolute / 512,
                cluster: absolute.saturating_sub(start) / cluster_size.max(1),
                cluster_size,
                confidence: if size_value.is_some() {
                    "high".into()
                } else {
                    "medium".into()
                },
                preview,
                signature: signature.join(" "),
                entropy,
                method: "signature carve".into(),
            });
        }
        report.scanned_bytes += usable as u64;
        if report.truncated || read < want {
            break;
        }
        position += (take.saturating_sub(OVERLAP)) as u64;
    }
    // Give unknown-length hits a conservative extent up to the next hit.
    for i in 0..report.files.len() {
        if report.files[i].size.is_none() {
            if let Some(next) = report
                .files
                .get(i + 1)
                .map(|hit| hit.offset)
                .filter(|next| *next > report.files[i].offset)
            {
                report.files[i].size = Some((next - report.files[i].offset).min(64 << 20));
                report.files[i].confidence = "low".into();
            }
        }
    }
    report.files.sort_by_key(|hit| hit.offset);
    Ok(report)
}

fn detect(bytes: &[u8]) -> Option<Kind> {
    if bytes.len() < 4 {
        return None;
    }
    for kind in [
        Kind::Jpeg,
        Kind::Png,
        Kind::Gif,
        Kind::Pdf,
        Kind::Zip,
        Kind::Rar,
        Kind::SevenZip,
        Kind::Elf,
        Kind::Sqlite,
        Kind::Mp3,
        Kind::Bmp,
        Kind::Tiff,
        Kind::Gzip,
        Kind::Xz,
        Kind::Ogg,
        Kind::Flac,
    ] {
        if bytes.starts_with(kind.magic()) {
            return Some(kind);
        }
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Some(Kind::Mp4);
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" {
        if &bytes[8..12] == b"WEBP" {
            return Some(Kind::Webp);
        }
        if &bytes[8..12] == b"WAVE" {
            return Some(Kind::Wav);
        }
    }
    None
}

fn estimate_size(file: &std::fs::File, offset: u64, kind: Kind) -> Option<u64> {
    match kind {
        Kind::Jpeg => find_tail(file, offset, 16 << 20, &[0xFF, 0xD9]).map(|d| d + 2),
        Kind::Png => find_tail(file, offset, 16 << 20, b"IEND\xAE\x42\x60\x82").map(|d| d + 8),
        Kind::Pdf => find_tail(file, offset, 16 << 20, b"%%EOF").map(|d| d + 5),
        Kind::Zip => find_zip_size(file, offset),
        Kind::Sqlite => {
            let head = read_at_limited(file, offset, 32);
            if head.len() >= 32 {
                let page_size = u16::from_be_bytes([head[16], head[17]]) as u64;
                let pages = u32::from_be_bytes([head[28], head[29], head[30], head[31]]) as u64;
                let page_size = if page_size == 1 { 65536 } else { page_size };
                return Some(page_size * pages);
            }
            None
        }
        Kind::Mp3 => {
            let head = read_at_limited(file, offset, 10);
            if head.len() == 10 && &head[..3] == b"ID3" {
                let size = ((head[6] as u64 & 0x7F) << 21)
                    | ((head[7] as u64 & 0x7F) << 14)
                    | ((head[8] as u64 & 0x7F) << 7)
                    | (head[9] as u64 & 0x7F);
                return Some(size + 10);
            }
            None
        }
        Kind::Gif => find_tail(file, offset, 8 << 20, &[0x3B]).map(|d| d + 1),
        _ => None,
    }
}

fn find_zip_size(file: &std::fs::File, offset: u64) -> Option<u64> {
    let data = read_at_limited(file, offset, 32 << 20);
    let signature = b"PK\x05\x06";
    let mut index = data.len().checked_sub(22)?;
    loop {
        if data.get(index..index + 4) == Some(signature) {
            let comment =
                u16::from_le_bytes([*data.get(index + 20)?, *data.get(index + 21)?]) as usize;
            return Some((index + 22 + comment) as u64);
        }
        if index == 0 {
            break;
        }
        index -= 1;
    }
    None
}

fn find_tail(file: &std::fs::File, offset: u64, limit: u64, needle: &[u8]) -> Option<u64> {
    let data = read_at_limited(file, offset, limit as usize);
    data.windows(needle.len())
        .position(|window| window == needle)
        .map(|index| (index + needle.len()) as u64)
}

fn read_at_limited(file: &std::fs::File, offset: u64, length: usize) -> Vec<u8> {
    let mut buffer = vec![0u8; length];
    match file.read_at(&mut buffer, offset) {
        Ok(read) => {
            buffer.truncate(read);
            buffer
        }
        Err(_) => Vec::new(),
    }
}

fn detect_cluster_size(file: &std::fs::File, start: u64) -> u64 {
    let boot = read_at_limited(file, start, 4096);
    if boot.len() >= 512 {
        if &boot[3..7] == b"NTFS" {
            let sector = u16::from_le_bytes([boot[0x0B], boot[0x0C]]) as u64;
            let cluster = boot[0x0D] as u64;
            if sector > 0 && cluster > 0 {
                return sector * cluster;
            }
        }
        let sector = u16::from_le_bytes([boot[11], boot[12]]) as u64;
        let cluster = boot[13] as u64;
        if sector > 0 && cluster > 0 && sector <= 4096 {
            return sector * cluster;
        }
    }
    if boot.len() >= 1080 && boot[1080..1082] == [0x53, 0xEF] {
        let log = u32::from_le_bytes([boot[24], boot[25], boot[26], boot[27]]);
        return 1024u64 << log.min(6);
    }
    4096
}

fn printable(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| {
            if (0x20..=0x7E).contains(byte) {
                *byte as char
            } else if *byte == b'\n' || *byte == b'\r' || *byte == b'\t' {
                ' '
            } else {
                '.'
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    for byte in bytes {
        counts[*byte as usize] += 1;
    }
    let len = bytes.len() as f64;
    counts
        .iter()
        .filter(|count| **count > 0)
        .map(|count| {
            let p = *count as f64 / len;
            -p * p.log2()
        })
        .sum()
}

pub fn extract(path: &Path, offset: u64, length: u64, output: &Path) -> Result<u64, String> {
    if length == 0 {
        return Err("nothing to extract".into());
    }
    let source = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let parent_existed = output
        .parent()
        .map(|parent| parent.exists())
        .unwrap_or(true);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut target = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(output)
        .map_err(|e| format!("{}: {e}", output.display()))?;
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut done = 0u64;
    while done < length {
        let want = ((length - done) as usize).min(buffer.len());
        let read = source
            .read_at(&mut buffer[..want], offset + done)
            .map_err(|e| format!("read source: {e}"))?;
        if read == 0 {
            break;
        }
        target
            .write_all(&buffer[..read])
            .map_err(|e| format!("write output: {e}"))?;
        done += read as u64;
    }
    target.flush().map_err(|e| e.to_string())?;
    let _ = std::fs::set_permissions(output, std::os::unix::fs::PermissionsExt::from_mode(0o644));
    // pkexec exports the invoking uid; make the recovered file owned by the user.
    if let Ok(uid) = std::env::var("PKEXEC_UID") {
        if let Ok(uid) = uid.parse::<u32>() {
            let _ = std::os::unix::fs::chown(output, Some(uid), None);
            if !parent_existed {
                if let Some(parent) = output.parent() {
                    let _ = std::os::unix::fs::chown(parent, Some(uid), None);
                }
            }
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_with_signatures() -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("linhex-filescan-{unique}.img"));
        let mut data = vec![0u8; 512 * 1024];
        data[4096..4102].copy_from_slice(b"\xFF\xD8\xFF\xE0\x00\x10");
        let jfif = b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0";
        data[20000..20000 + jfif.len()].copy_from_slice(jfif);
        data[42000..42002].copy_from_slice(b"\xFF\xD9");
        data[65536..65544].copy_from_slice(b"\x89PNG\r\n\x1A\n");
        data[66000..66008].copy_from_slice(b"IEND\xAE\x42\x60\x82");
        std::fs::write(&path, &data).unwrap();
        path
    }

    #[test]
    fn carve_jpeg_and_png() {
        let path = image_with_signatures();
        let report = scan(&path, 0, 512 * 1024).unwrap();
        assert!(report.files.iter().any(|hit| hit.extension == "jpg"));
        assert!(report.files.iter().any(|hit| hit.extension == "png"));
        assert_eq!(report.cluster_size, 4096);
        let jpeg = report
            .files
            .iter()
            .find(|hit| hit.extension == "jpg")
            .unwrap();
        assert_eq!(jpeg.offset, 4096);
        assert_eq!(jpeg.sector, 8);
        assert_eq!(jpeg.cluster, 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn extraction_is_byte_identical() {
        let path = image_with_signatures();
        let output =
            std::env::temp_dir().join(format!("linhex-extract-{}.jpg", std::process::id()));
        let _ = std::fs::remove_file(&output);
        let data = std::fs::read(&path).unwrap();
        let bytes = extract(&path, 0, 4096, &output).unwrap();
        assert_eq!(bytes, 4096);
        let copied = std::fs::read(&output).unwrap();
        assert_eq!(copied.as_slice(), &data[..4096]);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(output);
    }

    #[test]
    fn detect_common_headers() {
        assert_eq!(detect(b"\xFF\xD8\xFF\xE0"), Some(Kind::Jpeg));
        assert_eq!(detect(b"\x89PNG\r\n\x1A\n"), Some(Kind::Png));
        assert_eq!(detect(b"%PDF-1.7"), Some(Kind::Pdf));
        assert_eq!(detect(b"PK\x03\x04"), Some(Kind::Zip));
        assert_eq!(detect(b"SQLite format 3\0"), Some(Kind::Sqlite));
        assert_eq!(detect(b"....ftypisom"), Some(Kind::Mp4));
    }
}
