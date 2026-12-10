//! Privileged disk operations used by `linhex --helper`.
//!
//! Every command validates its device paths before touching anything. Writes go
//! through util-linux `sfdisk` plus the distribution's `mkfs.*` tools instead of
//! re-implementing partition-table writes, which keeps the on-disk format in the
//! hands of the same tools that `fdisk`, `parted` and installers use.
//!
//! Run this module only as root. The UI enters it through `pkexec`.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

use crate::model::{format_bytes, TableInfo};
use crate::scan;
use crate::smart;
use crate::table;

pub const FILESYSTEMS: &[&str] = &["ext4", "btrfs", "xfs", "vfat", "exfat", "ntfs", "swap"];

pub fn dispatch(command: &str, args: &Value) -> Result<Value, String> {
    match command {
        "table" => table_cmd(args),
        "smart" => smart_cmd(args),
        "scan" => scan_cmd(args),
        "create" => create_cmd(args),
        "delete" => delete_cmd(args),
        "format" => format_cmd(args),
        "backup" => backup_cmd(args),
        "restore" => restore_cmd(args),
        "filescan" => filescan_cmd(args),
        "extract" => extract_cmd(args),
        other => Err(format!("unknown helper command '{other}'")),
    }
}

fn table_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let info = table::read_table(&device)?;
    Ok(table_json(&info))
}

fn smart_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let smart = smart::read_smart(&device)?;
    Ok(json!({
        "ok": true,
        "model": smart.model,
        "serial": smart.serial,
        "protocol": smart.protocol,
        "passed": smart.passed,
        "temperature_c": smart.temperature_c,
        "power_on_hours": smart.power_on_hours,
        "power_cycles": smart.power_cycles,
        "reallocated": smart.reallocated,
        "pending": smart.pending,
        "wear_level": smart.wear_level,
        "attributes": smart.attributes.iter().map(|a| json!({
            "id": a.id, "name": a.name, "value": a.value, "worst": a.worst,
            "threshold": a.threshold, "raw": a.raw,
        })).collect::<Vec<_>>(),
    }))
}

fn scan_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let limit = args.get("limit_mb").and_then(Value::as_u64);
    let report = scan::scan(&device, limit)?;
    Ok(json!({
        "ok": true,
        "device": report.device,
        "scanned_bytes": report.scanned_bytes,
        "warnings": report.warnings,
        "candidates": report.candidates.iter().map(|c| json!({
            "offset": c.offset, "fs": c.fs, "size": c.size, "detail": c.detail,
        })).collect::<Vec<_>>(),
    }))
}

fn create_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    require_disk(&device, "create")?;
    ensure_unmounted(&device, true)?;
    let info = table::read_table(&device)?;
    if info.kind != "gpt" && info.kind != "dos" {
        return Err("the disk has no GPT or MBR partition table".into());
    }
    let sector = if info.sector_size >= 512 {
        info.sector_size
    } else {
        512
    };
    let disk_size = table::device_size(&device).ok_or("cannot determine disk size")?;
    let fs_kind = args
        .get("fstype")
        .and_then(Value::as_str)
        .unwrap_or("ext4")
        .to_string();
    if !FILESYSTEMS.contains(&fs_kind.as_str()) {
        return Err(format!("unsupported filesystem '{fs_kind}'"));
    }

    let start_bytes = args.get("start_bytes").and_then(Value::as_u64).unwrap_or(0);
    let size_bytes = args
        .get("size_bytes")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| disk_size.saturating_sub(start_bytes));
    if size_bytes == 0 {
        return Err("partition size is zero".into());
    }

    let mut start_lba = if start_bytes > 0 {
        start_bytes / sector
    } else {
        info.entries
            .iter()
            .map(|e| e.end_lba + 1)
            .max()
            .unwrap_or(2048)
    };
    // Align to 1 MiB. On a fresh disk, start after the GPT primary table.
    let align = (1024 * 1024 / sector).max(1);
    start_lba = start_lba.div_ceil(align) * align;
    if start_lba < 2048 {
        start_lba = 2048;
    }
    let mut sectors = size_bytes / sector;
    if info.kind == "gpt" {
        // Leave room for the backup GPT.
        let last_usable = disk_size / sector - 34;
        if start_lba + sectors > last_usable {
            sectors = last_usable.saturating_sub(start_lba);
        }
    } else {
        let last_usable = disk_size / sector - 1;
        if start_lba + sectors > last_usable {
            sectors = last_usable.saturating_sub(start_lba);
        }
    }
    if sectors == 0 {
        return Err("there is no free space for this partition".into());
    }
    for entry in &info.entries {
        let entry_end = entry.start_lba + entry.sectors;
        if start_lba < entry_end && entry.start_lba < start_lba + sectors {
            return Err("the requested range overlaps an existing partition".into());
        }
    }

    let label = args
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let mbr_type = match fs_kind.as_str() {
        "swap" => 0x82,
        "vfat" => 0x0C,
        "ntfs" | "exfat" => 0x07,
        _ => 0x83,
    };
    let gpt_type = match fs_kind.as_str() {
        "swap" => "0657FD6D-A4AB-43C4-84E5-0933C84B4F4F",
        "vfat" => "C12A7328-F81F-11D2-BA4B-00A0C93EC93B",
        _ => "0FC63DAF-8483-4772-8E79-3D69D8477DE4",
    };
    let mut script = format!("start={start_lba}, size={sectors}, type=");
    if info.kind == "gpt" {
        script.push_str(gpt_type);
        if !label.is_empty() {
            script.push_str(&format!(", name=\"{}\"", label.replace('"', "")));
        }
    } else {
        script.push_str(&format!("0x{mbr_type:02X}"));
    }
    script.push('\n');

    let mut child = Command::new("sfdisk")
        .arg("--no-reread")
        .arg("--append")
        .arg(&device)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run sfdisk: {e}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("sfdisk stdin unavailable")?
        .write_all(script.as_bytes())
        .map_err(|e| format!("write sfdisk script: {e}"))?;
    let output = child
        .wait_with_output()
        .map_err(|e| format!("wait for sfdisk: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "sfdisk failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    reread_partitions(&device);
    let info = table::read_table(&device)?;
    Ok(table_json(&info))
}

fn delete_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    require_disk(&device, "delete")?;
    let number = args
        .get("number")
        .and_then(Value::as_u64)
        .ok_or("missing partition number")? as u32;
    let info = table::read_table(&device)?;
    let entry = info
        .entries
        .iter()
        .find(|e| e.index == number)
        .ok_or_else(|| format!("partition {number} does not exist"))?;
    let partition = partition_path(&device, number);
    if path_mounted(&partition) {
        return Err(format!(
            "{} is mounted; unmount it first",
            partition.display()
        ));
    }
    let _ = entry;
    run_checked(
        "sfdisk",
        &[
            "--no-reread",
            "--delete",
            device.to_str().ok_or("non-UTF-8 device path")?,
            &number.to_string(),
        ],
    )?;
    reread_partitions(&device);
    let info = table::read_table(&device)?;
    Ok(table_json(&info))
}

fn format_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    require_partition(&device, "format")?;
    if path_mounted(&device) {
        return Err(format!("{} is mounted; unmount it first", device.display()));
    }
    let fs_kind = args
        .get("fstype")
        .and_then(Value::as_str)
        .ok_or("missing filesystem type")?;
    if !FILESYSTEMS.contains(&fs_kind) {
        return Err(format!("unsupported filesystem '{fs_kind}'"));
    }
    let label = args
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if fs_kind == "vfat" && label.len() > 11 {
        return Err("FAT labels are limited to 11 characters".into());
    }
    run_checked("wipefs", &["-a", device.to_str().ok_or("non-UTF-8 path")?])?;
    let dev = device.to_str().ok_or("non-UTF-8 path")?;
    match fs_kind {
        "ext4" => {
            let mut args = vec!["-F"];
            if !label.is_empty() {
                args.extend(["-L", &label]);
            }
            args.push(dev);
            run_checked("mkfs.ext4", &args)
        }
        "btrfs" => {
            let mut args = vec!["-f"];
            if !label.is_empty() {
                args.extend(["-L", &label]);
            }
            args.push(dev);
            run_checked("mkfs.btrfs", &args)
        }
        "xfs" => {
            let mut args = vec!["-f"];
            if !label.is_empty() {
                args.extend(["-L", &label]);
            }
            args.push(dev);
            run_checked("mkfs.xfs", &args)
        }
        "vfat" => {
            let mut args = vec!["-F", "32"];
            if !label.is_empty() {
                args.extend(["-n", &label]);
            }
            args.push(dev);
            run_checked("mkfs.vfat", &args)
        }
        "exfat" => {
            let mut args: Vec<&str> = Vec::new();
            if !label.is_empty() {
                args.extend(["-n", &label]);
            }
            args.push(dev);
            run_checked("mkfs.exfat", &args)
        }
        "ntfs" => {
            let mut args = vec!["-F"];
            if !label.is_empty() {
                args.extend(["-L", &label]);
            }
            args.push(dev);
            run_checked("mkfs.ntfs", &args)
        }
        "swap" => {
            let mut args: Vec<&str> = Vec::new();
            if !label.is_empty() {
                args.extend(["-L", &label]);
            }
            args.push(dev);
            run_checked("mkswap", &args)
        }
        _ => unreachable!(),
    }?;
    Ok(json!({ "ok": true, "device": dev, "fstype": fs_kind, "label": label }))
}

fn backup_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let target = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or("missing output path")?;
    let target = PathBuf::from(target);
    if !target.is_absolute() {
        return Err("output path must be absolute".into());
    }
    let parent = target.parent().ok_or("invalid output path")?;
    if !parent.is_dir() {
        return Err(format!("{} is not a directory", parent.display()));
    }
    let size = table::device_size(&device).ok_or("cannot determine device size")?;
    let mut source = File::open(&device).map_err(|e| format!("open device: {e}"))?;
    let mut output = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&target)
        .map_err(|e| format!("open output: {e}"))?;
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    let mut copied = 0u64;
    loop {
        let read = source
            .read(&mut buffer)
            .map_err(|e| format!("read device: {e}"))?;
        if read == 0 {
            break;
        }
        output
            .write_all(&buffer[..read])
            .map_err(|e| format!("write image: {e}"))?;
        copied += read as u64;
    }
    output.sync_all().map_err(|e| format!("flush image: {e}"))?;
    Ok(json!({
        "ok": true, "device": device, "path": target, "bytes": copied,
        "human": format_bytes(copied), "device_size": size,
    }))
}

fn restore_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let image = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or("missing image path")?;
    let confirm = args.get("confirm").and_then(Value::as_str).unwrap_or("");
    if confirm != "ERASE" {
        return Err("restore requires confirm=\"ERASE\"".into());
    }
    require_disk(&device, "restore")?;
    ensure_unmounted(&device, true)?;
    let image_path = PathBuf::from(image);
    let image_size = fs::metadata(&image_path)
        .map_err(|e| format!("open image: {e}"))?
        .len();
    let device_size = table::device_size(&device).ok_or("cannot determine device size")?;
    if image_size > device_size {
        return Err(format!(
            "image is {} but the device is only {}",
            format_bytes(image_size),
            format_bytes(device_size)
        ));
    }
    let mut input = File::open(&image_path).map_err(|e| format!("open image: {e}"))?;
    let mut target = OpenOptions::new()
        .write(true)
        .open(&device)
        .map_err(|e| format!("open device for writing: {e}"))?;
    target.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    let mut written = 0u64;
    loop {
        let read = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        target
            .write_all(&buffer[..read])
            .map_err(|e| format!("write device: {e}"))?;
        written += read as u64;
    }
    target
        .sync_all()
        .map_err(|e| format!("flush device: {e}"))?;
    reread_partitions(&device);
    Ok(json!({ "ok": true, "device": device, "bytes": written }))
}

fn table_json(info: &TableInfo) -> Value {
    json!({
        "ok": true,
        "kind": info.kind,
        "sector_size": info.sector_size,
        "disk_size": info.disk_size,
        "header_crc_ok": info.header_crc_ok,
        "entries_crc_ok": info.entries_crc_ok,
        "warnings": info.warnings,
        "entries": info.entries.iter().map(|e| json!({
            "index": e.index,
            "start_lba": e.start_lba,
            "end_lba": e.end_lba,
            "sectors": e.sectors,
            "type_guid": e.type_guid,
            "type_name": e.type_name,
            "unique_guid": e.unique_guid,
            "name": e.name,
            "attributes": e.attributes,
        })).collect::<Vec<_>>(),
    })
}

fn device_arg(args: &Value) -> Result<PathBuf, String> {
    let raw = args
        .get("device")
        .and_then(Value::as_str)
        .ok_or("missing device path")?;
    validate_block_path(raw)
}

pub fn validate_block_path(raw: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("device path must be absolute".into());
    }
    let canonical = path.canonicalize().map_err(|e| format!("{raw}: {e}"))?;
    let meta = fs::metadata(&canonical).map_err(|e| format!("{raw}: {e}"))?;
    let allow_image = std::env::var_os("LINHEX_ALLOW_IMAGE").is_some();
    if meta.file_type().is_file() && allow_image {
        return Ok(canonical);
    }
    if !canonical.starts_with("/dev/") {
        return Err("only /dev device nodes are accepted".into());
    }
    if !meta.file_type().is_block_device() {
        return Err(format!("{} is not a block device", canonical.display()));
    }
    Ok(canonical)
}

fn lsblk_type(path: &Path) -> Option<String> {
    let output = Command::new("lsblk")
        .args(["-dno", "TYPE"])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn require_disk(path: &Path, what: &str) -> Result<(), String> {
    if std::env::var_os("LINHEX_ALLOW_IMAGE").is_some() {
        return Ok(());
    }
    match lsblk_type(path).as_deref() {
        Some("disk") => Ok(()),
        Some(other) => Err(format!(
            "{what} expects a whole disk, but {} is a {other}",
            path.display()
        )),
        None => Err(format!(
            "cannot determine the device type of {}",
            path.display()
        )),
    }
}

fn require_partition(path: &Path, what: &str) -> Result<(), String> {
    if std::env::var_os("LINHEX_ALLOW_IMAGE").is_some() {
        return Ok(());
    }
    match lsblk_type(path).as_deref() {
        Some("part") => Ok(()),
        Some(other) => Err(format!(
            "{what} expects a partition, but {} is a {other}",
            path.display()
        )),
        None => Err(format!(
            "cannot determine the device type of {}",
            path.display()
        )),
    }
}

fn ensure_unmounted(device: &Path, include_children: bool) -> Result<(), String> {
    if path_mounted(device) {
        return Err(format!("{} is mounted", device.display()));
    }
    if include_children && any_child_mounted(device) {
        return Err(format!(
            "a partition of {} is mounted; unmount it first",
            device.display()
        ));
    }
    Ok(())
}

pub fn path_mounted(path: &Path) -> bool {
    if lsblk_has_mount(path) {
        return true;
    }
    let text = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    text.lines().any(|line| {
        let source = line.split_whitespace().next().unwrap_or_default();
        source == canonical.to_string_lossy()
            || source == path.to_string_lossy()
            || fs::canonicalize(source)
                .map(|p| p == canonical)
                .unwrap_or(false)
    })
}

/// Uses lsblk so device-mapper/LUKS/LVM children are considered too.
fn lsblk_has_mount(path: &Path) -> bool {
    let Ok(output) = Command::new("lsblk")
        .args(["-J", "-o", "NAME,MOUNTPOINTS"])
        .arg(path)
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let Ok(value) = serde_json::from_slice::<Value>(&output.stdout) else {
        return false;
    };
    fn any(node: &Value) -> bool {
        if let Some(items) = node.get("mountpoints").and_then(Value::as_array) {
            if items
                .iter()
                .any(|item| item.as_str().map(|s| !s.is_empty()).unwrap_or(false))
            {
                return true;
            }
        }
        node.get("children")
            .and_then(Value::as_array)
            .map(|children| children.iter().any(any))
            .unwrap_or(false)
    }
    value
        .get("blockdevices")
        .and_then(Value::as_array)
        .map(|devices| devices.iter().any(any))
        .unwrap_or(false)
}

pub(crate) fn any_child_mounted(device: &Path) -> bool {
    if lsblk_has_mount(device) {
        return true;
    }
    let prefix = device.to_string_lossy().to_string();
    let text = fs::read_to_string("/proc/mounts").unwrap_or_default();
    text.lines().any(|line| {
        let source = line.split_whitespace().next().unwrap_or_default();
        if let Some(rest) = source.strip_prefix(&prefix) {
            let rest = rest.strip_prefix('p').unwrap_or(rest);
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
        } else {
            false
        }
    })
}

fn partition_path(device: &Path, number: u32) -> PathBuf {
    let base = device.to_string_lossy();
    if base
        .chars()
        .last()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
    {
        PathBuf::from(format!("{base}p{number}"))
    } else {
        PathBuf::from(format!("{base}{number}"))
    }
}

fn reread_partitions(device: &Path) {
    let dev = device.to_string_lossy();
    let _ = Command::new("partprobe").arg(dev.as_ref()).status();
    let _ = Command::new("udevadm").args(["settle"]).status();
}

fn run_checked(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{program} failed: {}",
            if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            }
        ));
    }
    Ok(stdout)
}

fn filescan_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let start = args.get("start").and_then(Value::as_u64).unwrap_or(0);
    let length = args
        .get("length")
        .and_then(Value::as_u64)
        .unwrap_or(512 * 1024 * 1024)
        .min(crate::filescan::MAX_SCAN);
    let report = crate::filescan::scan(&device, start, length)?;
    Ok(json!({
        "ok": true,
        "device": report.device,
        "start": report.start,
        "length": report.length,
        "scanned_bytes": report.scanned_bytes,
        "cluster_size": report.cluster_size,
        "truncated": report.truncated,
        "warnings": report.warnings,
        "files": report.files.iter().map(|hit| json!({
            "index": hit.index,
            "name": hit.name,
            "kind": hit.kind,
            "extension": hit.extension,
            "offset": hit.offset,
            "size": hit.size,
            "sector": hit.sector,
            "cluster": hit.cluster,
            "cluster_size": hit.cluster_size,
            "confidence": hit.confidence,
            "preview": hit.preview,
            "signature": hit.signature,
            "entropy": hit.entropy,
            "method": hit.method,
        })).collect::<Vec<_>>(),
    }))
}

fn extract_cmd(args: &Value) -> Result<Value, String> {
    let device = device_arg(args)?;
    let offset = args
        .get("offset")
        .and_then(Value::as_u64)
        .ok_or("missing offset")?;
    let length = args
        .get("length")
        .and_then(Value::as_u64)
        .ok_or("missing length")?;
    if length == 0 || length > 8 * 1024 * 1024 * 1024 {
        return Err("invalid extract length".into());
    }
    let raw = args
        .get("output")
        .and_then(Value::as_str)
        .ok_or("missing output path")?;
    let output = PathBuf::from(raw);
    if !output.is_absolute() || output.starts_with("/dev") {
        return Err("output must be an absolute non-device path".into());
    }
    let bytes = crate::filescan::extract(&device, offset, length, &output)?;
    Ok(json!({
        "ok": true,
        "path": output,
        "bytes": bytes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_dev_paths() {
        assert!(validate_block_path("/etc/passwd").is_err());
        assert!(validate_block_path("relative").is_err());
        assert!(validate_block_path("/dev/../etc/passwd").is_err());
    }

    #[test]
    fn child_mount_detection_uses_digit_suffix() {
        assert_eq!(
            partition_path(Path::new("/dev/nvme0n1"), 2),
            PathBuf::from("/dev/nvme0n1p2")
        );
        assert_eq!(
            partition_path(Path::new("/dev/sda"), 3),
            PathBuf::from("/dev/sda3")
        );
    }
}
