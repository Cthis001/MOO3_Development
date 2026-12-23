//! The main game's hot keys, as the original's key table sets them
//! (`0x41b6d8` to `0x41b99c`; done by `0x452620` and `0x452c70`). The list
//! it shows for `?` ([`LAYOUT`]) is wrong about F6 to F8, `<` and `>`.

/// The hot key list's layout, and its CLOSE button.
pub const LAYOUT: &str = "MainUI_Hotkeys";
pub const CLOSE: &str = "CloseRct";

/// What a hot key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotKey {
    /// A department's screen, by its button from the left (`0x33` on).
    Department(usize),
    /// The Galactic Encyclopedia (`0x3b`).
    Encyclopedia,
    /// The situation report, or a Master's note's button (`0x3c`).
    SitRep,
    /// Shift and Enter: the turn's end (`0x3d`, `0x44f920`).
    EndTurn,
    /// The open screen's next tab, or the one before (`0x3e`).
    Tab { back: bool },
    /// The home system (`0x3f`).
    Home,
    /// The next of the empire's systems, or the one before (`0x40`, `0x41`).
    System { back: bool },
    /// The next of its task forces, or the one before (`0x42`, `0x43`).
    Fleet { back: bool },
    /// The hot key list, open or closed (`0x44`).
    List,
    /// The next of its planets, or the one before (`0x45`, `0x46`).
    Planet { back: bool },
    /// The planet screen last shown, or back from it (`0x47`).
    Colony,
    /// Closes every screen over the galaxy map (`0x49`).
    Map,
    /// The map zooms in or out (`8`, `9`).
    Zoom { out: bool },
    /// The empires' borders on the map, on or off (`0x2e`).
    Borders,
    /// The map scrolls, by steps right and down (`4` to `7`).
    Scroll([i8; 2]),
}

/// A key that is not a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// F1 is 1.
    Function(u8),
    Space,
    Enter,
    Tab,
    Left,
    Right,
    Up,
    Down,
}

/// What a named key does.
pub fn named(key: Named, shift: bool) -> Option<HotKey> {
    Some(match key {
        Named::Function(1) => HotKey::Encyclopedia,
        Named::Function(f @ 2..=9) => HotKey::Department(usize::from(f) - 2),
        Named::Function(_) => return None,
        Named::Space => HotKey::SitRep,
        // Without Shift, Enter turns the map back (`0x5678c0`); the port's
        // map does not turn.
        Named::Enter => return shift.then_some(HotKey::EndTurn),
        Named::Tab => HotKey::Tab { back: shift },
        Named::Left => HotKey::Scroll([-1, 0]),
        Named::Right => HotKey::Scroll([1, 0]),
        Named::Up => HotKey::Scroll([0, -1]),
        Named::Down => HotKey::Scroll([0, 1]),
    })
}

/// What a typed character does.
pub fn character(c: char) -> Option<HotKey> {
    Some(match c {
        'h' | 'H' => HotKey::Home,
        's' | 'S' => HotKey::System { back: c == 'S' },
        'f' | 'F' => HotKey::Fleet { back: c == 'F' },
        '?' => HotKey::List,
        '.' | '>' => HotKey::Planet { back: false },
        ',' | '<' => HotKey::Planet { back: true },
        'c' | 'C' => HotKey::Colony,
        'g' | 'G' => HotKey::Map,
        'b' => HotKey::Borders,
        '=' => HotKey::Zoom { out: false },
        '-' => HotKey::Zoom { out: true },
        _ => return None,
    })
}

/// The place after `now` in a list of `len`, or before it, going round;
/// the first or last when there is no place yet.
pub fn step(now: Option<usize>, len: usize, back: bool) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match (now, back) {
        (None, false) => 0,
        (None, true) | (Some(0), true) => last,
        (Some(i), true) => (i - 1).min(last),
        (Some(i), false) if i >= last => 0,
        (Some(i), false) => i + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_do_what_the_originals_table_says() {
        // F6 is the foreign office, and F9 victory, whatever the list says.
        assert_eq!(
            named(Named::Function(2), false),
            Some(HotKey::Department(0))
        );
        assert_eq!(
            named(Named::Function(6), false),
            Some(HotKey::Department(4))
        );
        assert_eq!(
            named(Named::Function(9), false),
            Some(HotKey::Department(7))
        );
        assert_eq!(named(Named::Function(10), false), None);
        // Space is the situation report; only Shift and Enter end a turn.
        assert_eq!(named(Named::Space, false), Some(HotKey::SitRep));
        assert_eq!(named(Named::Enter, false), None);
        assert_eq!(named(Named::Enter, true), Some(HotKey::EndTurn));
        assert_eq!(character('>'), character('.'));
        assert_eq!(character('S'), Some(HotKey::System { back: true }));
        assert_eq!(character('b'), Some(HotKey::Borders));
        assert_eq!(character('q'), None);
    }

    #[test]
    fn stepping_goes_round() {
        assert_eq!(step(None, 3, false), Some(0));
        assert_eq!(step(Some(2), 3, false), Some(0));
        assert_eq!(step(Some(0), 3, true), Some(2));
        assert_eq!(step(Some(9), 3, true), Some(2));
        assert_eq!(step(Some(0), 0, false), None);
    }
}
