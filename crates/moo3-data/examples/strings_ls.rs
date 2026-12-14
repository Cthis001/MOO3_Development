//! Prints the original's display strings whose key or text holds a word.
//!
//! Usage: `cargo run -p moo3-data --example strings_ls -- INSTALL_DIR WORD [LANGUAGE]`

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(dir), Some(word)) = (args.first(), args.get(1)) else {
        eprintln!("usage: strings_ls INSTALL_DIR WORD [LANGUAGE]");
        return ExitCode::FAILURE;
    };
    let language = args.get(2).map_or("English", String::as_str);
    let strings = match moo3_data::Install::open(dir).and_then(|i| i.strings(language)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let word = word.to_lowercase();
    for t in strings.tables() {
        for (k, v) in &t.strings {
            if k.to_lowercase().contains(&word) || v.to_lowercase().contains(&word) {
                let short: String = v.chars().take(160).collect();
                println!("{} {k}: {}", t.name, short.replace('\n', " "));
            }
        }
        for (name, items) in &t.lists {
            if name.to_lowercase().contains(&word)
                || items.iter().any(|i| i.to_lowercase().contains(&word))
            {
                println!("{} !{name}: {}", t.name, items.join(" | "));
            }
        }
    }
    ExitCode::SUCCESS
}
