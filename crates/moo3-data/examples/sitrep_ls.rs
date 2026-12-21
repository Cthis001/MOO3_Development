//! Prints every situation report kind (`Sitrep.txt`, `ReportType`) with
//! its priority, class and its three texts from the string tables, the
//! way the original's reporter picks one (`0x5cc4c0`).
//!
//! Usage: `cargo run -p moo3-data --example sitrep_ls -- INSTALL_DIR [WORD]`

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first() else {
        eprintln!("usage: sitrep_ls INSTALL_DIR [WORD]");
        return ExitCode::FAILURE;
    };
    let word = args.get(1).map(|w| w.to_lowercase());
    let install = match moo3_data::Install::open(dir) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (rules, strings) = match (install.rules(), install.strings("English")) {
        (Ok(r), Ok(s)) => (r, s),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let types = match moo3_data::rules::sitrep::load(&rules) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for t in &types {
        let texts: Vec<String> = t
            .texts
            .iter()
            .map(|tag| {
                let tag = tag.trim();
                format!("{tag}={}", strings.get(tag).unwrap_or("(none)"))
            })
            .collect();
        let line = format!(
            "{}\t{}\t{:?}\t{}\t{}",
            t.key,
            t.kind,
            t.priority,
            t.class,
            texts.join("\t")
        )
        .replace('\n', " ");
        if word
            .as_ref()
            .map_or(true, |w| line.to_lowercase().contains(w))
        {
            println!("{line}");
        }
    }
    ExitCode::SUCCESS
}
