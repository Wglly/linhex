//! Entry point for `linhex --helper`.
//!
//! The UI never performs privileged I/O itself. It re-executes this binary under
//! `pkexec`, passes one JSON argument, and parses one JSON reply per line.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufWriter, Write};
use std::os::unix::fs::FileExt;
use std::panic;
use std::path::PathBuf;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde_json::{json, Value};

use crate::ops;

const MAX_RANGE: u64 = 8 * 1024 * 1024;

/// Long-running privileged reader used by the hex editor's disk view.
/// One pkexec prompt, many 64 KiB reads over stdin/stdout JSON lines.
pub fn session() -> i32 {
    if unsafe { libc::geteuid() } != 0 && std::env::var_os("LINHEX_ALLOW_IMAGE").is_none() {
        println!(
            "{}",
            json!({ "ok": false, "error": "the helper session requires root" })
        );
        return 1;
    }
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut cache: HashMap<PathBuf, File> = HashMap::new();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(out, "{}", json!({"ok": false, "error": "invalid JSON"}));
            let _ = out.flush();
            continue;
        };
        let close = value.get("cmd").and_then(Value::as_str) == Some("close");
        let reply = session_command(&value, &mut cache);
        let _ = writeln!(out, "{}", reply);
        let _ = out.flush();
        if close {
            break;
        }
    }
    0
}

fn session_command(value: &Value, cache: &mut HashMap<PathBuf, File>) -> Value {
    let id = value.get("id").cloned().unwrap_or(Value::Null);
    let command = value.get("cmd").and_then(Value::as_str).unwrap_or("read");
    if command == "ping" {
        return json!({"ok": true, "id": id, "pong": true});
    }
    if command == "close" {
        return json!({"ok": true, "id": id});
    }
    let raw = value
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let path = match ops::validate_block_path(raw) {
        Ok(path) => path,
        Err(error) => return json!({"ok": false, "id": id, "error": error}),
    };
    if !cache.contains_key(&path) {
        if cache.len() > 8 {
            cache.clear();
        }
        let file = match OpenOptions::new().read(true).open(&path) {
            Ok(file) => file,
            Err(error) => return json!({"ok": false, "id": id, "error": error.to_string()}),
        };
        cache.insert(path.clone(), file);
    }
    let file = cache.get(&path).expect("cached file");
    let offset = value.get("offset").and_then(Value::as_u64).unwrap_or(0);
    match command {
        "read" => {
            let length = value
                .get("length")
                .and_then(Value::as_u64)
                .unwrap_or(64 * 1024)
                .min(MAX_RANGE);
            let mut buffer = vec![0u8; length as usize];
            let mut filled = 0usize;
            loop {
                match file.read_at(&mut buffer[filled..], offset + filled as u64) {
                    Ok(0) => break,
                    Ok(read) => {
                        filled += read;
                        if filled >= buffer.len() {
                            break;
                        }
                    }
                    Err(error) => return json!({"ok": false, "id": id, "error": error.to_string()}),
                }
            }
            buffer.truncate(filled);
            json!({
                "ok": true,
                "id": id,
                "offset": offset,
                "length": filled,
                "data": BASE64.encode(&buffer),
            })
        }
        "write" => json!({
            "ok": false,
            "id": id,
            "error": "the disk viewer session is read-only; back up to an image to edit",
        }),
        other => {
            json!({"ok": false, "id": id, "error": format!("unknown session command {other}")})
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let parsed = panic::catch_unwind(|| execute(args));
    match parsed {
        Ok(Ok(value)) => {
            println!("{}", value);
            0
        }
        Ok(Err(error)) => {
            println!("{}", json!({ "ok": false, "error": error }));
            1
        }
        Err(_) => {
            println!(
                "{}",
                json!({ "ok": false, "error": "internal error in the privileged helper" })
            );
            1
        }
    }
}

fn execute(args: &[String]) -> Result<Value, String> {
    if args.len() < 2 {
        return Err("usage: linhex --helper <command> <json>".into());
    }
    let command = &args[0];
    let payload = args[1..].join(" ");
    let value: Value =
        serde_json::from_str(&payload).map_err(|e| format!("invalid helper payload: {e}"))?;
    if unsafe { libc::geteuid() } != 0 {
        let image_test = std::env::var_os("LINHEX_ALLOW_IMAGE").is_some();
        if !image_test && !matches!(command.as_str(), "table" | "smart" | "scan") {
            return Err(
                "this operation requires root (start LinHex normally and approve the prompt)"
                    .into(),
            );
        }
    }
    ops::dispatch(command, &value)
}
