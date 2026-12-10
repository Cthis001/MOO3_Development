//! List a `.mob` archive, or dump one file from it to stdout.
//!
//! ```sh
//! cargo run -p moo3-data --example mob_ls -- <archive.mob> [file inside]
//! ```

use std::io::Write;
use std::process::ExitCode;

use moo3_data::MobArchive;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: mob_ls <archive.mob> [file inside]");
        return ExitCode::from(2);
    };
    let result = (|| -> moo3_data::Result<()> {
        let mut archive = MobArchive::open(path)?;
        match args.get(1) {
            Some(name) => {
                let bytes = archive.read(name)?;
                std::io::stdout().write_all(&bytes)?;
            }
            None => {
                for e in archive.files() {
                    println!("{:>10}  {:08x}  {}", e.size, e.crc32, e.name);
                }
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
