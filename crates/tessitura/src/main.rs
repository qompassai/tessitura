//! tessitura CLI: the by-hand face of the builder. Every subcommand is
//! a thin call into `tessitura_core`; nothing lives here that the
//! library does not expose.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--version") | Some("version") => {
            println!("tessitura {}", tessitura_core::crate_version());
        }
        _ => {
            eprintln!(
                "tessitura {} — subcommands land per tranche (build, census, battery, derive-rig, springs)",
                tessitura_core::crate_version()
            );
            std::process::exit(2);
        }
    }
}
