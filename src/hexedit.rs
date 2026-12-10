//! Hex editor document model: edits, undo, search, transforms and checksums.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use md5::{Digest as _, Md5};
use sha2::Sha256;

pub const MAX_FILE_SIZE: u64 = 256 * 1024 * 1024;
const UNDO_LIMIT: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditMode {
    Hex,
    Ascii,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Xor,
    Add,
    Sub,
    Rol,
    Ror,
    Shl,
    Shr,
    Not,
    Neg,
    ReverseBits,
    SwapNibbles,
    Swap2,
    Swap4,
    Swap8,
    Reverse,
}

impl Op {
    pub const ALL: &'static [Op] = &[
        Op::Xor,
        Op::Add,
        Op::Sub,
        Op::Rol,
        Op::Ror,
        Op::Shl,
        Op::Shr,
        Op::Not,
        Op::Neg,
        Op::ReverseBits,
        Op::SwapNibbles,
        Op::Swap2,
        Op::Swap4,
        Op::Swap8,
        Op::Reverse,
    ];

    pub fn label(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Op::Xor, true) => "XOR 异或",
            (Op::Xor, false) => "XOR",
            (Op::Add, true) => "ADD 加",
            (Op::Add, false) => "ADD",
            (Op::Sub, true) => "SUB 减",
            (Op::Sub, false) => "SUB",
            (Op::Rol, true) => "ROL 循环左移",
            (Op::Rol, false) => "ROL",
            (Op::Ror, true) => "ROR 循环右移",
            (Op::Ror, false) => "ROR",
            (Op::Shl, true) => "SHL 左移",
            (Op::Shl, false) => "SHL",
            (Op::Shr, true) => "SHR 右移",
            (Op::Shr, false) => "SHR",
            (Op::Not, true) => "NOT 取反",
            (Op::Not, false) => "NOT",
            (Op::Neg, true) => "NEG 取负",
            (Op::Neg, false) => "NEG",
            (Op::ReverseBits, true) => "位反转",
            (Op::ReverseBits, false) => "Reverse bits",
            (Op::SwapNibbles, true) => "半字节交换",
            (Op::SwapNibbles, false) => "Swap nibbles",
            (Op::Swap2, true) => "2 字节交换",
            (Op::Swap2, false) => "Swap 16-bit",
            (Op::Swap4, true) => "4 字节交换",
            (Op::Swap4, false) => "Swap 32-bit",
            (Op::Swap8, true) => "8 字节交换",
            (Op::Swap8, false) => "Swap 64-bit",
            (Op::Reverse, true) => "整体反转",
            (Op::Reverse, false) => "Reverse bytes",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Utf8ToUtf16Le,
    Utf8ToUtf16Be,
    Utf16LeToUtf8,
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
    HexToBytes,
    BytesToHex,
    Rot13,
}

impl Encoding {
    pub const ALL: &'static [Encoding] = &[
        Encoding::Utf8ToUtf16Le,
        Encoding::Utf8ToUtf16Be,
        Encoding::Utf16LeToUtf8,
        Encoding::Base64Encode,
        Encoding::Base64Decode,
        Encoding::UrlEncode,
        Encoding::UrlDecode,
        Encoding::HexToBytes,
        Encoding::BytesToHex,
        Encoding::Rot13,
    ];

    pub fn label(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Encoding::Utf8ToUtf16Le, true) => "UTF-8 → UTF-16LE",
            (Encoding::Utf8ToUtf16Le, false) => "UTF-8 → UTF-16LE",
            (Encoding::Utf8ToUtf16Be, true) => "UTF-8 → UTF-16BE",
            (Encoding::Utf8ToUtf16Be, false) => "UTF-8 → UTF-16BE",
            (Encoding::Utf16LeToUtf8, true) => "UTF-16LE → UTF-8",
            (Encoding::Utf16LeToUtf8, false) => "UTF-16LE → UTF-8",
            (Encoding::Base64Encode, true) => "Base64 编码",
            (Encoding::Base64Encode, false) => "Base64 encode",
            (Encoding::Base64Decode, true) => "Base64 解码",
            (Encoding::Base64Decode, false) => "Base64 decode",
            (Encoding::UrlEncode, true) => "URL 编码",
            (Encoding::UrlEncode, false) => "URL encode",
            (Encoding::UrlDecode, true) => "URL 解码",
            (Encoding::UrlDecode, false) => "URL decode",
            (Encoding::HexToBytes, true) => "十六进制文本 → 字节",
            (Encoding::HexToBytes, false) => "Hex text → bytes",
            (Encoding::BytesToHex, true) => "字节 → 十六进制文本",
            (Encoding::BytesToHex, false) => "Bytes → hex text",
            (Encoding::Rot13, true) => "ROT13",
            (Encoding::Rot13, false) => "ROT13",
        }
    }
}

struct Change {
    at: usize,
    removed: Vec<u8>,
    inserted: Vec<u8>,
}

pub struct HexDoc {
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub cursor: usize,
    pub anchor: Option<usize>,
    pub nibble: Option<u8>,
    pub mode: EditMode,
    pub dirty: bool,
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl HexDoc {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !meta.file_type().is_file() {
            return Err(format!(
                "{} is not a regular file; image the device first and open the .img",
                path.display()
            ));
        }
        if meta.len() > MAX_FILE_SIZE {
            return Err(format!(
                "{} is {}; the editor caps files at 256 MiB",
                path.display(),
                crate::model::format_bytes(meta.len())
            ));
        }
        let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self::from_data(path.to_path_buf(), data))
    }

    pub fn from_data(path: PathBuf, data: Vec<u8>) -> Self {
        Self {
            path,
            data,
            cursor: 0,
            anchor: None,
            nibble: None,
            mode: EditMode::Hex,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if self.data.is_empty() {
            return None;
        }
        let cursor = self.cursor.min(self.data.len().saturating_sub(1));
        if anchor == cursor {
            return None;
        }
        Some((anchor.min(cursor), anchor.max(cursor) + 1))
    }

    pub fn selection_len(&self) -> usize {
        self.selection().map(|(a, b)| b - a).unwrap_or(1)
    }

    pub fn set_cursor(&mut self, index: usize, extend: bool) {
        if self.data.is_empty() {
            self.cursor = 0;
            self.anchor = None;
            return;
        }
        let new = index.min(self.data.len() - 1);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = new;
        self.nibble = None;
    }

    pub fn move_cursor(&mut self, delta: isize, extend: bool) {
        if self.data.is_empty() {
            return;
        }
        let new = (self.cursor as isize + delta).clamp(0, self.data.len() as isize - 1) as usize;
        self.set_cursor(new, extend);
    }

    pub fn select_all(&mut self) {
        if !self.data.is_empty() {
            self.anchor = Some(0);
            self.cursor = self.data.len() - 1;
        }
    }

    fn record(&mut self, at: usize, removed: Vec<u8>, inserted: Vec<u8>) {
        if removed == inserted {
            return;
        }
        self.undo.push(Change {
            at,
            removed,
            inserted,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn replace(&mut self, start: usize, end: usize, inserted: &[u8]) {
        let start = start.min(self.data.len());
        let end = end.min(self.data.len()).max(start);
        let removed = self.data[start..end].to_vec();
        if removed == inserted {
            return;
        }
        self.record(start, removed, inserted.to_vec());
        self.data.splice(start..end, inserted.iter().copied());
        self.cursor = (start + inserted.len()).min(self.data.len().saturating_sub(1));
        self.anchor = None;
        self.nibble = None;
    }

    pub fn delete_selection(&mut self) {
        if let Some((start, end)) = self.selection() {
            self.replace(start, end, &[]);
        } else if self.cursor < self.data.len() {
            self.replace(self.cursor, self.cursor + 1, &[]);
        }
    }

    pub fn insert_bytes(&mut self, bytes: &[u8]) {
        let at = self.cursor.min(self.data.len());
        self.replace(at, at, bytes);
    }

    pub fn overwrite_byte(&mut self, value: u8) {
        if self.data.is_empty() {
            if value != 0 {
                self.insert_bytes(&[value]);
            }
            return;
        }
        let at = self.cursor.min(self.data.len() - 1);
        self.replace(at, at + 1, &[value]);
        self.cursor = (at + 1).min(self.data.len().saturating_sub(1));
        self.nibble = None;
    }

    /// Applies one hex nibble at the cursor, WinHex-style.
    pub fn type_hex(&mut self, nibble: u8) {
        if self.data.is_empty() {
            self.insert_bytes(&[nibble << 4]);
            self.nibble = Some(nibble);
            return;
        }
        let at = self.cursor.min(self.data.len() - 1);
        match self.nibble.take() {
            None => {
                let old = self.data[at];
                self.replace(at, at + 1, &[(nibble << 4) | (old & 0x0F)]);
                self.nibble = Some(nibble);
                self.cursor = at;
            }
            Some(high) => {
                self.replace(at, at + 1, &[(high << 4) | nibble]);
                self.cursor = (at + 1).min(self.data.len().saturating_sub(1));
                self.nibble = None;
            }
        }
    }

    pub fn undo_is_empty(&self) -> bool {
        self.undo.is_empty()
    }

    pub fn redo_is_empty(&self) -> bool {
        self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        if let Some(change) = self.undo.pop() {
            self.data.splice(
                change.at..change.at + change.inserted.len(),
                change.removed.iter().copied(),
            );
            self.cursor = change.at.min(self.data.len().saturating_sub(1));
            self.anchor = None;
            self.redo.push(change);
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(change) = self.redo.pop() {
            self.data.splice(
                change.at..change.at + change.removed.len(),
                change.inserted.iter().copied(),
            );
            self.cursor = change.at.min(self.data.len().saturating_sub(1));
            self.anchor = None;
            self.undo.push(change);
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.save_as(&self.path.clone())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(&self.data)
            .map_err(|e| format!("write {}: {e}", path.display()))?;
        file.flush().map_err(|e| e.to_string())?;
        self.path = path.to_path_buf();
        self.dirty = false;
        Ok(())
    }

    pub fn find(
        &self,
        needle: &[u8],
        from: usize,
        case_insensitive: bool,
        forward: bool,
    ) -> Option<usize> {
        if needle.is_empty() || needle.len() > self.data.len() {
            return None;
        }
        let hay: Vec<u8> = if case_insensitive {
            self.data.to_ascii_lowercase()
        } else {
            self.data.clone()
        };
        let pat: Vec<u8> = if case_insensitive {
            needle.to_ascii_lowercase()
        } else {
            needle.to_vec()
        };
        if forward {
            let start = from.min(hay.len());
            hay[start..]
                .windows(pat.len())
                .position(|window| window == pat)
                .map(|index| start + index)
        } else {
            let end = from.min(hay.len());
            hay[..end]
                .windows(pat.len())
                .rposition(|window| window == pat)
        }
    }

    pub fn apply_transform(
        &mut self,
        op: Op,
        operand: u32,
        key: &[u8],
        selection_only: bool,
    ) -> Result<usize, String> {
        let (start, end) = if selection_only {
            self.selection()
                .unwrap_or((self.cursor, (self.cursor + 1).min(self.data.len())))
        } else {
            (0, self.data.len())
        };
        if start >= end {
            return Err("empty range".into());
        }
        let transformed = transform(&self.data[start..end], op, operand, key);
        let len = transformed.len();
        self.replace(start, end, &transformed);
        Ok(len)
    }

    pub fn convert(&mut self, encoding: Encoding, selection_only: bool) -> Result<usize, String> {
        let (start, end) = if selection_only {
            self.selection()
                .unwrap_or((self.cursor, (self.cursor + 1).min(self.data.len())))
        } else {
            (0, self.data.len())
        };
        if start >= end {
            return Err("empty range".into());
        }
        let converted = convert_encoding(&self.data[start..end], encoding)?;
        let len = converted.len();
        self.replace(start, end, &converted);
        Ok(len)
    }

    pub fn checksums(&self, selection_only: bool) -> Checksums {
        let bytes = if selection_only {
            self.selection()
                .map(|(a, b)| &self.data[a..b])
                .unwrap_or(&[])
        } else {
            &self.data
        };
        Checksums::compute(bytes)
    }

    pub fn entropy(&self, selection_only: bool) -> f64 {
        let bytes = if selection_only {
            self.selection()
                .map(|(a, b)| &self.data[a..b])
                .unwrap_or(&[])
        } else {
            &self.data
        };
        entropy(bytes)
    }
}

pub const DEVICE_PAGE_SIZE: u64 = 64 * 1024;

/// Read-only paged view over a block device. Pages are fetched through one
/// authenticated helper process; missing pages render as `??`.
pub struct DeviceDoc {
    pub path: PathBuf,
    pub size: u64,
    pub cursor: u64,
    pub anchor: Option<u64>,
    pages: BTreeMap<u64, Vec<u8>>,
    pending: HashSet<u64>,
}

impl DeviceDoc {
    pub fn new(path: PathBuf, size: u64) -> Self {
        Self {
            path,
            size,
            cursor: 0,
            anchor: None,
            pages: BTreeMap::new(),
            pending: HashSet::new(),
        }
    }

    pub fn len(&self) -> u64 {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub fn selection(&self) -> Option<(u64, u64)> {
        let anchor = self.anchor?;
        if self.size == 0 {
            return None;
        }
        let cursor = self.cursor.min(self.size - 1);
        if anchor == cursor {
            return None;
        }
        Some((anchor.min(cursor), anchor.max(cursor) + 1))
    }

    pub fn set_cursor(&mut self, offset: u64, extend: bool) {
        if self.size == 0 {
            self.cursor = 0;
            self.anchor = None;
            return;
        }
        let new = offset.min(self.size - 1);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = new;
    }

    pub fn move_cursor(&mut self, delta: i64, extend: bool) {
        if self.size == 0 {
            return;
        }
        let new = (self.cursor as i64 + delta).clamp(0, self.size as i64 - 1) as u64;
        self.set_cursor(new, extend);
    }

    pub fn select_all(&mut self) {
        if self.size > 0 {
            self.anchor = Some(0);
            self.cursor = self.size - 1;
        }
    }

    pub fn page_of(offset: u64) -> u64 {
        offset / DEVICE_PAGE_SIZE
    }

    pub fn byte_at(&self, offset: u64) -> Option<u8> {
        if offset >= self.size {
            return None;
        }
        let page = Self::page_of(offset);
        let data = self.pages.get(&page)?;
        data.get((offset % DEVICE_PAGE_SIZE) as usize).copied()
    }

    /// Queues every missing page covering `[start, end)` and returns the
    /// `(page_offset, length)` requests to send to the helper.
    pub fn request_pages(&mut self, start: u64, end: u64) -> Vec<(u64, u64)> {
        if self.size == 0 {
            return Vec::new();
        }
        let end = end.min(self.size);
        if start >= end {
            return Vec::new();
        }
        let first = Self::page_of(start);
        let last = Self::page_of(end.saturating_sub(1));
        let mut requests = Vec::new();
        for page in first..=last {
            if !self.pages.contains_key(&page) && self.pending.insert(page) {
                let offset = page * DEVICE_PAGE_SIZE;
                let length = DEVICE_PAGE_SIZE.min(self.size.saturating_sub(offset));
                requests.push((offset, length));
            }
        }
        requests
    }

    pub fn insert_page(&mut self, offset: u64, data: Vec<u8>) {
        let page = Self::page_of(offset);
        self.pending.remove(&page);
        self.pages.insert(page, data);
        if self.pages.len() > 1024 {
            let cursor_page = Self::page_of(self.cursor);
            let mut keys: Vec<u64> = self.pages.keys().copied().collect();
            keys.sort_by_key(|page| page.abs_diff(cursor_page));
            for page in keys.into_iter().skip(768) {
                self.pages.remove(&page);
            }
        }
    }

    pub fn clear_pending(&mut self) {
        self.pending.clear();
    }

    pub fn is_pending(&self, offset: u64) -> bool {
        self.pending.contains(&Self::page_of(offset))
    }

    /// Returns a cached copy of `[start, start+len)` only when every page is available.
    pub fn loaded_range(&self, start: u64, len: u64) -> Option<Vec<u8>> {
        if len == 0 || start >= self.size {
            return Some(Vec::new());
        }
        let end = (start + len).min(self.size);
        let mut out = Vec::with_capacity((end - start) as usize);
        let mut offset = start;
        while offset < end {
            let page = Self::page_of(offset);
            let data = self.pages.get(&page)?;
            let in_page = (offset % DEVICE_PAGE_SIZE) as usize;
            let take = ((end - offset) as usize).min(data.len().saturating_sub(in_page));
            if take == 0 {
                return None;
            }
            out.extend_from_slice(&data[in_page..in_page + take]);
            offset += take as u64;
        }
        Some(out)
    }

    pub fn loaded_pages(&self) -> usize {
        self.pages.len()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Checksums {
    pub crc32: u32,
    pub adler32: u32,
    pub md5: String,
    pub sha256: String,
    pub sum: u64,
    pub length: usize,
}

impl Checksums {
    pub fn compute(bytes: &[u8]) -> Self {
        let mut md5 = Md5::new();
        md5.update(bytes);
        let mut sha = Sha256::new();
        sha.update(bytes);
        Self {
            crc32: crc32(bytes),
            adler32: adler32(bytes),
            md5: format!("{:x}", md5.finalize()),
            sha256: format!("{:x}", sha.finalize()),
            sum: bytes.iter().map(|b| *b as u64).sum(),
            length: bytes.len(),
        }
    }
}

pub fn transform(bytes: &[u8], op: Op, operand: u32, key: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    match op {
        Op::Xor => {
            for (index, byte) in out.iter_mut().enumerate() {
                let k = if key.is_empty() {
                    operand as u8
                } else {
                    key[index % key.len()]
                };
                *byte ^= k;
            }
        }
        Op::Add => {
            for (index, byte) in out.iter_mut().enumerate() {
                let k = if key.is_empty() {
                    operand as u8
                } else {
                    key[index % key.len()]
                };
                *byte = byte.wrapping_add(k);
            }
        }
        Op::Sub => {
            for (index, byte) in out.iter_mut().enumerate() {
                let k = if key.is_empty() {
                    operand as u8
                } else {
                    key[index % key.len()]
                };
                *byte = byte.wrapping_sub(k);
            }
        }
        Op::Rol | Op::Ror | Op::Shl | Op::Shr => {
            let shift = operand % 8;
            for byte in out.iter_mut() {
                *byte = match op {
                    Op::Rol => byte.rotate_left(shift),
                    Op::Ror => byte.rotate_right(shift),
                    Op::Shl => byte.wrapping_shl(shift),
                    Op::Shr => byte.wrapping_shr(shift),
                    _ => *byte,
                };
            }
        }
        Op::Not => out.iter_mut().for_each(|byte| *byte = !*byte),
        Op::Neg => out
            .iter_mut()
            .for_each(|byte| *byte = (*byte as i8).wrapping_neg() as u8),
        Op::ReverseBits => out.iter_mut().for_each(|byte| *byte = byte.reverse_bits()),
        Op::SwapNibbles => out.iter_mut().for_each(|byte| *byte = byte.rotate_left(4)),
        Op::Swap2 => swap_chunks(&mut out, 2),
        Op::Swap4 => swap_chunks(&mut out, 4),
        Op::Swap8 => swap_chunks(&mut out, 8),
        Op::Reverse => out.reverse(),
    }
    out
}

fn swap_chunks(bytes: &mut [u8], size: usize) {
    for chunk in bytes.chunks_mut(size) {
        chunk.reverse();
    }
}

pub fn convert_encoding(bytes: &[u8], encoding: Encoding) -> Result<Vec<u8>, String> {
    match encoding {
        Encoding::Utf8ToUtf16Le => {
            let text = String::from_utf8_lossy(bytes);
            let mut out = Vec::with_capacity(text.len() * 2);
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            Ok(out)
        }
        Encoding::Utf8ToUtf16Be => {
            let text = String::from_utf8_lossy(bytes);
            let mut out = Vec::with_capacity(text.len() * 2);
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            Ok(out)
        }
        Encoding::Utf16LeToUtf8 => {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
                .collect();
            Ok(String::from_utf16_lossy(&units).into_bytes())
        }
        Encoding::Base64Encode => Ok(BASE64.encode(bytes).into_bytes()),
        Encoding::Base64Decode => {
            let text = String::from_utf8_lossy(bytes);
            BASE64
                .decode(text.split_whitespace().collect::<String>())
                .map_err(|e| format!("base64: {e}"))
        }
        Encoding::UrlEncode => {
            let mut out = String::new();
            for byte in bytes {
                if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                    out.push(*byte as char);
                } else {
                    out.push_str(&format!("%{byte:02X}"));
                }
            }
            Ok(out.into_bytes())
        }
        Encoding::UrlDecode => {
            let raw = bytes;
            let mut out = Vec::new();
            let mut index = 0;
            while index < raw.len() {
                if raw[index] == b'%' && index + 2 < raw.len() {
                    if let Ok(hex) = std::str::from_utf8(&raw[index + 1..index + 3]) {
                        if let Ok(value) = u8::from_str_radix(hex, 16) {
                            out.push(value);
                            index += 3;
                            continue;
                        }
                    }
                }
                out.push(raw[index]);
                index += 1;
            }
            Ok(out)
        }
        Encoding::HexToBytes => {
            let text: String = String::from_utf8_lossy(bytes)
                .chars()
                .filter(|c| c.is_ascii_hexdigit())
                .collect();
            if text.len() % 2 != 0 {
                return Err("hex text has an odd number of digits".into());
            }
            let mut out = Vec::with_capacity(text.len() / 2);
            for index in (0..text.len()).step_by(2) {
                out.push(
                    u8::from_str_radix(&text[index..index + 2], 16)
                        .map_err(|e| format!("hex: {e}"))?,
                );
            }
            Ok(out)
        }
        Encoding::BytesToHex => Ok(bytes
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<String>()
            .into_bytes()),
        Encoding::Rot13 => Ok(bytes
            .iter()
            .map(|byte| match byte {
                b'a'..=b'z' => b'a' + (byte - b'a' + 13) % 26,
                b'A'..=b'Z' => b'A' + (byte - b'A' + 13) % 26,
                other => *other,
            })
            .collect()),
    }
}

/// Scores single-byte XOR keys by printable ASCII ratio and common English letters.
pub fn xor_candidates(bytes: &[u8], limit: usize) -> Vec<(u8, f32, String)> {
    let sample: Vec<u8> = bytes.iter().copied().take(65536).collect();
    let mut results = Vec::new();
    for key in 0u16..=255 {
        let decoded: Vec<u8> = sample.iter().map(|byte| byte ^ key as u8).collect();
        let printable = decoded
            .iter()
            .filter(|byte| {
                byte.is_ascii_graphic()
                    || **byte == b' '
                    || **byte == b'\n'
                    || **byte == b'\r'
                    || **byte == b'\t'
            })
            .count();
        let common = decoded
            .iter()
            .filter(|byte| {
                matches!(
                    byte.to_ascii_lowercase(),
                    b'e' | b't' | b'a' | b'o' | b'i' | b'n' | b' '
                )
            })
            .count();
        let utf8_bonus = std::str::from_utf8(&decoded).is_ok() as usize;
        let score =
            (printable * 2 + common * 3 + utf8_bonus * 10) as f32 / decoded.len().max(1) as f32;
        let preview: String = decoded
            .iter()
            .take(80)
            .map(|byte| {
                if byte.is_ascii_graphic() || *byte == b' ' {
                    *byte as char
                } else {
                    '.'
                }
            })
            .collect();
        results.push((key as u8, score, preview));
    }
    results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    results.truncate(limit);
    results
}

pub fn parse_hex(text: &str) -> Result<Vec<u8>, String> {
    convert_encoding(text.as_bytes(), Encoding::HexToBytes)
}

pub fn crc32(data: &[u8]) -> u32 {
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

pub fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

pub fn entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for byte in data {
        counts[*byte as usize] += 1;
    }
    let len = data.len() as f64;
    counts
        .iter()
        .filter(|count| **count > 0)
        .map(|count| {
            let p = *count as f64 / len;
            -p * p.log2()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xor_and_rotate_roundtrip() {
        let data = b"hello world";
        let encoded = transform(data, Op::Xor, 0xAA, &[]);
        let decoded = transform(&encoded, Op::Xor, 0xAA, &[]);
        assert_eq!(decoded, data);
        let rotated = transform(data, Op::Rol, 3, &[]);
        assert_eq!(transform(&rotated, Op::Ror, 3, &[]), data);
    }

    #[test]
    fn undo_redo_restores_bytes() {
        let mut doc = HexDoc::from_data(PathBuf::from("/tmp/x"), vec![1, 2, 3, 4]);
        doc.set_cursor(1, false);
        doc.overwrite_byte(9);
        assert_eq!(doc.data, vec![1, 9, 3, 4]);
        assert!(doc.undo());
        assert_eq!(doc.data, vec![1, 2, 3, 4]);
        assert!(doc.redo());
        assert_eq!(doc.data, vec![1, 9, 3, 4]);
    }

    #[test]
    fn search_and_selection() {
        let doc = HexDoc::from_data(PathBuf::from("/tmp/x"), b"abcabc".to_vec());
        assert_eq!(doc.find(b"abc", 1, false, true), Some(3));
        assert_eq!(doc.find(b"ABC", 0, true, true), Some(0));
    }

    #[test]
    fn encodings_roundtrip() {
        let data = "你好, LinHex".as_bytes();
        let utf16 = convert_encoding(data, Encoding::Utf8ToUtf16Le).unwrap();
        let back = convert_encoding(&utf16, Encoding::Utf16LeToUtf8).unwrap();
        assert_eq!(back, data);
        let b64 = convert_encoding(data, Encoding::Base64Encode).unwrap();
        assert_eq!(
            convert_encoding(&b64, Encoding::Base64Decode).unwrap(),
            data
        );
        let hex = convert_encoding(data, Encoding::BytesToHex).unwrap();
        assert_eq!(convert_encoding(&hex, Encoding::HexToBytes).unwrap(), data);
    }

    #[test]
    fn checksums_known_vectors() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let checks = Checksums::compute(b"123456789");
        assert_eq!(
            checks.sha256,
            "15e2b0d3c33891ebb0f1ef609ec419420c20e320ce94c65fbc8c3312448eb225"
        );
        assert_eq!(checks.md5, "25f9e794323b453885f5181f1b624d0b");
    }

    #[test]
    fn xor_bruteforce_finds_key() {
        let plain = b"the quick brown fox jumps over the lazy dog";
        let cipher: Vec<u8> = plain.iter().map(|b| b ^ 0x42).collect();
        let best = xor_candidates(&cipher, 1);
        assert_eq!(best[0].0, 0x42);
    }
}
