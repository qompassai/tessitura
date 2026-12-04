//! tessitura CLI: the by-hand face of the builder. Every subcommand is
//! a thin call into `tessitura_core`; nothing lives here that the
//! library does not expose.

use std::process::ExitCode;
use tessitura_core::oracle::{EntryStatus, OracleManifest};
use tessitura_core::spec;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--version") | Some("version") => {
            println!("tessitura {}", tessitura_core::crate_version());
            ExitCode::SUCCESS
        }
        Some("validate") => validate(&args[2..]),
        Some("oracle-verify") => oracle_verify(&args[2..]),
        _ => {
            eprintln!(
                "tessitura {} — usage: tessitura <validate|oracle-verify|version> …\n\
                 (build, census, battery, derive-rig, springs land per tranche)",
                tessitura_core::crate_version()
            );
            ExitCode::from(2)
        }
    }
}

/// tessitura validate <spec.json> [--pin <sha256>]
/// Pin verification runs before validation, and validation before any
/// other work (the B10 contract).
fn validate(args: &[String]) -> ExitCode {
    let mut pin: Option<String> = None;
    let mut path: Option<&String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--pin" => {
                pin = args.get(i + 1).cloned();
                i += 2;
            }
            other => {
                if path.is_none() {
                    path = Some(&args[i]);
                } else {
                    eprintln!("unexpected argument: {other}");
                    return ExitCode::from(2);
                }
                i += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("usage: tessitura validate <spec.json> [--pin <sha256>]");
        return ExitCode::from(2);
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(pin) = &pin {
        if let Err(e) = spec::verify_pin(&bytes, pin) {
            eprintln!("REFUSED: {e}");
            return ExitCode::FAILURE;
        }
        println!("pin verified: {pin}");
    }
    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("REFUSED: spec is not valid JSON: {e}");
            return ExitCode::FAILURE;
        }
    };
    match spec::validate_spec(&value) {
        Ok(()) => {
            println!(
                "spec OK: {} (pin {})",
                value["character"].as_str().unwrap_or("?"),
                spec::spec_pin(&bytes)
            );
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for e in &errors {
                eprintln!("REFUSED: spec defect at {e}");
            }
            ExitCode::FAILURE
        }
    }
}

/// tessitura oracle-verify <manifest.json> [--host <host>]
/// Verifies manifest entries for one host (default: primo) by hash.
fn oracle_verify(args: &[String]) -> ExitCode {
    let mut host = "primo".to_string();
    let mut path: Option<&String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--host" => {
                if let Some(h) = args.get(i + 1) {
                    host = h.clone();
                }
                i += 2;
            }
            _ => {
                if path.is_none() {
                    path = Some(&args[i]);
                }
                i += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("usage: tessitura oracle-verify <manifest.json> [--host <host>]");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let manifest = match OracleManifest::load(&text) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("REFUSED: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = 0;
    for entry in manifest.entries.iter().filter(|e| e.host == host) {
        let status = OracleManifest::verify_entry(entry);
        match &status {
            EntryStatus::Verified => {
                println!("{} {} VERIFIED {}", entry.oracle, entry.role, entry.path);
            }
            other => {
                failed += 1;
                println!("{} {} {:?} {}", entry.oracle, entry.role, other, entry.path);
            }
        }
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        eprintln!("{failed} oracle entries failed verification");
        ExitCode::FAILURE
    }
}
