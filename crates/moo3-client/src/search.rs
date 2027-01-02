//! The search for games on the local network, which goes on by itself while
//! MULTI-PLAYER SETUP is open. The original asks every 2.5 seconds, from the
//! screen's opening on (`0x4a86d0`, `0x4a72a0`), and stops the program for a
//! tenth of a second to hear the answers; here a thread listens.

use crate::setup::Listed;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// From one search to the next.
pub const EVERY: Duration = Duration::from_millis(2500);
/// How long one listens for answers.
const LISTENS: Duration = Duration::from_millis(400);
/// How soon to look again whether a search is done.
const LOOKS: Duration = Duration::from_millis(50);

/// Searches one after another.
#[derive(Debug)]
pub struct Search {
    next: Instant,
    under_way: Option<Receiver<Vec<Listed>>>,
    failed: bool,
}

impl Search {
    /// The first one is due `now`.
    pub fn new(now: Instant) -> Search {
        Search {
            next: now,
            under_way: None,
            failed: false,
        }
    }

    /// Searches at once, whether one is under way or not: what that one finds
    /// is not waited for.
    pub fn again(&mut self, now: Instant) {
        self.next = now;
        self.under_way = None;
    }

    /// Whether a search has failed since this was last asked.
    pub fn take_failed(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }

    /// Starts `look` on a thread when it is due, and gives what the last one
    /// found, once. A search that failed gives nothing, so the list stays.
    pub fn poll(
        &mut self,
        now: Instant,
        look: impl FnOnce() -> Option<Vec<Listed>> + Send + 'static,
    ) -> Option<Vec<Listed>> {
        if let Some(answers) = &self.under_way {
            match answers.try_recv() {
                Ok(found) => {
                    self.under_way = None;
                    return Some(found);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.under_way = None;
                    self.failed = true;
                }
            }
        } else if now >= self.next {
            self.next = now + EVERY;
            let (tell, answers) = channel();
            std::thread::spawn(move || {
                if let Some(found) = look() {
                    // Nobody listens once the screen has closed.
                    let _ = tell.send(found);
                }
            });
            self.under_way = Some(answers);
        }
        None
    }

    /// When [`Search::poll`] next has something to do.
    pub fn wake(&self, now: Instant) -> Instant {
        match self.under_way {
            Some(_) => now + LOOKS,
            None => self.next,
        }
    }
}

/// Asks the local network once: the games there, or `None` if it could not.
pub fn local_network() -> Option<Vec<Listed>> {
    let found = moo3_net::discover(moo3_net::DEFAULT_PORT, LISTENS).ok()?;
    Some(found.into_iter().map(listed).collect())
}

/// What the list says of a game found.
fn listed(f: moo3_net::Found) -> Listed {
    Listed {
        name: f.info.name,
        address: f.addr.to_string(),
        players: format!("{} of {}", f.info.players, f.info.seats),
        playing: f.info.started,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(s: &mut Search, now: Instant) -> Vec<Listed> {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            if let Some(found) = s.poll(now, || panic!("one at a time")) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no answer")
    }

    #[test]
    fn a_game_shows_how_many_play_it_and_how_many_can() {
        let shown = |players, seats| {
            let info = moo3_net::GameInfo {
                protocol: moo3_net::PROTOCOL,
                port: 25711,
                name: "Bo's game".into(),
                players,
                seats,
                started: false,
            };
            let addr = "10.0.0.2:25711".parse().unwrap();
            listed(moo3_net::Found { addr, info }).players
        };
        assert_eq!(shown(1, 16), "1 of 16");
        assert_eq!(shown(16, 16), "16 of 16");
        assert_eq!(shown(2, 3), "2 of 3");
    }

    #[test]
    fn a_search_is_made_at_once_and_then_every_two_and_a_half_seconds() {
        let game = Listed {
            name: "Bo's game".into(),
            address: "10.0.0.2:25711".into(),
            players: "1 of 16".into(),
            playing: false,
        };
        let t = Instant::now();
        let mut s = Search::new(t);
        let g = game.clone();
        assert_eq!(s.poll(t, move || Some(vec![g])), None);
        assert_eq!(s.wake(t), t + LOOKS);
        assert_eq!(answered(&mut s, t), [game]);
        assert_eq!(s.wake(t), t + EVERY);
        assert_eq!(s.poll(t, || panic!("too soon")), None);
        // One that fails says nothing, and the next is made in its time.
        let t = t + EVERY;
        assert_eq!(s.poll(t, || None), None);
        let until = Instant::now() + Duration::from_secs(20);
        while s.under_way.is_some() && Instant::now() < until {
            assert_eq!(s.poll(t, || panic!("one at a time")), None);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(s.wake(t), t + EVERY);
        assert!(s.take_failed() && !s.take_failed());
    }

    #[test]
    fn a_search_asked_for_is_made_at_once() {
        let t = Instant::now();
        let mut s = Search::new(t);
        let (go, wait) = channel::<()>();
        let old = move || {
            let _ = wait.recv();
            Some(Vec::new())
        };
        assert_eq!(s.poll(t, old), None);
        s.again(t);
        assert_eq!(s.wake(t), t, "the one under way is not waited for");
        let game = Listed {
            name: "Bo's game".into(),
            address: "10.0.0.2:25711".into(),
            players: "1 of 16".into(),
            playing: false,
        };
        let g = game.clone();
        assert_eq!(s.poll(t, move || Some(vec![g])), None);
        go.send(()).unwrap();
        assert_eq!(answered(&mut s, t), [game]);
        assert!(!s.take_failed());
    }
}
