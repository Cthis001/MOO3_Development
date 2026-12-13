//! Lists a `.mob` archive: each file's size and name.
//!
//! Usage: `cargo run -p moo3-data --example mob_ls -- PATH.mob`

use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: mob_ls PATH.mob");
        return ExitCode::from(2);
    };
    match moo3_data::mob::MobArchive::open(&path) {
        Ok(mob) => {
            for e in mob.files() {
                println!("{:>10}  {}", e.size, e.name);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {path}: {e}");
            ExitCode::FAILURE
        }
    }
}
