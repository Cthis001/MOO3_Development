//! Finding the original game's install when the player names none (plan
//! 7.6): GOG's record of it in the registry, a folder the port was
//! unpacked into or beside, then GOG's default folder.

use std::path::{Path, PathBuf};

/// Where GOG's installer records the game (its product id 1207658858).
pub const GOG_KEY: &str = r"HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\1207658858";
/// GOG's default folder.
pub const GOG_DEFAULT: &str = r"C:\GOG Games\Master of Orion 3";

/// The `path` value in `reg query` output.
pub fn reg_path(output: &str) -> Option<PathBuf> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == "path" && parts.next()? == "REG_SZ").then(|| {
            let rest = line.split_once("REG_SZ")?.1.trim();
            (!rest.is_empty()).then(|| PathBuf::from(rest))
        })?
    })
}

/// The folder GOG's installer recorded, read with `reg query` (Windows
/// only).
fn from_registry() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["query", GOG_KEY, "/v", "path"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    reg_path(&String::from_utf8_lossy(&out.stdout))
}

/// The folders to try, in order: the registry's, the program's own folder
/// and the one above it, then GOG's default.
pub fn candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = from_registry().into_iter().collect();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        if let Some(up) = dir.parent() {
            let up = up.to_path_buf();
            out.push(dir);
            out.push(up);
        } else {
            out.push(dir);
        }
    }
    out.push(PathBuf::from(GOG_DEFAULT));
    out
}

/// The first of `dirs` that holds the original game.
pub fn first_install(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .find(|d| moo3_data::Install::open(d).is_ok())
        .cloned()
}

/// The original game's folder, if one is found.
pub fn find() -> Option<PathBuf> {
    first_install(&candidates())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_path_is_read_from_reg_output() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Games\\1\r\n    gameName    REG_SZ    Game\r\n    path    REG_SZ    d:\\some games\\the game\r\n\r\n";
        assert_eq!(
            reg_path(out),
            Some(PathBuf::from(r"d:\some games\the game"))
        );
        assert_eq!(reg_path("    path    REG_SZ    \r\n"), None);
        assert_eq!(reg_path("    pathx    REG_SZ    c:\\x\r\n"), None);
        assert_eq!(
            reg_path("ERROR: The system was unable to find the key"),
            None
        );
    }

    #[test]
    fn folders_without_the_game_are_passed_over() {
        let empty = std::env::temp_dir().join(format!("moo3-locate-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&empty);
        assert_eq!(first_install(std::slice::from_ref(&empty)), None);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
