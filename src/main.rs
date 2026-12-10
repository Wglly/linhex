#![allow(dead_code)]
//! LinHex — a Material Design 3 disk and partition manager for Linux.
//!
//! The binary has three modes:
//! * default: launch the desktop UI
//! * `--helper …`: the small privileged helper executed through pkexec
//! * `--selftest`: print a machine-readable environment/disk summary

mod disk;
mod filescan;
mod helper;
mod hexedit;
mod model;
mod ops;
mod privileged;
mod scan;
mod settings;
mod smart;
mod table;
mod ui;

use std::process::ExitCode;

use eframe::egui;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.first().map(String::as_str) == Some("--helper-session") {
        std::process::exit(helper::session());
    }
    if args.first().map(String::as_str) == Some("--helper") {
        let code = helper::run(&args[1..]);
        return if code == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("linhex {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--selftest") {
        return selftest();
    }

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/linhex-256.png"))
        .ok()
        .map(std::sync::Arc::new);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LinHex")
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([1020.0, 680.0])
        .with_app_id("linhex");
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    match eframe::run_native(
        "LinHex",
        options,
        Box::new(|cc| Ok(Box::new(ui::LinHexApp::new(cc)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("linhex: failed to start the UI: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "linhex {} — Material Design 3 disk and partition manager\n\n\
         Usage:\n  linhex                 open the desktop UI\n  \
         linhex --selftest      print disks and environment as JSON\n  \
         linhex --helper <cmd> <json>   privileged helper (root only)\n  \
         linhex --helper-session        paged raw-disk reader (root only)\n  \
         linhex --version       print the version\n\n\
         Privileged commands: table, smart, scan, create, delete, format, backup, restore\n\
         Writes are invoked by the UI through pkexec; do not run --helper manually unless you\n\
         understand the JSON contract in docs/ARCHITECTURE.md.",
        env!("CARGO_PKG_VERSION")
    );
}

fn selftest() -> ExitCode {
    let disks = match disk::discover() {
        Ok(disks) => disks,
        Err(error) => {
            eprintln!("linhex: disk discovery failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let summary: Vec<_> = disks
        .iter()
        .map(|disk| {
            serde_json::json!({
                "name": disk.name,
                "path": disk.path,
                "size": disk.size,
                "model": disk.model,
                "table": disk.table_kind,
                "partitions": disk.partitions.iter().map(|p| serde_json::json!({
                    "number": p.number,
                    "path": p.path,
                    "size": p.size,
                    "fstype": p.fstype,
                    "mountpoints": p.mountpoints,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({
            "ok": true,
            "version": env!("CARGO_PKG_VERSION"),
            "root": privileged::is_root(),
            "pkexec": privileged::pkexec_available(),
            "disks": summary,
        })
    );
    ExitCode::SUCCESS
}
