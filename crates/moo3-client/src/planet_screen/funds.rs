//! The funding sliders (`0x958fb4`, `0x577ae0`, `0x577bf0`). They hold
//! whole AU, not shares: what each category gets of the planet's budget,
//! and last what is left over. An order of a share (order 6) is worked out
//! of the AU. The original sends the orders as the screen closes
//! (`0x578ba0`), where they count at once; the port gives them as the
//! button is let go.

use super::*;
use moo3_sim::spending::{self, CATEGORIES};

/// What no category gets, which takes up what the others give and lose.
const REST: usize = CATEGORIES - 1;
/// Half a thumb's width (`UISLDRTM`, 18 by 18): its middle is the value.
pub(super) const HALF: f32 = 9.0;
/// How far a press beside the thumb moves it towards the pointer
/// (`0x705ed0`).
const TRACK: f32 = 5.0;

/// The sliders of a planet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Funds {
    at: (usize, u8),
    pub total: i64,
    pub money: [i64; CATEGORIES],
}

impl Funds {
    /// As the screen sets them when it opens (`0x572b30`), for the planet
    /// as this turn's orders leave it.
    pub fn new(at: (usize, u8), p: &Planet) -> Funds {
        let total = spending::to_split(&p.budget, p.economy.gross_product).max(0);
        let mut money = spending::split(total, &p.budget.shares, 1);
        money[REST] = (total - money.iter().sum::<i64>()).max(0);
        Funds { at, total, money }
    }

    /// The share that gives a category its AU (`0x69b2c0`).
    pub fn share(&self, k: usize) -> u16 {
        let share = moo3_sim::spending_ai::share_for(self.money[k], self.total);
        u16::try_from(share.clamp(0, 1000)).unwrap_or(0)
    }

    /// Whether they are still the planet's: the shares they stand for are
    /// its own.
    fn fit(&self, now: &Funds) -> bool {
        let same = |k| self.share(k) == now.share(k);
        self.at == now.at && self.total == now.total && (1..REST).all(same)
    }

    /// Sets a category to `to` AU (`0x58c5f0`). What is left over makes up
    /// for it; when that has run out, the other categories give an AU each
    /// in turn.
    fn set(&mut self, k: usize, to: i64) {
        let to = to.clamp(0, self.total);
        let given = to - self.money[k];
        self.money[k] = to;
        self.money[REST] -= given;
        let mut lack = (-self.money[REST]).max(0);
        self.money[REST] = self.money[REST].max(0);
        while lack > 0 {
            let before = lack;
            for other in (1..REST).filter(|o| *o != k) {
                if lack > 0 && self.money[other] > 0 {
                    self.money[other] -= 1;
                    lack -= 1;
                }
            }
            if lack == before {
                self.money[k] -= lack;
                break;
            }
        }
    }

    /// What is written of a category: its part of the budget, rounded
    /// (`%.0f%%`), or its AU, in whole thousands from a thousand on
    /// (`0x5776a1`).
    pub fn words(&self, k: usize, by_money: bool, names: &Names) -> String {
        if by_money {
            return ms::amount_to(names, self.money[k], 1000, 0);
        }
        let part = self.money[k] as f64 / self.total.max(1) as f64;
        format!("{:.0}%", part * 100.0)
    }

    /// Where the middle of a category's thumb is on a bar `wide` across.
    pub fn along(&self, k: usize, wide: f32) -> f32 {
        (self.money[k] as f64 / self.total.max(1) as f64 * f64::from(wide)) as f32
    }

    /// The whole AU of a thumb whose middle is at `x` (`0x7078f0`, cut at
    /// `0x577b60`).
    fn under(&self, x: f32, wide: f32) -> i64 {
        // The original's sums are done in single precision, which can fall
        // just short of the AU the thumb stands for.
        let part = (f64::from(x) / f64::from(wide)) as f32;
        let au = (f64::from(part) * self.total as f64) as f32;
        (f64::from(au) + 1e-3).trunc() as i64
    }

    /// What a press of a slider's arrow adds, or takes (`0x577bf0`): an AU
    /// while the panel shows AU, else a hundredth of the budget.
    fn step(&self, up: bool, by_money: bool) -> i64 {
        let by = if by_money {
            1
        } else {
            (self.total as f64 * 0.01 + 0.05).max(1.0) as i64
        };
        if up {
            by
        } else {
            -by
        }
    }
}

/// What the left button is held down on.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Held {
    /// An entry of the open build queue.
    Entry(u8),
    /// A category's thumb: where its middle was and where the pointer was
    /// as it was taken, and where its middle is now.
    Thumb {
        category: usize,
        from: f32,
        press: f32,
        now: f32,
    },
    /// A category's bar beside its thumb, and whether the pointer was left
    /// of the thumb after the press.
    Bar { category: usize, left: bool },
    /// A slider's arrow.
    Arrow(usize, bool),
}

impl PlanetScreen {
    /// The sliders as they stand.
    pub(super) fn funds(&self, g: &Game, p: &Planet) -> Funds {
        let now = Funds::new(g.at(), p);
        let kept = self.funds.as_ref().filter(|f| f.fit(&now));
        kept.cloned().unwrap_or(now)
    }

    fn funds_now(&self, g: &Game) -> Option<Funds> {
        Some(self.funds(g, &economics::ordered(g)?))
    }

    /// Keeps Production and Research Points as they are, before a press on
    /// the larger ECONOMICS changes them. The original works them out as
    /// the small panel comes back (`0x5782c0`, set by `0x578540`), not with
    /// the sliders. [`PlanetScreen::show`] lets them go.
    pub(super) fn keep_points(&mut self, g: &Game) {
        let turn = g.state.turn;
        let kept = self.points.is_some_and(|(t, _)| t == turn);
        if self.panel == Some(Panel::Economics) && !kept {
            self.points = economics::ordered(g).map(|p| {
                let production = spending::planet_spending(g.state, &p).1;
                (turn, [production, spending::research_points(g.state, &p)])
            });
        }
    }

    /// Keeps the tax rate Tax Income goes by, before an arrow moves the
    /// one in the box. The original changes only the box (`0x577010`) and
    /// orders the rate as the screen closes or goes to another planet
    /// (`0x578ba0`), so until then the money stays as it was.
    pub(super) fn keep_rate(&mut self, g: &Game) {
        let turn = g.state.turn;
        if self.rate.is_none_or(|(t, _)| t != turn) {
            self.rate = economics::ordered(g).map(|p| (turn, p.tax_rate));
        }
    }

    /// The planet as this turn's orders leave it, but for the tax rate
    /// moved since the screen opened.
    pub(super) fn standing(&self, g: &Game) -> Option<Planet> {
        let mut p = economics::ordered(g)?;
        if let Some((_, rate)) = self.rate.filter(|(t, _)| *t == g.state.turn) {
            p.tax_rate = rate;
        }
        Some(p)
    }

    /// Sets a category's AU, and gives the orders that takes, in place of this
    /// turn's others: the shares of the sliders the person moved, also one put
    /// back where it was, and those these pushed off the planet's own. Only the
    /// first are kept as the person's (`0x958fe8` holds a bit for each moved
    /// slider; `0x578ba0`).
    fn fund(&mut self, g: &Game, category: usize, to: i64) -> Done {
        let (Some(p), Some(mut funds)) = (g.planet(), self.funds_now(g)) else {
            return Done::Stay;
        };
        funds.set(category, to);
        let own = Funds::new(g.at(), p);
        let (star, orbit) = (g.star_id(), g.orbit);
        let (mut old, mut new) = (Vec::new(), Vec::new());
        for k in 1..REST {
            let given = g.queued.iter().filter(|c| match c {
                Command::SetSpendingShare {
                    star: s,
                    orbit: o,
                    category,
                    ..
                }
                | Command::PushSpendingShare {
                    star: s,
                    orbit: o,
                    category,
                    ..
                } => (*s, *o, usize::from(*category)) == (star, orbit, k),
                _ => false,
            });
            let given: Vec<_> = given.cloned().collect();
            let was_moved = |c: &Command| matches!(c, Command::SetSpendingShare { .. });
            let share = funds.share(k);
            let at = k as u8;
            let order = if k == category || given.iter().any(was_moved) {
                Some(Command::SetSpendingShare {
                    star,
                    orbit,
                    category: at,
                    share,
                })
            } else {
                // A share that buys what the planet's own does is no change.
                (share != own.share(k)).then_some(Command::PushSpendingShare {
                    star,
                    orbit,
                    category: at,
                    share,
                })
            };
            if !given.iter().eq(order.iter()) {
                old.extend(given);
                new.extend(order);
            }
        }
        self.funds = Some(funds);
        if old.is_empty() && new.is_empty() {
            Done::Stay
        } else {
            Done::Instead(old, new)
        }
    }

    /// A category's bar on the screen.
    fn bar(&self, g: &Game, category: usize) -> Option<Area> {
        let (name, ..) = ms::FUNDING.iter().find(|f| f.1 == category)?;
        self.layers(g).iter().find_map(|l| l.area(name))
    }

    /// Takes a category's thumb.
    pub(super) fn take_thumb(&mut self, g: &Game, category: usize, q: [f32; 2]) -> Done {
        if let (Some(funds), Some(bar)) = (self.funds_now(g), self.bar(g, category)) {
            let from = funds.along(category, bar.size[0]);
            self.held = Some(Held::Thumb {
                category,
                from,
                press: q[0].floor(),
                now: from,
            });
        }
        Done::Stay
    }

    /// The thumb held goes with the pointer, by whole pixels.
    pub(super) fn drag_thumb(&mut self, g: &Game, q: [f32; 2]) {
        let Some(Held::Thumb { category, .. }) = self.held else {
            return;
        };
        let wide = self.bar(g, category).map_or(0.0, |b| b.size[0]);
        if let Some(Held::Thumb {
            from, press, now, ..
        }) = &mut self.held
        {
            *now = (*from + q[0].floor() - *press).clamp(0.0, wide);
        }
    }

    /// The thumb let go. One not moved leaves its AU as they are.
    pub(super) fn drop_thumb(&mut self, g: &Game, category: usize, moved: bool, x: f32) -> Done {
        let (Some(funds), Some(bar)) = (self.funds_now(g), self.bar(g, category)) else {
            return Done::Stay;
        };
        if !moved {
            return Done::Stay;
        }
        self.fund(g, category, funds.under(x, bar.size[0]))
    }

    /// Moves a category's thumb a little towards the pointer, unless that
    /// takes it off the bar.
    pub(super) fn press_bar(&mut self, g: &Game, category: usize, q: [f32; 2]) -> Done {
        let (Some(funds), Some(bar)) = (self.funds_now(g), self.bar(g, category)) else {
            return Done::Stay;
        };
        let (x, wide) = (q[0].floor() - bar.at[0], bar.size[0]);
        let along = funds.along(category, wide);
        let to = along + if along < x { TRACK } else { -TRACK };
        let (done, now) = if (0.0..=wide).contains(&to) {
            (self.fund(g, category, funds.under(to, wide)), to)
        } else {
            (Done::Stay, along)
        };
        self.held = Some(Held::Bar {
            category,
            left: x <= now - HALF,
        });
        done
    }

    pub(super) fn press_arrow(&mut self, g: &Game, slider: usize, up: bool) -> Done {
        let (Some(funds), Some((_, category, _))) = (self.funds_now(g), ms::FUNDING.get(slider))
        else {
            return Done::Stay;
        };
        self.held = Some(Held::Arrow(slider, up));
        let to = funds.money[*category] + funds.step(up, self.by_money);
        self.fund(g, *category, to)
    }

    /// How long a held bar or arrow waits before it moves the thumb again,
    /// `first` for the first time, in milliseconds (`0x9361b0`,
    /// `0x9361b8`; the arrows' `SPCBKI32`).
    pub fn repeats(&self, first: bool) -> Option<u64> {
        match self.held {
            Some(Held::Bar { .. }) if first => Some(500),
            Some(Held::Arrow(..)) if first => Some(1000),
            Some(Held::Bar { .. } | Held::Arrow(..)) => Some(100),
            _ => None,
        }
    }

    /// A held bar or arrow moves the thumb again, with the pointer at `q`:
    /// a bar until the thumb is under the pointer, an arrow while the
    /// pointer stays on it.
    pub fn again(&mut self, g: &Game, q: [f32; 2]) -> Done {
        match self.held {
            Some(Held::Bar { category, left }) => {
                let (Some(funds), Some(bar)) = (self.funds_now(g), self.bar(g, category)) else {
                    return Done::Stay;
                };
                let foot = bar.at[0] + funds.along(category, bar.size[0]) - HALF;
                let x = q[0].floor();
                let over = (foot..foot + 2.0 * HALF).contains(&x);
                if over || left != (x <= foot) || !inside(q, bar.at, bar.size) {
                    return Done::Stay;
                }
                let done = self.press_bar(g, category, q);
                // The way stays the one of the first press.
                self.held = Some(Held::Bar { category, left });
                done
            }
            Some(Held::Arrow(slider, up)) => {
                let act = Act::Funding(slider, up);
                let layers = self.layers(g);
                let mut spots = layers.iter().flat_map(|l| &l.spots);
                if spots.any(|(a, at, size)| *a == act && inside(q, *at, *size)) {
                    self.press_arrow(g, slider, up)
                } else {
                    Done::Stay
                }
            }
            _ => Done::Stay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn funds(money: [i64; CATEGORIES]) -> Funds {
        Funds {
            at: (0, 0),
            total: money.iter().sum(),
            money,
        }
    }

    #[test]
    fn what_is_left_over_pays_first_and_then_the_others_by_turns() {
        let mut f = funds([0, 100, 200, 0, 50, 300, 350]);
        f.set(1, 400);
        assert_eq!(f.money, [0, 400, 200, 0, 50, 300, 50]);
        f.set(1, 600);
        assert_eq!(f.money, [0, 600, 150, 0, 0, 250, 0]);
        f.set(1, 5000);
        assert_eq!(f.money, [0, 1000, 0, 0, 0, 0, 0]);
        f.set(1, 10);
        assert_eq!(f.money, [0, 10, 0, 0, 0, 0, 990]);
        f.set(1, -5);
        assert_eq!(f.money, [0, 0, 0, 0, 0, 0, 1000]);
    }

    #[test]
    fn a_thumb_stands_for_the_au_under_its_middle() {
        let names = Names::default();
        // Achird I on the turn-200 KLACKON save.
        let mut f = funds([0, 5142, 0, 0, 0, 342, 108_797]);
        assert_eq!(f.words(1, false, &names), "4%");
        // As QA's pictures of the original have them (`0x5776a1`).
        assert_eq!(
            [1, 5, 2].map(|k| f.words(k, true, &names)),
            ["5k AU", "342 AU", "0 AU"]
        );
        f.money[1] = 40_997;
        assert_eq!(f.words(1, true, &names), "41k AU");
        f.money[1] = 999;
        assert_eq!(f.words(1, true, &names), "999 AU");
        f.money[1] = 1000;
        assert_eq!(f.words(1, true, &names), "1k AU");
        f.money[1] = 5142;
        let x = f.along(1, 75.0);
        assert_eq!(f.under(x, 75.0), 5142);
        f.set(1, f.under(x + 35.0, 75.0));
        assert_eq!((f.money[1], f.share(1)), (58_473, 512));
        assert_eq!(f.words(1, false, &names), "51%");
        // The ends, and a planet with nothing to share out.
        assert_eq!([f.under(0.0, 75.0), f.under(75.0, 75.0)], [0, f.total]);
        let none = funds([0; CATEGORIES]);
        assert_eq!(
            (none.words(1, false, &names), none.share(1)),
            ("0%".into(), 0)
        );
        assert_eq!(none.along(1, 75.0), 0.0);
    }

    /// What an arrow held for `held` milliseconds adds, a press and its
    /// repeats, when the program comes round every `pass`.
    fn held_arrow(held: u64, pass: u64) -> u32 {
        use std::time::{Duration, Instant};
        let ms = Duration::from_millis;
        let start = Instant::now();
        let (mut next, mut steps) = (start + ms(1000), 1);
        for at in (pass..=held).step_by(pass as usize) {
            let (due, then) = crate::held::steps_due(next, start + ms(at), ms(100));
            next = then;
            steps += due;
        }
        steps
    }

    /// QA's figures of the original: +1, +1, +11 and +31 after 0.5, 1, 2
    /// and 4 seconds. A slow redraw does not slow the slider.
    #[test]
    fn a_held_arrow_keeps_its_pace_however_slow_the_redraw() {
        for (held, steps) in [(500, 1), (1000, 1), (2000, 11), (4000, 31)] {
            for pass in [1, 4, 20, 100, 200, 250, 500] {
                let made = held_arrow(held, pass);
                // A repeat due within the last pass's own moment may wait.
                let late = u32::from(held > 1000 && pass < 100);
                assert!(
                    (steps - late..=steps).contains(&made),
                    "{held} ms by {pass}: {made}, not {steps}"
                );
            }
        }
    }

    #[test]
    fn an_arrow_steps_a_hundredth_and_at_least_an_au() {
        let big = funds([0, 0, 0, 0, 0, 0, 114_281]);
        assert_eq!(
            [big.step(true, false), big.step(false, false)],
            [1142, -1142]
        );
        assert_eq!([big.step(true, true), big.step(false, true)], [1, -1]);
        assert_eq!(funds([0, 0, 0, 0, 0, 0, 40]).step(true, false), 1);
    }
}
