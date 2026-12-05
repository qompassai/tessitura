//! tessitura CLI: the by-hand face of the builder. Every subcommand is
//! a thin call into `tessitura_core`; nothing lives here that the
//! library does not expose.

use std::process::ExitCode;
use tessitura_core::oracle::{EntryStatus, OracleManifest};
use tessitura_core::spec;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("t1-build") => {
            cmd_t1_build(
                args.get(2).expect("spec path"),
                args.get(3).expect("out path"),
            );
            ExitCode::SUCCESS
        }
        Some("--version") | Some("version") => {
            println!("tessitura {}", tessitura_core::crate_version());
            ExitCode::SUCCESS
        }
        Some("validate") => validate(&args[2..]),
        Some("validate-bab") => validate_bab(&args[2..]),
        Some("bab-dump") => bab_dump(&args[2..]),
        Some("oracle-verify") => oracle_verify(&args[2..]),
        _ => {
            eprintln!(
                "tessitura {} — usage: tessitura <validate|validate-bab|bab-dump|oracle-verify|version> …\n\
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

/// tessitura validate-bab <spec.json>
/// The bab-spec/1 dialect's by-hand face: validation only, against
/// the frozen dialect in `tessitura_core::bab_spec`. The census pin
/// is a field of the document itself and is checked by the
/// validator against the pin of record.
fn validate_bab(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: tessitura validate-bab <spec.json>");
        return ExitCode::from(2);
    };
    if args.len() > 1 {
        eprintln!("unexpected argument: {}", args[1]);
        return ExitCode::from(2);
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("REFUSED: spec is not valid JSON: {e}");
            return ExitCode::FAILURE;
        }
    };
    match tessitura_core::bab_spec::validate_bab_spec(&value) {
        Ok(()) => {
            println!(
                "bab-spec OK: {} (pin {})",
                value["record"].as_str().unwrap_or("?"),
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

/// tessitura bab-dump [--perturb] <out.bin>
/// Build the neutral BaB body (the bab-spec/1 dialect's geometry,
/// phase A1) and write the measurement dump of the absorption
/// record §A1.0. `--perturb` builds from the planted-perturbation
/// tables instead — the equivalence gate's positive control; its
/// dump must FAIL the diff against the builder of record.
fn bab_dump(args: &[String]) -> ExitCode {
    let mut perturb = false;
    let mut path: Option<&String> = None;
    for arg in args {
        match arg.as_str() {
            "--perturb" => perturb = true,
            other => {
                if path.is_none() {
                    path = Some(arg);
                } else {
                    eprintln!("unexpected argument: {other}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    let Some(path) = path else {
        eprintln!("usage: tessitura bab-dump [--perturb] <out.bin>");
        return ExitCode::from(2);
    };
    let tables = if perturb {
        tessitura_core::bab_geometry::BabTables::planted_perturbation()
    } else {
        tessitura_core::bab_geometry::BabTables::of_record()
    };
    let body = tessitura_core::bab_geometry::build_bab_body(&tables);
    let bytes = tessitura_core::bab_geometry::dump_bytes(&body);
    match std::fs::write(path, &bytes) {
        Ok(()) => {
            println!(
                "bab dump{}: {} verts, {} faces, {} bytes -> {path}",
                if perturb { " (perturbed)" } else { "" },
                body.part.verts.len(),
                body.part.faces.len(),
                bytes.len()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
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

fn cmd_t1_build(spec_path: &str, out_path: &str) {
    let raw = std::fs::read_to_string(spec_path).expect("spec file");
    let specv: serde_json::Value = serde_json::from_str(&raw).expect("spec json");
    let scaled = tessitura_core::spec::scale_spec(&specv).expect("spec scales");
    let torso = tessitura_core::geometry::build_torso(&scaled);
    let pelvis = tessitura_core::geometry::build_pelvis_legs(&scaled);
    let head_loft = tessitura_core::geometry::build_head_loft(&scaled);
    let (head, anchors, _neck) = tessitura_core::geometry::build_head(&scaled);
    let body_for_morphs = tessitura_core::geometry::assemble_body(&scaled);
    let morphs = tessitura_core::geometry::compute_morphs(&body_for_morphs, 289, &anchors);
    let (arm_l, _, wrist_l) = tessitura_core::geometry::build_arm(&scaled, 1.0);
    let (arm_r, _, wrist_r) = tessitura_core::geometry::build_arm(&scaled, -1.0);
    let (hand_l, hand_chains_l, hand_tail_l) =
        tessitura_core::geometry::build_hand(&scaled, wrist_l, 1.0);
    let (hand_r, hand_chains_r, hand_tail_r) =
        tessitura_core::geometry::build_hand(&scaled, wrist_r, -1.0);
    let dump = |p: &tessitura_core::part::Part| -> serde_json::Value {
        serde_json::json!({
            "name": p.name,
            "verts": p.verts,
            "faces": p.faces.iter().map(|f| serde_json::json!([f.indices, f.material])).collect::<Vec<_>>(),
            "zones": p.zones,
            "weights": p.weights.iter().map(|ws| ws.iter().map(|(b, w)| serde_json::json!([b, w])).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "uvs": p.uvs,
        })
    };
    let out = serde_json::json!({
        "torso": dump(&torso), "pelvis": dump(&pelvis), "head_loft": dump(&head_loft),
        "arm_l": dump(&arm_l), "arm_r": dump(&arm_r),
        "hand_l": dump(&hand_l), "hand_r": dump(&hand_r),
        "hand_chains_l": hand_chains_l, "hand_chains_r": hand_chains_r,
        "hand_tail_l": hand_tail_l, "hand_tail_r": hand_tail_r,
        "head": dump(&head), "anchors": anchors,
        "body": dump(&body_for_morphs),
        "morphs": morphs,
        "bones": tessitura_core::geometry::bone_table(&scaled, &hand_chains_l, &hand_chains_r),
    });
    std::fs::write(out_path, serde_json::to_string(&out).expect("json")).expect("write out");
    println!("wrote {out_path}");
}
