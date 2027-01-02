//! The main game's hot keys, as the original's key table sets them
//! (`0x41b6d8` to `0x41b99c`; done by `0x452620` and `0x452c70`). The list
//! it shows for `?` ([`LAYOUT`]) is wrong about F6 to F8, and mostly about
//! `<` and `>`; 1.3's ([`corrected`]) is right, and so are its `<` and `>`.
//!
//! Its window procedure (`0x6e5040`) hands on characters as typed and the
//! keys that have none, each again while the key is held, and nothing
//! pressed with Alt. The keys that move the map are looked at by themselves
//! ([`held_named`], [`held_character`]).

use moo3_data::layout::{Kind, Layout, Node, Tag, Value};

/// The hot key list's layout, and its CLOSE button.
pub const LAYOUT: &str = "MainUI_Hotkeys";
pub const CLOSE: &str = "CloseRct";

/// What [`corrected`] says for F6: the original has no words for that screen
/// in its list. cthis can change it in `docs/plans/keys-notes-lists-1.3.md`.
pub const FOREIGN_OFFICE: &str = "View Foreign Office";

/// A line of the list, a key and what it does, and how high the original's
/// stand: F1 to F8, and the next line after them.
const LINE: &str = "EUINRect";
const FIRST_LINE: f32 = 22.0;
const LINE_STEP: f32 = 20.0;

/// The list as 1.3 shows it: F6 the foreign office, F7 to F9 what stood by
/// F6 to F8 (planets, shipyards, victory). The nine lines stand where the
/// eight did, a little closer; the rest stays where it is. `layout` is the
/// original's ([`LAYOUT`]); one without those eight lines stays as it is.
pub fn corrected(layout: &Layout) -> Layout {
    let mut new = layout.clone();
    let _ = correct(&mut new);
    new
}

fn correct(layout: &mut Layout) -> Option<()> {
    // By their places: each line's rect, the one it is in, and its two texts.
    let line = |n: u8| {
        let y = FIRST_LINE + LINE_STEP * f32::from(n);
        let at = |r: &&Node| {
            let place = r.position();
            r.name.text() == LINE && place.is_some_and(|p| p[0] == 0.0 && (p[1] - y).abs() < 1.0)
        };
        let rects = layout.nodes.iter().filter(|r| r.kind == Kind::Rect);
        rects.filter(at).find_map(|r| {
            let texts = layout.hooks(r).into_iter();
            let texts = texts.filter(|h| h.class.text() == "SRTEXT").map(|h| h.id);
            let [key, says] = <[u32; 2]>::try_from(texts.collect::<Vec<_>>()).ok()?;
            Some((r.id, r.links()?.parent, [key, says]))
        })
    };
    let lines: Vec<_> = (0..8).map_while(line).collect();
    let &[.., six, seven, eight] = &lines[..] else {
        return None;
    };
    if lines.len() != 8 {
        return None;
    }
    let words = |id: u32| Some(layout.node(id)?.values.get(3..5)?.to_vec());
    let said = [words(six.2[1])?, words(seven.2[1])?];
    let from = layout.node(eight.0)?;
    let (name, size) = (from.name, from.size()?);
    let nine = layout.copy_rect(eight.0, eight.1, name, [0.0; 2], size)?;
    let key = layout.hooks(layout.node(nine)?).first()?.id;
    let ours = |words: &str| vec![Value::WStr(words.into()), Value::Tag(Tag([0xff; 8]))];
    let [planets, shipyards] = said;
    for (id, said) in [
        (six.2[1], ours(FOREIGN_OFFICE)),
        (seven.2[1], planets),
        (eight.2[1], shipyards),
        (key, ours("F9")),
    ] {
        let hook = layout.nodes.iter_mut().find(|n| n.id == id)?;
        hook.values.get_mut(3..5)?.clone_from_slice(&said);
    }
    let rects = lines.iter().map(|l| l.0).chain([nine]);
    for (n, id) in (0u8..).zip(rects) {
        let y = FIRST_LINE + (LINE_STEP * 8.0 / 9.0 * f32::from(n)).round();
        layout.place(id, [0.0, y]);
    }
    Some(())
}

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
    Tab {
        back: bool,
    },
    /// The home system (`0x3f`).
    Home,
    /// The next of the empire's systems, or the one before (`0x40`, `0x41`).
    System {
        back: bool,
    },
    /// The next of its task forces, or the one before (`0x42`, `0x43`).
    Fleet {
        back: bool,
    },
    /// The hot key list, open or closed (`0x44`).
    List,
    /// The next of its planets, or the one before (`0x45`, `0x46`).
    Planet {
        back: bool,
    },
    /// `<` and `>`: the same to the original (`0x45`, `0x46`), though its
    /// list says the first and the last; 1.3 goes there.
    PlanetEnd {
        back: bool,
    },
    /// The planet screen last shown, or back from it (`0x47`).
    Colony,
    /// `-` as it is typed: back from the planet screen (`0x571760`), or
    /// from the star system screen (`0x491f80`).
    Back,
    /// GAME MENU's Save Game and Load Game: Ctrl+S (`0x44a910`) and Ctrl+O
    /// (`0x44a8d0`), by `0x4d0020`.
    Save,
    Load,
    /// Closes every screen over the galaxy map (`0x49`).
    Map,
    /// The map back to how it opens, seen straight from above (`0x5678c0`).
    Level,
    /// The Master's notes of the screen that asked last, seen or not, or a
    /// note's button (`0x4a`, `0x4ee2b0`).
    Note,
    /// The empires' borders on the map, on or off (`0x2e`).
    Borders,
    /// Shift+F4: a picture of the screen, saved as a file (`0x777a10`). It
    /// comes before the table (`0x4d0020`), in the menus and battles too.
    Picture,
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

/// The keys held that move the map or a battle's camera. The original looks
/// at them for every frame it draws (`0x6e4ba0`); the port moves in steps,
/// so a key let go before the next step still counts for that one.
#[derive(Debug, Clone)]
pub struct HeldKeys<K>(Vec<Held<K>>);

#[derive(Debug, Clone)]
struct Held<K> {
    key: K,
    way: MapMove,
    /// It has counted for a step.
    stepped: bool,
    up: bool,
}

impl<K> Default for HeldKeys<K> {
    fn default() -> HeldKeys<K> {
        HeldKeys(Vec::new())
    }
}

impl<K: PartialEq> HeldKeys<K> {
    /// `key` goes down, or repeats.
    pub fn press(&mut self, key: K, way: MapMove) {
        if let Some(h) = self.0.iter_mut().find(|h| h.key == key) {
            h.up = false;
            return;
        }
        self.0.push(Held {
            key,
            way,
            stepped: false,
            up: false,
        });
    }

    pub fn release(&mut self, key: &K) {
        for h in self.0.iter_mut().filter(|h| h.key == *key) {
            h.up = true;
        }
        self.0.retain(|h| !(h.up && h.stepped));
    }

    /// What the keys ask of the step that comes now.
    pub fn step(&mut self) -> Vec<MapMove> {
        let ways = self.0.iter().map(|h| h.way).collect();
        self.pass();
        ways
    }

    /// A step that no key moves: the ones let go are forgotten.
    pub fn pass(&mut self) {
        self.0.retain(|h| !h.up);
        for h in &mut self.0 {
            h.stepped = true;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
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

/// How long one of the original's drawn frames is taken to last, in seconds.
/// Its wheel zooms by frames, so a notch goes farther the slower it draws.
/// It draws the galaxy map and a battle under way about 40 times a second,
/// on Windows as under Wine (measured 2026-12-27).
pub const DRAWN_FRAME: f32 = 1.0 / 40.0;

/// How much one notch of the wheel changes the zoom. The original takes
/// the frame it falls in as a held key's time, times the setting
/// `MouseWheelSensitivity` and two thirds, whatever the notches; this
/// is a [`DRAWN_FRAME`]'s.
pub fn wheel_step(out: bool, sensitivity: u8) -> f32 {
    zoom_step(out, f32::from(sensitivity) * 2.0 / 3.0 * DRAWN_FRAME)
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

/// The keys held with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct With {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What a named key does.
pub fn named(key: Named, with: With) -> Option<HotKey> {
    if with.alt {
        return None;
    }
    Some(match key {
        Named::Function(1) => HotKey::Encyclopedia,
        Named::Function(4) if with.shift => HotKey::Picture,
        Named::Function(f @ 2..=9) => HotKey::Department(usize::from(f) - 2),
        Named::Space => HotKey::SitRep,
        Named::Enter if with.shift => HotKey::EndTurn,
        Named::Enter => HotKey::Level,
        Named::Tab => HotKey::Tab { back: with.shift },
        _ => return None,
    })
}

/// What the map does while a named key is held.
pub fn held_named(key: Named) -> Option<MapMove> {
    Some(match key {
        Named::Left => MapMove::Scroll([-1, 0]),
        Named::Right => MapMove::Scroll([1, 0]),
        Named::Up => MapMove::Scroll([0, -1]),
        Named::Down => MapMove::Scroll([0, 1]),
        Named::Home => MapMove::Tilt { back: false },
        Named::End => MapMove::Tilt { back: true },
        Named::PageUp => MapMove::Turn { back: false },
        Named::Insert => MapMove::Turn { back: true },
        _ => return None,
    })
}

/// What a typed character does. With Ctrl a letter is a control character:
/// `I` is Tab and `M` Enter.
pub fn character(c: char, with: With) -> Option<HotKey> {
    if with.alt {
        return None;
    }
    if with.ctrl {
        return match c.to_ascii_lowercase() {
            'i' => named(Named::Tab, with),
            'm' => named(Named::Enter, with),
            's' => Some(HotKey::Save),
            'o' => Some(HotKey::Load),
            _ => None,
        };
    }
    Some(match c {
        'h' | 'H' => HotKey::Home,
        's' | 'S' => HotKey::System { back: c == 'S' },
        'f' | 'F' => HotKey::Fleet { back: c == 'F' },
        '?' => HotKey::List,
        '.' => HotKey::Planet { back: false },
        ',' => HotKey::Planet { back: true },
        '>' => HotKey::PlanetEnd { back: false },
        '<' => HotKey::PlanetEnd { back: true },
        'c' | 'C' => HotKey::Colony,
        'g' | 'G' => HotKey::Map,
        '-' => HotKey::Back,
        // The table has no capital B or M.
        'b' => HotKey::Borders,
        'm' => HotKey::Note,
        _ => return None,
    })
}

/// What the map does while the key of `c` is held, on the number `pad` or
/// not. The original looks at the key and not the character (`0x41b9b0`),
/// so Shift changes nothing, and the pad's keys are others.
pub fn held_character(c: char, pad: bool) -> Option<MapMove> {
    if pad {
        return None;
    }
    Some(match c {
        '=' | '+' => MapMove::Zoom { out: false },
        '-' | '_' => MapMove::Zoom { out: true },
        ';' | ':' => MapMove::Tilt { back: false },
        '\'' | '"' => MapMove::Tilt { back: true },
        ']' | '}' => MapMove::Turn { back: false },
        '[' | '{' => MapMove::Turn { back: true },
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

    /// QA's original takes 0.85 of the galaxy map's size a notch out, a copy
    /// on Windows 0.88.
    #[test]
    fn a_notch_zooms_the_map_as_far_as_the_originals() {
        assert!((0.85..0.88).contains(&wheel_step(true, 4)));
        assert!((1.12..1.15).contains(&wheel_step(false, 4)));
    }

    const ALONE: With = With {
        shift: false,
        ctrl: false,
        alt: false,
    };
    const SHIFT: With = With {
        shift: true,
        ..ALONE
    };
    const CTRL: With = With {
        ctrl: true,
        ..ALONE
    };
    const ALT: With = With { alt: true, ..ALONE };

    /// The original's list as far as [`corrected`] looks at it: eight lines,
    /// SPACE after them, each a key and the name of its words.
    fn list() -> Layout {
        use crate::screen::tests::{rect, text_hook};
        let mut nodes = vec![rect(1, [0, 0, 0, 0, 0], [10.0, 48.0], [238.0, 479.0])];
        let keys = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "SPACE"];
        for (i, key) in (0u32..).zip(keys) {
            let id = 2 + 3 * i;
            let (before, next) = (
                if i == 0 { 0 } else { id - 3 },
                if i == 8 { 0 } else { id + 3 },
            );
            let at = [0.0, 22.0 + 20.0 * i as f32];
            let mut r = rect(id, [0, 1, before, next, id + 1], at, [170.0, 21.0]);
            r.name = Tag(*b"EUINRect");
            let mut says = text_hook(id + 2, id, "", 4, 95);
            says.values[4] = Value::Tag(Tag(*format!("WORDS_{key:<2}")
                .as_bytes()
                .first_chunk()
                .unwrap()));
            let mut key = text_hook(id + 1, id, key, 4, 0);
            (key.values[2], says.values[1]) = (Value::U32(id + 2), Value::U32(id + 1));
            nodes.extend([r, key, says]);
        }
        nodes[0].values[0] = Value::U32(2);
        Layout {
            name: LAYOUT.into(),
            nodes,
            flags: 0,
        }
    }

    #[test]
    fn the_list_of_1_3_names_the_right_keys() {
        let lines = |l: &Layout| {
            let all = l.children(l.node(1).unwrap());
            let mut all: Vec<(f32, [String; 2])> = all
                .iter()
                .map(|r| {
                    let said = l
                        .hooks(r)
                        .iter()
                        .map(|h| {
                            let style = crate::screen::TextStyle::of(h).unwrap();
                            style.key.unwrap_or(style.words)
                        })
                        .collect::<Vec<_>>();
                    (r.position().unwrap()[1], said.try_into().unwrap())
                })
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all
        };
        let old = lines(&list());
        let new = lines(&corrected(&list()));
        assert_eq!((old.len(), new.len()), (9, 10));
        // F1 to F5 say what they said, and SPACE stays where it was.
        for (a, b) in old[..5].iter().zip(&new) {
            assert_eq!(a.1, b.1);
        }
        assert_eq!(old[8], new[9]);
        let now = |i: usize| (new[i].1[0].as_str(), new[i].1[1].as_str());
        assert_eq!(now(5), ("F6", FOREIGN_OFFICE));
        assert_eq!(now(6), ("F7", "WORDS_F6"));
        assert_eq!(now(7), ("F8", "WORDS_F7"));
        assert_eq!(now(8), ("F9", "WORDS_F8"));
        // Evenly down from the first, none on SPACE.
        assert_eq!(new[0].0, 22.0);
        for pair in new.windows(2) {
            assert!((17.0..=18.0).contains(&(pair[1].0 - pair[0].0)), "{pair:?}");
        }
        // Another list stays as it is.
        let mut other = list();
        other.nodes.retain(|n| n.id != 8);
        assert_eq!(corrected(&other).nodes, other.nodes);
    }

    #[test]
    fn our_texts_are_the_plans() {
        let plan = include_str!("../../../docs/plans/keys-notes-lists-1.3.md");
        assert!(plan.contains(&format!("| {FOREIGN_OFFICE} |")));
    }

    #[test]
    fn keys_do_what_the_originals_table_says() {
        // F6 is the foreign office, and F9 victory, whatever the list says.
        for f in 2..=9 {
            let button = HotKey::Department(usize::from(f) - 2);
            assert_eq!(named(Named::Function(f), ALONE), Some(button));
        }
        assert_eq!(named(Named::Function(1), ALONE), Some(HotKey::Encyclopedia));
        assert_eq!(named(Named::Function(10), ALONE), None);
        // Shift+F4 is a picture of the screen, with Ctrl too, but not Alt.
        assert_eq!(named(Named::Function(4), SHIFT), Some(HotKey::Picture));
        let all = With {
            ctrl: true,
            ..SHIFT
        };
        assert_eq!(named(Named::Function(4), all), Some(HotKey::Picture));
        assert_eq!(named(Named::Function(4), With { alt: true, ..all }), None);
        assert_eq!(
            named(Named::Function(5), SHIFT),
            Some(HotKey::Department(3))
        );
        // Space is the situation report; only Shift and Enter end a turn.
        assert_eq!(named(Named::Space, ALONE), Some(HotKey::SitRep));
        assert_eq!(named(Named::Enter, ALONE), Some(HotKey::Level));
        assert_eq!(named(Named::Enter, SHIFT), Some(HotKey::EndTurn));
        assert_eq!(named(Named::Tab, SHIFT), Some(HotKey::Tab { back: true }));
        let typed = |c| character(c, ALONE);
        for (small, capital) in [('h', 'H'), ('c', 'C'), ('g', 'G')] {
            assert!(typed(small).is_some());
            assert_eq!(typed(small), typed(capital), "{small}");
        }
        for (back, key, end) in [(false, '.', '>'), (true, ',', '<')] {
            assert_eq!(typed(key), Some(HotKey::Planet { back }));
            assert_eq!(typed(end), Some(HotKey::PlanetEnd { back }));
        }
        assert_eq!(typed('s'), Some(HotKey::System { back: false }));
        assert_eq!(typed('S'), Some(HotKey::System { back: true }));
        assert_eq!(typed('f'), Some(HotKey::Fleet { back: false }));
        assert_eq!(typed('F'), Some(HotKey::Fleet { back: true }));
        assert_eq!(typed('b'), Some(HotKey::Borders));
        assert_eq!(typed('m'), Some(HotKey::Note));
        assert_eq!(typed('-'), Some(HotKey::Back));
        // It has none of these.
        for c in "BMnNwWqQ_=+0123456789".chars() {
            assert_eq!(typed(c), None, "{c}");
        }
    }

    #[test]
    fn ctrl_makes_control_characters_and_alt_nothing() {
        assert_eq!(character('s', CTRL), Some(HotKey::Save));
        assert_eq!(character('o', CTRL), Some(HotKey::Load));
        assert_eq!(character('i', CTRL), Some(HotKey::Tab { back: false }));
        assert_eq!(character('m', CTRL), Some(HotKey::Level));
        for c in "hfcgb.,-?".chars() {
            assert_eq!(character(c, CTRL), None, "{c}");
        }
        for c in "hsfcgbm.,-?".chars() {
            assert_eq!(character(c, ALT), None, "{c}");
        }
        assert_eq!(named(Named::Function(2), ALT), None);
        assert_eq!(named(Named::Enter, ALT), None);
        assert_eq!(named(Named::Function(2), CTRL), Some(HotKey::Department(0)));
    }

    #[test]
    fn the_map_moves_by_the_key_and_not_the_character() {
        for (plain, shifted) in ["=+", "-_", ";:", "'\"", "]}", "[{"].map(|p| {
            let mut c = p.chars();
            (c.next().unwrap(), c.next().unwrap())
        }) {
            assert!(held_character(plain, false).is_some());
            assert_eq!(held_character(plain, false), held_character(shifted, false));
            assert_eq!(held_character(plain, true), None);
        }
        assert_eq!(held_character(']', false), held_named(Named::PageUp));
        assert_eq!(held_character('[', false), held_named(Named::Insert));
        assert_eq!(held_character(';', false), held_named(Named::Home));
        assert_eq!(held_character('\'', false), held_named(Named::End));
        assert_eq!(held_named(Named::Space), None);
    }

    #[test]
    fn stepping_goes_round() {
        assert_eq!(step(None, 3, false), Some(0));
        assert_eq!(step(Some(2), 3, false), Some(0));
        assert_eq!(step(Some(0), 3, true), Some(2));
        assert_eq!(step(Some(9), 3, true), Some(2));
        assert_eq!(step(Some(0), 0, false), None);
    }

    /// A tap between two steps counts for one, a key held for each.
    #[test]
    fn a_tap_between_two_steps_counts() {
        let out = MapMove::Zoom { out: true };
        let mut keys = HeldKeys::default();
        keys.press('-', out);
        keys.release(&'-');
        assert_eq!(keys.step(), [out]);
        assert!(keys.is_empty());
        // Held over two steps, and let go after them.
        keys.press('-', out);
        assert_eq!((keys.step(), keys.step()), (vec![out], vec![out]));
        keys.release(&'-');
        assert!(keys.is_empty());
        // Its repeats are one key.
        keys.press('-', out);
        keys.press('-', out);
        assert_eq!(keys.step(), [out]);
        // A tap where nothing moves is not kept for later.
        keys.clear();
        keys.press('-', out);
        keys.release(&'-');
        keys.pass();
        assert!(keys.is_empty());
    }
}
