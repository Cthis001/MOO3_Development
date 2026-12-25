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
    /// The map moves for as long as the key is down.
    Hold(MapMove),
    /// The map back to how it opens, seen straight from above (`0x5678c0`).
    Level,
    /// The Master's notes of the screen that asked last, seen or not, or a
    /// note's button (`0x4a`, `0x4ee2b0`).
    Note,
    /// The empires' borders on the map, on or off (`0x2e`).
    Borders,
}

/// What the map does while a key is held (`0x567c00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapMove {
    /// It zooms in or out (`8`, `9`).
    Zoom { out: bool },
    /// It scrolls, right and down (`4` to `7`).
    Scroll([i8; 2]),
    /// It turns, clockwise or back.
    Turn { back: bool },
    /// It tilts, its foot towards the player or away.
    Tilt { back: bool },
}

/// How fast the map turns and tilts: 1000 of 8192 parts of a circle a
/// second.
pub const TURN_RATE: f32 = 1000.0 / 8192.0;

/// How much the zoom changes in `seconds` of a held key: twice itself a
/// second.
pub fn zoom_step(out: bool, seconds: f32) -> f32 {
    let by = 2.0 * seconds;
    if out {
        (1.0 - by).max(0.1)
    } else {
        1.0 + by
    }
}

/// How much one notch of the wheel changes the zoom. The original takes
/// the frame it falls in as a held key's time, times the setting
/// `MouseWheelSensitivity` (4) and two thirds, whatever the notches; this
/// is a sixtieth of a second's.
pub fn wheel_step(out: bool) -> f32 {
    zoom_step(out, 4.0 * 2.0 / 3.0 / 60.0)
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
    Home,
    End,
    PageUp,
    Insert,
}

/// What a named key does.
pub fn named(key: Named, shift: bool) -> Option<HotKey> {
    Some(match key {
        Named::Function(1) => HotKey::Encyclopedia,
        Named::Function(f @ 2..=9) => HotKey::Department(usize::from(f) - 2),
        Named::Function(_) => return None,
        Named::Space => HotKey::SitRep,
        Named::Enter if shift => HotKey::EndTurn,
        Named::Enter => HotKey::Level,
        Named::Tab => HotKey::Tab { back: shift },
        Named::Left => HotKey::Hold(MapMove::Scroll([-1, 0])),
        Named::Right => HotKey::Hold(MapMove::Scroll([1, 0])),
        Named::Up => HotKey::Hold(MapMove::Scroll([0, -1])),
        Named::Down => HotKey::Hold(MapMove::Scroll([0, 1])),
        Named::Home => HotKey::Hold(MapMove::Tilt { back: false }),
        Named::End => HotKey::Hold(MapMove::Tilt { back: true }),
        Named::PageUp => HotKey::Hold(MapMove::Turn { back: false }),
        Named::Insert => HotKey::Hold(MapMove::Turn { back: true }),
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
        // The table has no capital M.
        'm' => HotKey::Note,
        '=' => HotKey::Hold(MapMove::Zoom { out: false }),
        '-' => HotKey::Hold(MapMove::Zoom { out: true }),
        ';' => HotKey::Hold(MapMove::Tilt { back: false }),
        '\'' => HotKey::Hold(MapMove::Tilt { back: true }),
        ']' => HotKey::Hold(MapMove::Turn { back: false }),
        '[' => HotKey::Hold(MapMove::Turn { back: true }),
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
        assert_eq!(named(Named::Enter, false), Some(HotKey::Level));
        assert_eq!(named(Named::Enter, true), Some(HotKey::EndTurn));
        assert_eq!(character('>'), character('.'));
        assert_eq!(character('S'), Some(HotKey::System { back: true }));
        assert_eq!(character('b'), Some(HotKey::Borders));
        assert_eq!(character('m'), Some(HotKey::Note));
        assert_eq!(character('M'), None);
        assert_eq!(character('q'), None);
        assert_eq!(character(']'), named(Named::PageUp, false));
        assert_eq!(character(';'), named(Named::Home, false));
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
