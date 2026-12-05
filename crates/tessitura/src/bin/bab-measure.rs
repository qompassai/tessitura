//! The measure layer's by-hand face: the shared proportion
//! definition and its instrument, driven from the command line
//! exactly as they are driven from code (dual-usability). The
//! verbs live in this sibling bin rather than the main CLI so
//! the C12 branch never touches the CLI file another lane is
//! editing; folding them into `tessitura` proper is a
//! landing-time act, named in the lane record.
//!
//! Usage:
//!   bab-measure definition
//!       Print the `proportion-definition/1` artefact as JSON.
//!   bab-measure measure <dump.bin> [--measures <defs.json>]
//!       Measure a BABDUMP1 dump; print the sheet (values in
//!       mm, refusals by name). `--measures` takes a definition
//!       set as JSON (an artefact document or a bare measures
//!       array) — the instrument reading its definitions as
//!       data; without it, the definitions of record are used.
//!   bab-measure validate <constraint.json>
//!       Validate a `proportion-constraint/1` document.
//!   bab-measure check <constraint.json> <dump.bin>
//!       Validate, measure, and print per-constraint verdicts.
//!       Exit 0 iff every constraint passes.

use std::process::ExitCode;

use serde_json::Value;
use tessitura_core::bab_measure::{
    check_constraint, measure, measure_defs_of_record, read_dump, MeasureDef,
};
use tessitura_core::bab_proportion::{definition_json, validate_constraint};

fn load_defs(path: Option<&str>) -> Result<Vec<MeasureDef>, String> {
    match path {
        None => Ok(measure_defs_of_record()),
        Some(path) => {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            let doc: Value =
                serde_json::from_str(&text).map_err(|e| format!("{path}: not JSON: {e}"))?;
            let rows = doc
                .get("measures")
                .and_then(Value::as_array)
                .or_else(|| doc.as_array())
                .ok_or_else(|| format!("{path}: no measures array"))?;
            rows.iter()
                .map(MeasureDef::from_json)
                .collect::<Result<_, _>>()
                .map_err(|e| e.0)
        }
    }
}

fn load_dump(path: &str) -> Result<tessitura_core::bab_measure::Dump, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    read_dump(&bytes).map_err(|e| e.0)
}

fn load_json(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: not JSON: {e}"))
}

fn report_validation(doc: &Value) -> Result<(), ExitCode> {
    match validate_constraint(doc) {
        Ok(()) => Ok(()),
        Err(errors) => {
            for e in &errors {
                eprintln!("{e}");
            }
            Err(ExitCode::from(2))
        }
    }
}

fn run(args: &[String]) -> Result<(), ExitCode> {
    let fail = |msg: String| -> ExitCode {
        eprintln!("bab-measure: {msg}");
        ExitCode::from(2)
    };
    match args.first().map(String::as_str) {
        Some("definition") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&definition_json()).unwrap()
            );
            Ok(())
        }
        Some("measure") => {
            let dump_path = args
                .get(1)
                .ok_or_else(|| fail("measure needs a dump path".into()))?;
            let defs_path = if args.get(2).map(String::as_str) == Some("--measures") {
                args.get(3).map(String::as_str)
            } else {
                None
            };
            let defs = load_defs(defs_path).map_err(fail)?;
            let dump = load_dump(dump_path).map_err(fail)?;
            let sheet = measure(&dump, &defs);
            println!(
                "{}",
                serde_json::to_string_pretty(&sheet.to_json()).unwrap()
            );
            Ok(())
        }
        Some("validate") => {
            let path = args
                .get(1)
                .ok_or_else(|| fail("validate needs a path".into()))?;
            let doc = load_json(path).map_err(fail)?;
            report_validation(&doc)?;
            println!("valid");
            Ok(())
        }
        Some("check") => {
            let cpath = args
                .get(1)
                .ok_or_else(|| fail("check needs a constraint path".into()))?;
            let dpath = args
                .get(2)
                .ok_or_else(|| fail("check needs a dump path".into()))?;
            let doc = load_json(cpath).map_err(fail)?;
            report_validation(&doc)?;
            let dump = load_dump(dpath).map_err(fail)?;
            let sheet = measure(&dump, &measure_defs_of_record());
            let verdicts = check_constraint(&doc, &sheet);
            let all_pass = verdicts.iter().all(|v| v.pass);
            let out: Vec<Value> = verdicts.iter().map(|v| v.to_json()).collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "all_pass": all_pass,
                    "verdicts": out,
                }))
                .unwrap()
            );
            if all_pass {
                Ok(())
            } else {
                Err(ExitCode::from(1))
            }
        }
        _ => Err(fail(
            "usage: bab-measure <definition|measure|validate|check> …".into(),
        )),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}
