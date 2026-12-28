//! Alt+Enter: the game over the whole screen, and back in its window. An
//! addition: the original has no such key, and hands on nothing pressed with
//! Alt (`0x6e5040`).

use crate::hotkeys::With;

/// What an Enter key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enter {
    /// Pressed by the player.
    Pressed,
    /// Held, or told to a window that comes to the front with it down.
    Again,
    Released,
}

/// What becomes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// To full screen or back; nothing else sees the key.
    Switch,
    /// Nothing, and nothing else sees the key.
    Taken,
    /// It is an Enter like any other.
    Pass,
}

/// The Enter key as Alt+Enter goes by it.
#[derive(Debug, Clone, Default)]
pub struct EnterKey {
    /// It went down with Alt and is not up yet: its repeats are no Enter,
    /// though Alt may be up by now.
    held: bool,
}

impl EnterKey {
    pub fn key(&mut self, enter: Enter, with: With) -> Act {
        // AltGr is Ctrl and Alt.
        let alt = with.alt && !with.ctrl && !with.shift;
        match enter {
            Enter::Released => {
                self.held = false;
                Act::Pass
            }
            Enter::Pressed => {
                self.held = alt;
                if alt {
                    Act::Switch
                } else {
                    Act::Pass
                }
            }
            Enter::Again => {
                self.held |= alt;
                if self.held {
                    Act::Taken
                } else {
                    Act::Pass
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: With = With {
        shift: false,
        ctrl: false,
        alt: false,
    };
    const ALT: With = With { alt: true, ..NONE };

    #[test]
    fn alt_and_enter_switch_once_for_each_press() {
        let mut k = EnterKey::default();
        for _ in 0..2 {
            assert_eq!(k.key(Enter::Pressed, ALT), Act::Switch);
            assert_eq!(k.key(Enter::Again, ALT), Act::Taken);
            assert_eq!(k.key(Enter::Released, ALT), Act::Pass);
        }
    }

    #[test]
    fn a_held_enter_stays_taken_when_alt_goes_up_first() {
        let mut k = EnterKey::default();
        k.key(Enter::Pressed, ALT);
        assert_eq!(k.key(Enter::Again, NONE), Act::Taken);
        k.key(Enter::Released, NONE);
        assert_eq!(k.key(Enter::Pressed, NONE), Act::Pass);
        assert_eq!(k.key(Enter::Again, NONE), Act::Pass);
    }

    #[test]
    fn other_enters_are_left_alone() {
        let mut k = EnterKey::default();
        let shift = With {
            shift: true,
            ..NONE
        };
        let alt_gr = With { ctrl: true, ..ALT };
        for with in [NONE, shift, alt_gr] {
            assert_eq!(k.key(Enter::Pressed, with), Act::Pass);
            assert_eq!(k.key(Enter::Again, with), Act::Pass);
            assert_eq!(k.key(Enter::Released, with), Act::Pass);
        }
    }

    /// A window that comes to the front is told of the keys that are down.
    #[test]
    fn a_press_told_again_does_not_switch() {
        let mut k = EnterKey::default();
        assert_eq!(k.key(Enter::Again, ALT), Act::Taken);
        assert_eq!(k.key(Enter::Again, NONE), Act::Taken);
    }
}
