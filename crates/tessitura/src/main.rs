//! tessitura CLI: the by-hand face of the builder. Every subcommand is
//! a thin call into `tessitura_core`; nothing lives here that the
//! library does not expose.

use std::process::ExitCode;
use tessitura_core::oracle::{EntryStatus, OracleManifest};
use tessitura_core::fieldcheck::Law;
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
        Some("validate-bab-head") => validate_bab_head(&args[2..]),
        Some("bab-dump") => bab_dump(&args[2..]),
        Some("bab-build") => bab_build(&args[2..]),
        Some("bab-spec") => bab_spec(&args[2..]),
        Some("bab-landmarks") => bab_landmarks(&args[2..]),
        Some("bab-seat") => bab_seat(&args[2..]),
        Some("oracle-verify") => oracle_verify(&args[2..]),
        Some("fieldcheck-split") => fieldcheck_split(&args[2..]),
        Some("fieldcheck-report") => fieldcheck_report(&args[2..]),
        Some("fieldcheck-controls") => fieldcheck_controls(&args[2..]),
        Some("fieldcheck-pilots") => fieldcheck_pilots(&args[2..]),
        Some("fieldcheck-eye") => fieldcheck_eye(&args[2..]),
        Some("fieldcheck-mouth") => fieldcheck_mouth(&args[2..]),
        Some("fieldcheck-zones") => fieldcheck_zones(&args[2..]),
        Some("fieldcheck-integrated") => fieldcheck_integrated(&args[2..]),
        _ => {
            eprintln!(
                "tessitura {} — usage: tessitura <validate|validate-bab|validate-bab-head|bab-dump|bab-build|bab-spec|bab-landmarks|bab-seat|oracle-verify|fieldcheck-split|fieldcheck-report|fieldcheck-controls|fieldcheck-pilots|fieldcheck-eye|fieldcheck-mouth|fieldcheck-zones|fieldcheck-integrated|version> …\n\
                 (build, census, battery, derive-rig, springs land per tranche)",
                tessitura_core::crate_version()
            );
            ExitCode::from(2)
        }
    }
}

/// XDG config file for tessitura (Owner ruling 2026-12-15).
///
/// Tessitura reads `$XDG_CONFIG_HOME/tessitura/tessitura.toml` (the
/// config home falls back to `$HOME/.config` when the variable is
/// unset or empty). A missing file is not an error: the compiled
/// defaults apply. A present file must parse, else the run fails
/// naming the file. Precedence is always `--density` flag > config
/// file > compiled default.
///
/// The one key today is `default_density`: the density profile the
/// bab-* verbs use when `--density` is not given (profiles of
/// record: cage, d22k; compiled default: cage).
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    default_density: Option<String>,
}

/// Resolve the config file path: `$XDG_CONFIG_HOME/tessitura/tessitura.toml`,
/// the config home falling back to `$HOME/.config`. `None` when
/// neither variable names a home.
fn config_file_path(
    xdg_config_home: Option<&str>,
    home: Option<&str>,
) -> Option<std::path::PathBuf> {
    let non_empty =
        |value: Option<&str>| value.filter(|text| !text.is_empty()).map(std::path::PathBuf::from);
    let base = non_empty(xdg_config_home)
        .or_else(|| non_empty(home).map(|home| home.join(".config")))?;
    Some(base.join("tessitura").join("tessitura.toml"))
}

/// Parse config file text; malformed content is an error naming the
/// file, never a silent fall-through.
fn parse_file_config(text: &str) -> Result<FileConfig, String> {
    toml::from_str(text).map_err(|error| format!("tessitura.toml: {error}"))
}

/// Load the config file for this process: a missing file yields the
/// empty config; a present file that cannot be read or parsed is an
/// error naming the path.
fn load_file_config() -> Result<FileConfig, String> {
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    let Some(path) = config_file_path(xdg.as_deref(), home.as_deref()) else {
        return Ok(FileConfig::default());
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_file_config(&text).map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(FileConfig::default()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// The density a bab-* verb uses when `--density` is not given: the
/// config file's `default_density` when set, else the compiled
/// default (cage). A config value that names no profile of record is
/// refused by name, exactly like an unknown `--density` value.
fn default_density() -> (tessitura_core::bab_spec::Sampling, &'static str) {
    let config = match load_file_config() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("tessitura: {e}");
            std::process::exit(2);
        }
    };
    match config.default_density.as_deref() {
        Some(name) => match tessitura_core::bab_spec::density_profile(name) {
            Some(sampling) => (
                sampling,
                tessitura_core::bab_spec::profile_name(sampling)
                    .expect("a resolved profile has a name"),
            ),
            None => {
                eprintln!(
                    "unknown density profile \"{name}\" in tessitura.toml (profiles of record: cage, d22k)"
                );
                std::process::exit(2);
            }
        },
        None => (tessitura_core::bab_spec::Sampling::CAGE, "cage"),
    }
}

/// Resolve a `--density <profile>` value to the sampling of
/// record it pins (assessment §A4.0); an unknown name is
/// refused by name.
fn density_sampling(
    name: &str,
) -> Result<(tessitura_core::bab_spec::Sampling, &'static str), ExitCode> {
    match tessitura_core::bab_spec::density_profile(name) {
        Some(s) => Ok((
            s,
            tessitura_core::bab_spec::profile_name(s).expect("a resolved profile has a name"),
        )),
        None => {
            eprintln!("unknown density profile \"{name}\" (profiles of record: cage, d22k)");
            Err(ExitCode::from(2))
        }
    }
}

/// tessitura bab-spec [--density <profile>] <out.json>
/// Write the neutral bab-spec/1 document at a density
/// profile of record (cage by default): the by-hand face of
/// the pinned density block — the document `validate-bab`
/// checks, and the A4 gate's tamper control mutates.
fn bab_spec(args: &[String]) -> ExitCode {
    let mut density: Option<String> = None;
    let mut path: Option<&String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--density" => {
                density = args.get(i + 1).cloned();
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
        eprintln!("usage: tessitura bab-spec [--density <profile>] <out.json>");
        return ExitCode::from(2);
    };
    let (sampling, name) = match density.as_deref() {
        Some(n) => match density_sampling(n) {
            Ok(v) => v,
            Err(c) => return c,
        },
        None => default_density(),
    };
    let doc = tessitura_core::bab_spec::neutral_spec_s(sampling);
    let text = serde_json::to_string_pretty(&doc).expect("spec serialises");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("bab-spec (density profile {name}) -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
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

/// tessitura bab-dump [--perturb] [--density <profile>] <out.bin>
/// Build the neutral BaB body (the bab-spec/1 dialect's geometry,
/// phase A1) and write the measurement dump of the absorption
/// record §A1.0. `--perturb` builds from the planted-perturbation
/// tables instead — the equivalence gate's positive control; its
/// dump must FAIL the diff against the builder of record.
fn bab_dump(args: &[String]) -> ExitCode {
    let mut perturb = false;
    let mut density: Option<String> = None;
    let mut path: Option<&String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--perturb" => {
                perturb = true;
                i += 1;
            }
            "--density" => {
                density = args.get(i + 1).cloned();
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
        eprintln!("usage: tessitura bab-dump [--perturb] [--density <profile>] <out.bin>");
        return ExitCode::from(2);
    };
    let (sampling, _name) = match density.as_deref() {
        Some(n) => match density_sampling(n) {
            Ok(v) => v,
            Err(c) => return c,
        },
        None => default_density(),
    };
    let tables = if perturb {
        tessitura_core::bab_geometry::BabTables::planted_perturbation()
    } else {
        tessitura_core::bab_geometry::BabTables::of_record()
    };
    let body = tessitura_core::bab_geometry::build_bab_body_s(&tables, sampling);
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

/// tessitura bab-build --census <census.json> [--gains-out <gains.json>] [--density <profile>] <out.bin>
/// tessitura bab-build --gains <gains.json> [--density <profile>] <out.bin>
/// The full BaB build (absorption phase A2): geometry, weight
/// fields, the 51 parameter rules, and calibration. The
/// derive/apply split is the verb's own shape: `--census`
/// derives gains from the pin-verified census of record;
/// `--gains` applies frozen gains and never reads the census,
/// so a body calibrated once at the cage rebuilds identically
/// from its gains alone. Prints the content hash, gains, and
/// calibration notes in the builder of record's report shape.
fn bab_build(args: &[String]) -> ExitCode {
    use tessitura_core::bab_params;
    let mut census_path: Option<&String> = None;
    let mut gains_path: Option<&String> = None;
    let mut gains_out: Option<&String> = None;
    let mut density: Option<String> = None;
    let mut out_path: Option<&String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--census" => {
                census_path = args.get(i + 1);
                i += 2;
            }
            "--gains" => {
                gains_path = args.get(i + 1);
                i += 2;
            }
            "--gains-out" => {
                gains_out = args.get(i + 1);
                i += 2;
            }
            "--density" => {
                density = args.get(i + 1).cloned();
                i += 2;
            }
            other => {
                if out_path.is_none() {
                    out_path = Some(&args[i]);
                } else {
                    eprintln!("unexpected argument: {other}");
                    return ExitCode::from(2);
                }
                i += 1;
            }
        }
    }
    let Some(out_path) = out_path else {
        eprintln!(
            "usage: tessitura bab-build (--census <census.json> | --gains <gains.json>) [--gains-out <gains.json>] [--density <profile>] <out.bin>"
        );
        return ExitCode::from(2);
    };
    let (sampling, profile) = match density.as_deref() {
        Some(n) => match density_sampling(n) {
            Ok(v) => v,
            Err(c) => return c,
        },
        None => default_density(),
    };
    let gains_source = if census_path.is_some() {
        "derive"
    } else {
        "apply"
    };
    let build = match (census_path, gains_path) {
        (Some(path), None) => {
            let bytes = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("cannot read census {path}: {e}");
                    return ExitCode::from(2);
                }
            };
            let targets = match bab_params::targets_from_census(&bytes) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("bab-build refused: {e}");
                    return ExitCode::FAILURE;
                }
            };
            bab_params::build_with_derived_s(&targets, sampling)
        }
        (None, Some(path)) => {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("cannot read gains {path}: {e}");
                    return ExitCode::from(2);
                }
            };
            let parsed: Result<serde_json::Value, _> = serde_json::from_str(&text);
            let gains = match parsed {
                Ok(serde_json::Value::Object(map)) => {
                    let mut gains = std::collections::BTreeMap::new();
                    for (k, v) in map {
                        match v.as_f64() {
                            Some(g) => {
                                gains.insert(k, g);
                            }
                            None => {
                                eprintln!("bab-build refused: gain for {k} is not a number");
                                return ExitCode::FAILURE;
                            }
                        }
                    }
                    gains
                }
                Ok(_) => {
                    eprintln!("bab-build refused: gains file is not a JSON object");
                    return ExitCode::FAILURE;
                }
                Err(e) => {
                    eprintln!("bab-build refused: gains file is not valid JSON: {e}");
                    return ExitCode::FAILURE;
                }
            };
            bab_params::build_with_gains_s(&gains, sampling)
        }
        _ => {
            eprintln!("bab-build needs exactly one of --census or --gains");
            return ExitCode::from(2);
        }
    };
    let build = match build {
        Ok(b) => b,
        Err(e) => {
            eprintln!("bab-build refused: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(path) = gains_out {
        let map: serde_json::Map<String, serde_json::Value> = build
            .gains
            .iter()
            .map(|g| (g.name.to_string(), serde_json::json!(g.gain)))
            .collect();
        let text =
            serde_json::to_string_pretty(&serde_json::Value::Object(map)).expect("gains serialise");
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("cannot write gains {path}: {e}");
            return ExitCode::from(2);
        }
    }
    let bytes = bab_params::param_dump_bytes(&build);
    match std::fs::write(out_path, &bytes) {
        Ok(()) => {
            let gains_json: serde_json::Map<String, serde_json::Value> = build
                .gains
                .iter()
                .map(|g| {
                    (
                        g.name.to_string(),
                        serde_json::json!((g.gain * 10000.0).round() / 10000.0),
                    )
                })
                .collect();
            let notes_json: serde_json::Map<String, serde_json::Value> = build
                .gains
                .iter()
                .map(|g| (g.name.to_string(), serde_json::json!(g.note)))
                .collect();
            println!("RUST_BUILDER_HASH {}", bab_params::content_hash(&build));
            println!(
                "RUST_BUILDER_GAINS {}",
                serde_json::Value::Object(gains_json)
            );
            println!(
                "RUST_BUILDER_NOTES {}",
                serde_json::Value::Object(notes_json)
            );
            println!(
                "RUST_BUILDER_COUNTS verts={} faces={} params={}",
                build.body.part.verts.len(),
                build.body.part.faces.len(),
                build.gains.len()
            );
            println!(
                "RUST_BUILDER_SAMPLING profile={profile} main_ring={} arm_ring={} densify_levels={}",
                sampling.main_ring, sampling.arm_ring, sampling.densify_levels
            );
            println!("RUST_BUILDER_GAINS_SOURCE {gains_source}");
            println!("RUST_BUILDER_GAINS_HASH {}", bab_params::gains_hash(&build));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {out_path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura bab-landmarks <in.bin> <out.json>
/// Measure a BABMEAS1 dump (basis f64 + named f32 deltas)
/// with the Rust landmark instrument and write the report
/// JSON: the basis landmark table and, per delta, the flat
/// landmark deltas, max displacement, moved count, peak
/// band + histogram, and amplitude band — the report the
/// parity harness compares against the Python instrument's.
fn bab_landmarks(args: &[String]) -> ExitCode {
    use tessitura_core::bab_landmarks;
    let (Some(in_path), Some(out_path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura bab-landmarks <in.bin> <out.json>");
        return ExitCode::from(2);
    };
    let bytes = match std::fs::read(in_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {in_path}: {e}");
            return ExitCode::from(2);
        }
    };
    let (basis, deltas) = match parse_meas_dump(&bytes) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("bab-landmarks refused: {e}");
            return ExitCode::FAILURE;
        }
    };
    let report = bab_landmarks::measure_dump(&basis, &deltas);
    let text = serde_json::to_string_pretty(&report).expect("report serialises");
    match std::fs::write(out_path, text) {
        Ok(()) => {
            println!(
                "bab landmarks: {} verts, {} deltas -> {out_path}",
                basis.len(),
                deltas.len()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {out_path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// Parse a BABMEAS1 measurement dump: magic, u32 vert count,
/// basis f64 triples, u32 delta count, then per delta a
/// u16-length-prefixed name and f32 triples (read as f64,
/// the parity gate's own cast). Truncated or oversized
/// input is refused by name; all sizes are checked before
/// any allocation is trusted.
/// A parsed measurement dump: the basis plus one named
/// delta per parameter.
type MeasDump = (Vec<[f64; 3]>, Vec<(String, Vec<[f64; 3]>)>);

fn parse_meas_dump(bytes: &[u8]) -> Result<MeasDump, String> {
    fn take<'a>(bytes: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], String> {
        let end = pos
            .checked_add(len)
            .filter(|e| *e <= bytes.len())
            .ok_or_else(|| "measurement dump is truncated".to_string())?;
        let slice = &bytes[*pos..end];
        *pos = end;
        Ok(slice)
    }
    let mut pos = 0usize;
    if take(bytes, &mut pos, 8)? != b"BABMEAS1" {
        return Err("not a BABMEAS1 measurement dump".to_string());
    }
    let n = u32::from_le_bytes(take(bytes, &mut pos, 4)?.try_into().unwrap()) as usize;
    if n == 0 || n > 1_000_000 {
        return Err(format!("implausible vert count {n}"));
    }
    let raw = take(bytes, &mut pos, n * 24)?;
    let mut basis = Vec::with_capacity(n);
    for chunk in raw.as_chunks::<24>().0 {
        basis.push([
            f64::from_le_bytes(chunk[0..8].try_into().unwrap()),
            f64::from_le_bytes(chunk[8..16].try_into().unwrap()),
            f64::from_le_bytes(chunk[16..24].try_into().unwrap()),
        ]);
    }
    let n_deltas = u32::from_le_bytes(take(bytes, &mut pos, 4)?.try_into().unwrap()) as usize;
    if n_deltas > 512 {
        return Err(format!("implausible delta count {n_deltas}"));
    }
    let mut deltas = Vec::with_capacity(n_deltas);
    for _ in 0..n_deltas {
        let name_len = u16::from_le_bytes(take(bytes, &mut pos, 2)?.try_into().unwrap()) as usize;
        let name_bytes = take(bytes, &mut pos, name_len)?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| "delta name is not UTF-8".to_string())?;
        let raw = take(bytes, &mut pos, n * 12)?;
        let mut delta = Vec::with_capacity(n);
        for chunk in raw.as_chunks::<12>().0 {
            delta.push([
                f32::from_le_bytes(chunk[0..4].try_into().unwrap()) as f64,
                f32::from_le_bytes(chunk[4..8].try_into().unwrap()) as f64,
                f32::from_le_bytes(chunk[8..12].try_into().unwrap()) as f64,
            ]);
        }
        deltas.push((name, delta));
    }
    if pos != bytes.len() {
        return Err("measurement dump has trailing bytes".to_string());
    }
    Ok((basis, deltas))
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
    let morphs =
        tessitura_core::geometry::compute_morphs(&body_for_morphs, 289, &anchors, &scaled);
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
        "pinned_class_label": tessitura_core::PINNED_CLASS_LABEL,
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

/// tessitura validate-bab-head <head-spec.json>
/// Validate a `bab-head-spec/1` document (absorption A3):
/// fail-closed, every defect named.
fn validate_bab_head(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: tessitura validate-bab-head <head-spec.json>");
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
            eprintln!("REFUSED: head spec is not valid JSON: {e}");
            return ExitCode::FAILURE;
        }
    };
    match tessitura_core::bab_head::parse_head_spec(&value) {
        Ok(spec) => {
            println!(
                "bab-head-spec OK: eye_spacing {} eye_z {} mouth_z {} brow_z {}",
                spec.eye_spacing, spec.eye_z, spec.mouth_z, spec.brow_z
            );
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for e in &errors {
                eprintln!("REFUSED: {e}");
            }
            ExitCode::FAILURE
        }
    }
}

/// tessitura bab-seat --factory <heir-spec.json> [--plant
/// z-offset|radii|no-blend] [--bones-out <bones.json>]
/// [--density <profile>] <head-spec.json> <out.json>
///
/// The head-seat gate run (absorption A3): validate the
/// head spec, assemble the seated build, measure the seat
/// against the factory reference class (the heir spec
/// through the factory's own path), and write the report
/// (gates + census). Exit 0 iff every gate passes. The
/// --plant modes are the verifier-clause controls: each
/// must FAIL, naming its defect.
fn bab_seat(args: &[String]) -> ExitCode {
    use tessitura_core::bab_seat::SeatPlant;
    let mut factory_path: Option<String> = None;
    let mut bones_out: Option<String> = None;
    let mut density: Option<String> = None;
    let mut plant = SeatPlant::None;
    let mut positional: Vec<&String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--factory" => {
                factory_path = args.get(i + 1).cloned();
                i += 2;
            }
            "--bones-out" => {
                bones_out = args.get(i + 1).cloned();
                i += 2;
            }
            "--density" => {
                density = args.get(i + 1).cloned();
                i += 2;
            }
            "--plant" => {
                plant = match args.get(i + 1).map(String::as_str) {
                    Some("z-offset") => SeatPlant::ZOffset(0.005),
                    Some("radii") => SeatPlant::RadiiScale(1.10),
                    Some("no-blend") => SeatPlant::NoBlend,
                    other => {
                        eprintln!("unknown --plant mode: {other:?}");
                        return ExitCode::from(2);
                    }
                };
                i += 2;
            }
            _ => {
                positional.push(&args[i]);
                i += 1;
            }
        }
    }
    let (Some(factory_path), Some(head_path), Some(out_path)) = (
        factory_path,
        positional.first().copied(),
        positional.get(1).copied(),
    ) else {
        eprintln!(
            "usage: tessitura bab-seat --factory <heir-spec.json> [--plant z-offset|radii|no-blend] [--bones-out <bones.json>] [--density <profile>] <head-spec.json> <out.json>"
        );
        return ExitCode::from(2);
    };
    let read_json = |p: &str| -> Result<serde_json::Value, ExitCode> {
        let bytes = std::fs::read(p).map_err(|e| {
            eprintln!("cannot read {p}: {e}");
            ExitCode::from(2)
        })?;
        serde_json::from_slice(&bytes).map_err(|e| {
            eprintln!("REFUSED: {p} is not valid JSON: {e}");
            ExitCode::FAILURE
        })
    };
    let head_doc = match read_json(head_path) {
        Ok(v) => v,
        Err(c) => return c,
    };
    let head_spec = match tessitura_core::bab_head::parse_head_spec(&head_doc) {
        Ok(s) => s,
        Err(errors) => {
            for e in &errors {
                eprintln!("REFUSED: {e}");
            }
            return ExitCode::FAILURE;
        }
    };
    let factory_raw = match read_json(&factory_path) {
        Ok(v) => v,
        Err(c) => return c,
    };
    let factory_scaled = match spec::scale_spec(&factory_raw) {
        Ok(v) => v,
        Err(errors) => {
            for e in &errors {
                eprintln!("REFUSED (factory spec): {e}");
            }
            return ExitCode::FAILURE;
        }
    };
    if let Some(path) = &bones_out {
        let doc = tessitura_core::bab_merged::merged_bones_document(&head_spec);
        let text = serde_json::to_string_pretty(&doc).expect("artefact serialises");
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("cannot write {path}: {e}");
            return ExitCode::from(2);
        }
        println!("merged bones artefact -> {path}");
    }
    let (sampling, _profile) = match density.as_deref() {
        Some(n) => match density_sampling(n) {
            Ok(v) => v,
            Err(c) => return c,
        },
        None => default_density(),
    };
    let report =
        tessitura_core::bab_seat::seat_report_s(&head_spec, plant, &factory_scaled, sampling);
    let text = serde_json::to_string_pretty(&report).expect("report serialises");
    if let Err(e) = std::fs::write(out_path, text) {
        eprintln!("cannot write {out_path}: {e}");
        return ExitCode::from(2);
    }
    let mut all_pass = true;
    for g in report["gates"].as_array().expect("gates") {
        let pass = g["pass"].as_bool().unwrap_or(false);
        all_pass &= pass;
        println!(
            "{} {} — {}",
            if pass { "PASS" } else { "FAIL" },
            g["gate"].as_str().unwrap_or("?"),
            g["measured"]
        );
    }
    println!("seat report -> {out_path}");
    if all_pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// tessitura fieldcheck-split <out.json>
/// Write the pre-registered Class M holdout partition
/// (R2A-PREREG (a)) as inspectable JSON.
fn fieldcheck_split(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: tessitura fieldcheck-split <out.json>");
        return ExitCode::from(2);
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let split = tessitura_core::fieldcheck::full_split(&entries);
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-split/1",
        "split": split,
    });
    let text = serde_json::to_string_pretty(&doc).expect("split serialises");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-split -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-report <manifest.json> <out.json>
/// Per-channel report (Layer-1 native / Check A / Check B /
/// Check C) for the baseline interpolant, with the foreign
/// position sets read from the manifest's O4 dumps.
fn fieldcheck_report(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-report <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_foreign_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-report: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let baseline =
        tessitura_core::fieldcheck::BaselineLaw::from_entries(&entries, "baseline interpolant");
    let reports = tessitura_core::fieldcheck::channel_reports(&baseline, &dumps, &entries);
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-report/1",
        "law": baseline.describe(),
        "channels": reports,
    });
    let text = serde_json::to_string_pretty(&doc).expect("report serialises");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-report -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-controls <manifest.json> <out.json>
/// Run the four pre-registered R2a controls (decoy,
/// label-swap, coefficient-perturbation, continuous
/// artefact) and write their outcomes as JSON.
fn fieldcheck_controls(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-controls <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_foreign_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-controls: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let controls = tessitura_core::fieldcheck::run_controls(&dumps, &entries);
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-controls/1",
        "controls": controls,
    });
    let text = serde_json::to_string_pretty(&doc).expect("controls serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-controls -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-zones <manifest.json> <out.json>
/// The R2b zone gate: the landmark form of head-loft zone
/// assignment applied to each O4 dump's own loft positions
/// with its own spec landmarks must reproduce the dump's
/// native assignment exactly on all four dumps, and be
/// stable at coincident points under x2 densified sampling.
fn fieldcheck_zones(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-zones <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_all_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-zones: {e}");
            return ExitCode::from(2);
        }
    };
    let gate = tessitura_core::fieldcheck::zone_gate(&dumps);
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-zones/1",
        "gate": gate,
    });
    let text = serde_json::to_string_pretty(&doc).expect("zones serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-zones -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-pilots <manifest.json> <out.json>
/// Per-channel field-check reports for the three R2a Lane B
/// pilot laws (Fac_Ebr_Sad, Fac_Eye_Sad, Fac_Pupil_Heart pupil
/// ring), each law's frozen coefficients carried in
/// tessitura_core::pilot_laws. Only the pilot channel's own
/// report is emitted per law, plus the fit-input enforcement
/// read for that channel's training subset.
fn fieldcheck_pilots(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-pilots <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_foreign_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-pilots: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let gated = tessitura_core::fieldcheck::gated_keys(&entries);
    let gs = tessitura_core::fieldcheck::groups(&entries);
    let laws: Vec<(Box<dyn Law>, &str)> = vec![
        (Box::new(tessitura_core::pilot_laws::BrowSadLaw), "Fac_Ebr_Sad"),
        (Box::new(tessitura_core::pilot_laws::EyeSadLaw), "Fac_Eye_Sad"),
        (
            Box::new(tessitura_core::pilot_laws::PupilHeartLaw),
            "Fac_Pupil_Heart",
        ),
    ];
    let mut pilots = Vec::new();
    for (law, channel) in &laws {
        let mut train = Vec::new();
        for ((c, _), g) in &gs {
            if c == channel {
                let (t, _) = tessitura_core::fieldcheck::split_group(g);
                train.extend(t);
            }
        }
        let fit_input_training_accepted =
            tessitura_core::fieldcheck::check_fit_input(&train, &gated).is_ok();
        let reports = tessitura_core::fieldcheck::channel_reports(&**law, &dumps, &entries);
        let report = reports
            .into_iter()
            .find(|r| r.channel == *channel)
            .expect("pilot channel report");
        pilots.push(serde_json::json!({
            "channel": channel,
            "fit_input_training_accepted": fit_input_training_accepted,
            "training_entries": train.len(),
            "report": report,
        }));
    }
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-pilots/1",
        "pilots": pilots,
    });
    let text = serde_json::to_string_pretty(&doc).expect("pilots serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-pilots -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-eye <manifest.json> <out.json>
/// Per-channel field-check reports for the four R2b Lane 2
/// eye-family laws (Fac_Eye_Angry, Fac_Eye_L_Open,
/// Fac_Eye_LowlidUp, Fac_Eye_L_Wink), each law's frozen
/// coefficients carried in tessitura_core::eye_laws. Only
/// each channel's own report is emitted per law, plus the
/// fit-input enforcement read for that channel's training
/// subset (the fieldcheck-pilots shape).
fn fieldcheck_eye(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-eye <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_foreign_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-eye: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let gated = tessitura_core::fieldcheck::gated_keys(&entries);
    let gs = tessitura_core::fieldcheck::groups(&entries);
    let laws: Vec<(Box<dyn Law>, &str)> = vec![
        (Box::new(tessitura_core::eye_laws::EyeAngryLaw), "Fac_Eye_Angry"),
        (Box::new(tessitura_core::eye_laws::EyeLOpenLaw), "Fac_Eye_L_Open"),
        (
            Box::new(tessitura_core::eye_laws::EyeLowlidUpLaw),
            "Fac_Eye_LowlidUp",
        ),
        (Box::new(tessitura_core::eye_laws::EyeLWinkLaw), "Fac_Eye_L_Wink"),
    ];
    let mut channels = Vec::new();
    for (law, channel) in &laws {
        let mut train = Vec::new();
        for ((c, _), g) in &gs {
            if c == channel {
                let (t, _) = tessitura_core::fieldcheck::split_group(g);
                train.extend(t);
            }
        }
        let fit_input_training_accepted =
            tessitura_core::fieldcheck::check_fit_input(&train, &gated).is_ok();
        let reports = tessitura_core::fieldcheck::channel_reports(&**law, &dumps, &entries);
        let report = reports
            .into_iter()
            .find(|r| r.channel == *channel)
            .expect("eye channel report");
        channels.push(serde_json::json!({
            "channel": channel,
            "fit_input_training_accepted": fit_input_training_accepted,
            "training_entries": train.len(),
            "report": report,
        }));
    }
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-eye/1",
        "channels": channels,
    });
    let text = serde_json::to_string_pretty(&doc).expect("eye reports serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-eye -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-mouth <manifest.json> <out.json>
/// Per-channel field-check reports for the eleven R2c Lane 1
/// mouth-family laws (the ten full visemes + Fac_Mth_Smile),
/// each law's frozen coefficients carried in
/// tessitura_core::mouth_laws. Only each channel's own report
/// is emitted per law, plus the fit-input enforcement read for
/// that channel's training subset (the fieldcheck-eye shape).
fn fieldcheck_mouth(args: &[String]) -> ExitCode {
    let (Some(manifest), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-mouth <manifest.json> <out.json>");
        return ExitCode::from(2);
    };
    let dumps = match tessitura_core::fieldcheck::load_foreign_dumps(manifest) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fieldcheck-mouth: {e}");
            return ExitCode::from(2);
        }
    };
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let gated = tessitura_core::fieldcheck::gated_keys(&entries);
    let gs = tessitura_core::fieldcheck::groups(&entries);
    let laws: Vec<(Box<dyn Law>, &str)> = vec![
        (Box::new(tessitura_core::mouth_laws::MthAaLaw), "Fac_Mth_Aa"),
        (Box::new(tessitura_core::mouth_laws::MthEeLaw), "Fac_Mth_Ee"),
        (Box::new(tessitura_core::mouth_laws::MthIiLaw), "Fac_Mth_Ii"),
        (Box::new(tessitura_core::mouth_laws::MthOoLaw), "Fac_Mth_Oo"),
        (Box::new(tessitura_core::mouth_laws::MthUuLaw), "Fac_Mth_Uu"),
        (Box::new(tessitura_core::mouth_laws::MthTalkLaw), "Fac_Mth_Talk"),
        (
            Box::new(tessitura_core::mouth_laws::MthLaughLaw),
            "Fac_Mth_Laugh",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthShoutLaw),
            "Fac_Mth_Shout",
        ),
        (Box::new(tessitura_core::mouth_laws::MthOpenLaw), "Fac_Mth_Open"),
        (
            Box::new(tessitura_core::mouth_laws::MthTriangleLaw),
            "Fac_Mth_Triangle",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthSmileLaw),
            "Fac_Mth_Smile",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthLUpLaw),
            "Fac_Mth_L_Up",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthLDownLaw),
            "Fac_Mth_L_Down",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthLInLaw),
            "Fac_Mth_L_In",
        ),
        (
            Box::new(tessitura_core::mouth_laws::MthLOutLaw),
            "Fac_Mth_L_Out",
        ),
    ];
    let mut channels = Vec::new();
    for (law, channel) in &laws {
        let mut train = Vec::new();
        for ((c, _), g) in &gs {
            if c == channel {
                let (t, _) = tessitura_core::fieldcheck::split_group(g);
                train.extend(t);
            }
        }
        let fit_input_training_accepted =
            tessitura_core::fieldcheck::check_fit_input(&train, &gated).is_ok();
        let reports = tessitura_core::fieldcheck::channel_reports(&**law, &dumps, &entries);
        let report = reports
            .into_iter()
            .find(|r| r.channel == *channel)
            .expect("mouth channel report");
        channels.push(serde_json::json!({
            "channel": channel,
            "fit_input_training_accepted": fit_input_training_accepted,
            "training_entries": train.len(),
            "report": report,
        }));
    }
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-mouth/1",
        "channels": channels,
    });
    let text = serde_json::to_string_pretty(&doc).expect("mouth reports serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-mouth -> {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

/// tessitura fieldcheck-integrated <spec.json> <out.json>
/// The R2d integration gate: build the spec's body through
/// the integrated build path (derived Class M laws in
/// compute_morphs; the adopted tables are NOT read by the
/// build) and gate the produced morphs three ways —
/// (1) Layer-1 Class M: every adopted table entry (gate
/// evidence, fieldcheck::adopted_entries) against the
/// produced field at its (zone, ordinal) position, band
/// max <= 0.5 mm / p95 <= 0.1 mm per channel;
/// (2) the eight DERIVED-BY-RELATION channels re-verified
/// mechanically on the produced fields (position mirrors,
/// Close = Wink_L + Wink_R, HalfClose = Close / 2);
/// (3) the six pure closed-form channels confirmed against
/// their closed forms on the produced fields.
fn fieldcheck_integrated(args: &[String]) -> ExitCode {
    let (Some(spec_path), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: tessitura fieldcheck-integrated <spec.json> <out.json>");
        return ExitCode::from(2);
    };
    let raw = std::fs::read_to_string(spec_path).expect("spec file");
    let specv: serde_json::Value = serde_json::from_str(&raw).expect("spec json");
    let scaled = tessitura_core::spec::scale_spec(&specv).expect("spec scales");
    let body = tessitura_core::geometry::assemble_body(&scaled);
    let (_head, anchors, _neck) = tessitura_core::geometry::build_head(&scaled);
    let head_offset = 289usize;
    let morphs = tessitura_core::geometry::compute_morphs(&body, head_offset, &anchors, &scaled);
    let nv = body.verts.len();
    // (zone, ordinal) per head vert, in head-local order
    // (the compute_morphs convention).
    let mut ordinal: Vec<u32> = Vec::new();
    let mut counts: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    for i in head_offset..nv {
        let z = body.zones[i].as_str();
        let o = counts.entry(z).or_insert(0);
        ordinal.push(*o);
        *o += 1;
    }
    let ord = |gi: usize| ordinal[gi - head_offset];
    let norm = |d: [f64; 3]| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let stats = |mut errs: Vec<f64>| -> (usize, f64, f64) {
        errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = errs.len();
        let max = errs.last().copied().unwrap_or(0.0);
        let p95 = if n == 0 {
            0.0
        } else {
            errs[(((n as f64) * 0.95).ceil() as usize).clamp(1, n) - 1]
        };
        (n, max * 1000.0, p95 * 1000.0)
    };
    // (1) Layer-1 over the adopted entries.
    let entries = tessitura_core::fieldcheck::adopted_entries();
    let mut by_channel: std::collections::BTreeMap<String, Vec<f64>> =
        std::collections::BTreeMap::new();
    for e in &entries {
        let field = morphs.get(&e.channel).expect("channel present");
        let mut found = None;
        for gi in head_offset..nv {
            if body.zones[gi] == e.zone && ord(gi) == e.ordinal {
                found = Some(gi);
                break;
            }
        }
        let gi = found.expect("adopted (zone, ordinal) present in build");
        let d = field[gi];
        by_channel.entry(e.channel.clone()).or_default().push(norm([
            d[0] - e.delta[0],
            d[1] - e.delta[1],
            d[2] - e.delta[2],
        ]));
    }
    let mut layer1 = Vec::new();
    let mut layer1_pass = true;
    for (channel, errs) in &by_channel {
        let (n, max_mm, p95_mm) = stats(errs.clone());
        let pass = max_mm <= 0.5 && p95_mm <= 0.1;
        layer1_pass &= pass;
        layer1.push(serde_json::json!({
            "channel": channel, "n": n, "max_mm": max_mm, "p95_mm": p95_mm,
            "band_max_mm": 0.5, "band_p95_mm": 0.1, "pass": pass,
        }));
    }
    // (2) Relations on the produced fields.
    let key = |v: [f64; 3]| -> (i64, i64, i64) {
        (
            (v[0] * 1e6).round() as i64,
            (v[1] * 1e6).round() as i64,
            (v[2] * 1e6).round() as i64,
        )
    };
    let mut by_pos: std::collections::HashMap<(i64, i64, i64), usize> =
        std::collections::HashMap::new();
    for (i, v) in body.verts.iter().enumerate() {
        by_pos.insert(key(*v), i);
    }
    let mirror_of = |i: usize| -> usize {
        let v = body.verts[i];
        by_pos.get(&key([-v[0], v[1], v[2]])).copied().unwrap_or(i)
    };
    let mirror_dev = |src_name: &str, dst_name: &str| -> f64 {
        let src = &morphs[src_name];
        let dst = &morphs[dst_name];
        let mut m = 0.0f64;
        for (i, &d) in src.iter().enumerate() {
            if d != [0.0; 3] {
                let j = mirror_of(i);
                let e = [-d[0], d[1], d[2]];
                let got = dst[j];
                m = m.max(norm([got[0] - e[0], got[1] - e[1], got[2] - e[2]]));
            }
        }
        m * 1000.0
    };
    let mut relations = Vec::new();
    let mut relations_pass = true;
    for (l, r) in [
        ("Fac_Eye_L_Wink", "Fac_Eye_R_Wink"),
        ("Fac_Eye_L_Open", "Fac_Eye_R_Open"),
        ("Fac_Mth_L_Up", "Fac_Mth_R_Up"),
        ("Fac_Mth_L_Down", "Fac_Mth_R_Down"),
        ("Fac_Mth_L_In", "Fac_Mth_R_In"),
        ("Fac_Mth_L_Out", "Fac_Mth_R_Out"),
    ] {
        let dev = mirror_dev(l, r);
        let pass = dev == 0.0;
        relations_pass &= pass;
        relations.push(serde_json::json!({
            "relation": format!("{r} = position-mirror({l})"),
            "max_dev_mm": dev, "pass": pass,
        }));
    }
    {
        let wl = &morphs["Fac_Eye_L_Wink"];
        let wr = &morphs["Fac_Eye_R_Wink"];
        let close = &morphs["Fac_Eye_Close"];
        let half = &morphs["Fac_Eye_HalfClose"];
        let mut dev_close = 0.0f64;
        let mut dev_half = 0.0f64;
        for i in 0..nv {
            for c in 0..3 {
                dev_close = dev_close.max((close[i][c] - (wl[i][c] + wr[i][c])).abs());
                dev_half = dev_half.max((half[i][c] - close[i][c] * 0.5).abs());
            }
        }
        let pass_c = dev_close == 0.0;
        let pass_h = dev_half == 0.0;
        relations_pass &= pass_c && pass_h;
        relations.push(serde_json::json!({
            "relation": "Fac_Eye_Close = Fac_Eye_L_Wink + Fac_Eye_R_Wink",
            "max_dev_mm": dev_close * 1000.0, "pass": pass_c,
        }));
        relations.push(serde_json::json!({
            "relation": "Fac_Eye_HalfClose = Fac_Eye_Close / 2",
            "max_dev_mm": dev_half * 1000.0, "pass": pass_h,
        }));
    }
    // (3) Closed-form channels confirmed on the produced fields.
    let eye_group = ["EYE_I", "EYE_S", "HEART", "PUPIL"];
    let brow = ["BROW_L", "BROW_R"];
    let expect = |name: &str, f: &dyn Fn(&str, u32) -> [f64; 3]| -> f64 {
        let field = &morphs[name];
        let mut m = 0.0f64;
        for gi in head_offset..nv {
            let e = f(body.zones[gi].as_str(), ord(gi));
            let got = field[gi];
            m = m.max(norm([got[0] - e[0], got[1] - e[1], got[2] - e[2]]));
        }
        m * 1000.0
    };
    let mut closed = Vec::new();
    let mut closed_pass = true;
    for (name, dev) in [
        (
            "Fac_Eye_MidUp",
            expect("Fac_Eye_MidUp", &|z, _| {
                if eye_group.contains(&z) { [0.0, 0.0, 0.0034] } else { [0.0; 3] }
            }),
        ),
        (
            "Fac_Eye_MidDown",
            expect("Fac_Eye_MidDown", &|z, _| {
                if eye_group.contains(&z) { [0.0, 0.0, -0.0034] } else { [0.0; 3] }
            }),
        ),
        (
            "Fac_Ebr_Up",
            expect("Fac_Ebr_Up", &|z, _| {
                if brow.contains(&z) { [0.0, 0.0, 0.006] } else { [0.0; 3] }
            }),
        ),
        (
            "Fac_Ebr_Down",
            expect("Fac_Ebr_Down", &|z, _| {
                if brow.contains(&z) { [0.0, -0.0008, -0.0052] } else { [0.0; 3] }
            }),
        ),
        (
            "Fac_Ebr_Relax",
            expect("Fac_Ebr_Relax", &|z, _| {
                if brow.contains(&z) { [0.0, 0.0, 0.0018] } else { [0.0; 3] }
            }),
        ),
        (
            "Fac_Ebr_Angry",
            expect("Fac_Ebr_Angry", &|z, o| {
                if brow.contains(&z) {
                    [0.0, 0.0, -0.0075 + (0.0097 / 8.0) * (o / 2) as f64]
                } else {
                    [0.0; 3]
                }
            }),
        ),
    ] {
        let pass = dev == 0.0;
        closed_pass &= pass;
        closed.push(serde_json::json!({
            "channel": name, "max_dev_mm": dev, "pass": pass,
        }));
    }
    let doc = serde_json::json!({
        "format": "tessitura-fieldcheck-integrated/1",
        "spec": spec_path,
        "pinned_class_label": tessitura_core::PINNED_CLASS_LABEL,
        "channels_produced": morphs.len(),
        "adopted_entries_compared": entries.len(),
        "layer1": layer1,
        "layer1_pass": layer1_pass,
        "relations": relations,
        "relations_pass": relations_pass,
        "closed_form": closed,
        "closed_form_pass": closed_pass,
    });
    let text = serde_json::to_string_pretty(&doc).expect("integrated serialise");
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("fieldcheck-integrated -> {path}");
            if layer1_pass && relations_pass && closed_pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("cannot write {path}: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_config_file_path_resolution() {
        assert_eq!(
            config_file_path(Some("/xdg"), Some("/h")),
            Some(std::path::PathBuf::from("/xdg/tessitura/tessitura.toml"))
        );
        assert_eq!(
            config_file_path(None, Some("/h")),
            Some(std::path::PathBuf::from("/h/.config/tessitura/tessitura.toml"))
        );
        assert_eq!(
            config_file_path(Some(""), Some("/h")),
            Some(std::path::PathBuf::from("/h/.config/tessitura/tessitura.toml"))
        );
        assert_eq!(config_file_path(None, None), None);
    }

    #[test]
    fn ok_parse_file_config_round_trip_and_refusals() {
        let parsed = parse_file_config("default_density = \"d22k\"\n").expect("parse");
        assert_eq!(parsed.default_density.as_deref(), Some("d22k"));
        assert_eq!(parse_file_config("").expect("empty"), FileConfig::default());
        assert!(parse_file_config("default_density = 42\n").is_err());
        assert!(parse_file_config("bogus_key = 1\n").is_err());
    }
}
