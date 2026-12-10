//! Calls the privileged helper through `pkexec`.
//!
//! Keeping this in one place means the UI can show a consistent authorization
//! message and tests can bypass polkit with `LINHEX_HELPER_DIRECT=1`.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

use serde_json::{json, Value};

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Runs one helper command and returns its JSON reply.
pub fn call(command: &str, args: Value) -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| format!("resolve own binary: {e}"))?;
    let payload = args.to_string();
    let mut process;
    if is_root() || std::env::var_os("LINHEX_HELPER_DIRECT").is_some() {
        process = Command::new(&exe);
        process.args(["--helper", command, &payload]);
    } else {
        process = Command::new("pkexec");
        process.arg(&exe).args(["--helper", command, &payload]);
    }

    let output = process
        .output()
        .map_err(|e| format!("failed to start the privileged helper: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(str::trim)
        .ok_or_else(|| {
            if output.status.code() == Some(126) {
                "authorization was dismissed".to_string()
            } else if stderr.trim().is_empty() {
                format!("helper exited with {}", output.status)
            } else {
                stderr.trim().to_string()
            }
        })?;
    let value: Value =
        serde_json::from_str(line).map_err(|e| format!("invalid helper reply: {e}"))?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("helper failed")
            .to_string());
    }
    Ok(value)
}

pub fn call_async(
    command: &'static str,
    args: Value,
) -> std::sync::mpsc::Receiver<Result<Value, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(call(command, args));
    });
    rx
}

/// A tiny convenience used by the About page to show whether polkit is present.
pub fn pkexec_available() -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join("pkexec");
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

pub fn health_probe() -> Value {
    json!({
        "root": is_root(),
        "pkexec": pkexec_available(),
        "helper_direct": std::env::var_os("LINHEX_HELPER_DIRECT").is_some(),
    })
}

/// One authenticated helper process used for paged reads of a block device.
pub struct HelperSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
}

impl HelperSession {
    pub fn open() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("resolve own binary: {e}"))?;
        let mut process;
        if is_root() || std::env::var_os("LINHEX_HELPER_DIRECT").is_some() {
            process = Command::new(&exe);
            process.arg("--helper-session");
        } else {
            if !pkexec_available() {
                return Err("pkexec is not installed; cannot read raw disks".into());
            }
            process = Command::new("pkexec");
            process.arg(&exe).arg("--helper-session");
        }
        let mut child = process
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to start the disk helper: {e}"))?;
        let stdin = child.stdin.take().ok_or("helper stdin unavailable")?;
        let stdout = child.stdout.take().ok_or("helper stdout unavailable")?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str::<Value>(&line) {
                    if tx.send(value).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Self { child, stdin, rx })
    }

    pub fn send(&mut self, value: Value) -> Result<(), String> {
        let mut line = value.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("disk helper: {e}"))
    }

    pub fn try_recv(&self) -> Option<Value> {
        self.rx.try_recv().ok()
    }

    pub fn has_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}

impl Drop for HelperSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
