//! Run a game with no graphics.
//!
//! Usage: `moo3-headless [--seed N] [--turns N] [--stars N]`
//!
//! Handy for soak testing: run thousands of turns and check that nothing
//! panics, which is exactly the failure the original game had.

use std::process::ExitCode;

use moo3_sim::{GalaxyConfig, GameState};

struct Args {
    seed: u64,
    turns: u32,
    stars: u32,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        seed: 1,
        turns: 100,
        stars: GalaxyConfig::default().star_count,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--seed" => {
                args.seed = value("--seed")?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?
            }
            "--turns" => {
                args.turns = value("--turns")?
                    .parse()
                    .map_err(|e| format!("--turns: {e}"))?
            }
            "--stars" => {
                args.stars = value("--stars")?
                    .parse()
                    .map_err(|e| format!("--stars: {e}"))?
            }
            "-h" | "--help" => {
                println!("usage: moo3-headless [--seed N] [--turns N] [--stars N]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    let config = GalaxyConfig {
        star_count: args.stars,
        ..GalaxyConfig::default()
    };
    let mut state = GameState::new(args.seed, &config);
    println!(
        "seed {} | {} stars | running {} turns",
        state.seed,
        state.galaxy.stars.len(),
        args.turns
    );
    for _ in 0..args.turns {
        state.advance_turn();
    }
    println!("finished at turn {}", state.turn);
    ExitCode::SUCCESS
}
