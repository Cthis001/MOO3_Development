//! The CREDITS screen (plan 6.8), opened from the main menu: the
//! original's `Credits_Screen` (built at `0x42a3c0`), with
//! `credits.txt`'s pages shown one after another to the music of
//! `Unified Field Modulation.aif`.
//!
//! Each page of `credits.txt` is a picture's name (`Credits01.png`, under
//! `Graphics/UI/Credits`, or `x` for none), then its lines up to a `*`.
//! A line is a title and names split at `~`; `/p` breaks either into
//! lines (each name on its own). The
//! timer (`0x429b30`) fades a page in, shows it for
//! `creditsShowForXSeconds` (7 by default), fades it out and waits
//! `creditsSecondsInBetween` (2) before the next; after the last page the
//! screen stays empty. Each fade takes a second: every text's and the
//! picture's opacity goes up (or down) by the frame clock's seconds,
//! between 0 and 1, and the wait starts when the fade ends.

use crate::main_screen::ScreenContent;
use crate::screen::View;

pub const LAYOUT: &str = "Credits_Screen";
/// MAIN MENU and QUIT.
pub const MAIN_MENU: &str = "MainMnuR";
pub const QUIT: &str = "QuitGmeR";
/// The picture and the lines.
pub const PICTURE: &str = "CredImgR";
pub const LINES: &str = "CredDspR";
/// The music.
pub const MUSIC: &str = "Credits/Unified Field Modulation.aif";

/// A page shows this long, then the screen is empty this long.
pub const SHOW_SECONDS: f32 = 7.0;
pub const BETWEEN_SECONDS: f32 = 2.0;
/// A page fades in, and later out, over this long.
pub const FADE_SECONDS: f32 = 1.0;

/// One page: its picture and its lines, each a title and its names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub picture: Option<String>,
    pub lines: Vec<(String, Vec<String>)>,
}

/// The pages of `credits.txt`.
pub fn pages(text: &str) -> Vec<Page> {
    let mut out = Vec::new();
    for block in text.split('*') {
        let mut lines = block.lines().map(str::trim_end);
        // Skip the line break after the `*`.
        let Some(picture) = lines.by_ref().find(|l| !l.trim().is_empty()) else {
            continue;
        };
        let picture = picture.trim();
        let picture = (!picture.eq_ignore_ascii_case("x")).then(|| picture.to_owned());
        let mut page = Page {
            picture,
            lines: Vec::new(),
        };
        for line in lines {
            let (title, names) = line.split_once('~').unwrap_or((line, ""));
            let names = names
                .split("/p")
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .collect();
            // `/p` breaks a title into lines too.
            let title: Vec<&str> = title.split("/p").map(str::trim).collect();
            page.lines.push((title.join("\n").trim().to_owned(), names));
        }
        // Blank lines at the end are only the gap before the `*`.
        while page
            .lines
            .last()
            .is_some_and(|(t, n)| t.is_empty() && n.is_empty())
        {
            page.lines.pop();
        }
        out.push(page);
    }
    out
}

/// The page on screen `seconds` after the screen opened: `None` between
/// pages and after the last.
pub fn page_at(pages: &[Page], seconds: f32) -> Option<&Page> {
    shown_at(pages, seconds).map(|(p, _)| p)
}

/// The page on screen `seconds` after the screen opened and how opaque
/// it is, 0 to 1: fading in, shown, fading out, then a gap.
pub fn shown_at(pages: &[Page], seconds: f32) -> Option<(&Page, f32)> {
    let each = 2.0 * FADE_SECONDS + SHOW_SECONDS + BETWEEN_SECONDS;
    let seconds = seconds.max(0.0);
    let n = (seconds / each) as usize;
    let into = seconds - n as f32 * each;
    let out = into - FADE_SECONDS - SHOW_SECONDS;
    let alpha = if into < FADE_SECONDS {
        into / FADE_SECONDS
    } else if out < 0.0 {
        1.0
    } else if out < FADE_SECONDS {
        1.0 - out / FADE_SECONDS
    } else {
        return None;
    };
    pages.get(n).map(|p| (p, alpha))
}

/// The screen: the page's picture, at its own size in the middle of its
/// rect (the rect's placement, 3). The lines are laid out by [`lay_out`].
pub fn content(page: Option<&Page>) -> ScreenContent {
    let mut view = View::default();
    if let Some(p) = page.and_then(|p| p.picture.as_ref()) {
        // Pictures go by their file name without its extension.
        let stem = p.rsplit_once('.').map_or(p.as_str(), |(s, _)| s);
        view.pictures
            .insert(PICTURE.into(), stem.to_ascii_lowercase());
        view.placed.push(PICTURE.into());
    }
    ScreenContent {
        view,
        tables: Vec::new(),
    }
}

/// Each line's width in `Credits_TitleAndNames` (`CredEntR`), the
/// width of [`LINES`].
pub const ENTRY_WIDTH: f32 = 336.0;
/// The space the original leaves either side of the dots (`0x429b30`
/// adds 10 to each text's width).
pub const DOTS_GAP: f32 = 10.0;
/// The dots' rect is this far below its line's top (`DotLineR`).
pub const DOTS_DROP: f32 = 2.0;
/// The dots' words (`DotLineR`, 12 point in font 0).
pub const DOTS: &str =
    "...............................................................................";

/// Which text of a line a piece is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The title, on the left (`TitleT`, 14 point, flags `0x94`).
    Title,
    /// One of the names, against the right edge (`NamesT`, 14 point,
    /// flags `0x91`), under one another.
    Name,
    /// The dots between them (`DotLineR`), cut to `width`.
    Dots,
}

/// A piece of text placed in [`LINES`], from its top left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    pub words: String,
    pub at: [f32; 2],
    /// How much of the words shows (the dots' room).
    pub width: f32,
}

/// The page's lines as the original stacks them (`0x429b30`): each line
/// a `Credits_TitleAndNames` entry, as high as its title or its names
/// (whichever is higher), one under another in [`LINES`]. The title is on
/// the left and the names against the right edge; between them, where
/// there are names, a row of dots fills the room left, 10 clear of each.
/// `measure` gives a text's width and height (`dots` for the dots' font).
pub fn lay_out(page: &Page, measure: &mut dyn FnMut(&str, Kind) -> [f32; 2]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut y = 0.0;
    for (title, names) in &page.lines {
        let (mut title_w, mut title_h) = (0.0f32, 0.0);
        for t in title.split('\n') {
            let [w, h] = measure(t, Kind::Title);
            out.push(Piece {
                kind: Kind::Title,
                words: t.to_owned(),
                at: [0.0, y + title_h],
                width: w,
            });
            title_w = title_w.max(w);
            title_h += h;
        }
        let (mut names_w, mut names_h) = (0.0f32, 0.0);
        for n in names {
            let [w, h] = measure(n, Kind::Name);
            out.push(Piece {
                kind: Kind::Name,
                words: n.clone(),
                at: [ENTRY_WIDTH - w, y + names_h],
                width: w,
            });
            names_w = names_w.max(w);
            names_h += h;
        }
        let room = ENTRY_WIDTH - (title_w + DOTS_GAP) - (names_w + DOTS_GAP);
        if !names.is_empty() && room > 0.0 {
            out.push(Piece {
                kind: Kind::Dots,
                words: DOTS.to_owned(),
                at: [title_w + DOTS_GAP, y + DOTS_DROP],
                width: room,
            });
        }
        y += title_h.max(names_h);
    }
    out
}

/// What a click on the rect `name` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    MainMenu,
    Quit,
}

pub fn click(name: &str) -> Option<Done> {
    match name {
        MAIN_MENU => Some(Done::MainMenu),
        QUIT => Some(Done::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Credits01.png\r\nA STUDIO\r\n\r\nLead~Ann Smith\r\nTesters~Bo /pCy\r\nLong /pTitle~Di\r\n\r\n*\r\nx\r\n*\r\nCredits02.png\r\n*\r\n";

    #[test]
    fn pages_hold_titles_and_names() {
        let p = pages(SAMPLE);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].picture.as_deref(), Some("Credits01.png"));
        assert_eq!(
            p[0].lines,
            [
                ("A STUDIO".to_owned(), vec![]),
                (String::new(), vec![]),
                ("Lead".to_owned(), vec!["Ann Smith".to_owned()]),
                ("Testers".to_owned(), vec!["Bo".to_owned(), "Cy".to_owned()]),
                ("Long\nTitle".to_owned(), vec!["Di".to_owned()]),
            ]
        );
        assert_eq!(p[1].picture, None);
        assert!(p[2].lines.is_empty());
        let c = content(Some(&p[0]));
        assert_eq!(c.view.pictures[PICTURE], "credits01");
        assert_eq!(c.view.placed, [PICTURE]);
    }

    #[test]
    fn lines_have_titles_left_names_right_and_dots_between() {
        let p = pages(SAMPLE);
        // Every letter 5 wide, every line 15 high.
        let mut measure = |w: &str, _: Kind| [5.0 * w.chars().count() as f32, 15.0];
        let pieces = lay_out(&p[0], &mut measure);
        let at = |k: Kind, w: &str| pieces.iter().find(|x| x.kind == k && x.words == w).unwrap();
        // A heading alone: no dots.
        assert_eq!(at(Kind::Title, "A STUDIO").at, [0.0, 0.0]);
        // An empty line still takes a line.
        assert_eq!(at(Kind::Title, "Lead").at, [0.0, 30.0]);
        assert_eq!(at(Kind::Name, "Ann Smith").at, [ENTRY_WIDTH - 45.0, 30.0]);
        let dots = pieces.iter().find(|x| x.kind == Kind::Dots).unwrap();
        assert_eq!(dots.at, [20.0 + DOTS_GAP, 30.0 + DOTS_DROP]);
        assert_eq!(dots.width, ENTRY_WIDTH - 30.0 - 55.0);
        // Two names under one another make the line two high.
        assert_eq!(at(Kind::Name, "Bo").at, [ENTRY_WIDTH - 10.0, 45.0]);
        assert_eq!(at(Kind::Name, "Cy").at, [ENTRY_WIDTH - 10.0, 60.0]);
        // A title of two lines makes its line two high too.
        assert_eq!(at(Kind::Title, "Long").at, [0.0, 75.0]);
        assert_eq!(at(Kind::Title, "Title").at, [0.0, 90.0]);
        assert_eq!(at(Kind::Name, "Di").at, [ENTRY_WIDTH - 10.0, 75.0]);
        assert_eq!(pieces.iter().filter(|x| x.kind == Kind::Dots).count(), 3);
    }

    /// The install's credits: pages with pictures and lines (structure
    /// only).
    #[test]
    fn the_installs_credits_read() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            return;
        };
        let p = pages(&install.credits().unwrap());
        assert!(p.len() > 20, "{} pages", p.len());
        assert!(p[0].picture.is_some() && !p[0].lines.is_empty());
        assert!(p.iter().any(|page| page.picture.is_none()));
    }

    #[test]
    fn pages_follow_each_other() {
        let p = pages(SAMPLE);
        // A second's fade in, 7 shown, a second's fade out, 2 empty.
        assert_eq!(shown_at(&p, 0.0), Some((&p[0], 0.0)));
        assert_eq!(shown_at(&p, 0.25), Some((&p[0], 0.25)));
        assert_eq!(shown_at(&p, 5.0), Some((&p[0], 1.0)));
        assert_eq!(shown_at(&p, 8.75), Some((&p[0], 0.25)));
        assert_eq!(page_at(&p, 9.5), None, "between pages");
        assert_eq!(page_at(&p, 11.5), Some(&p[1]));
        assert_eq!(page_at(&p, 23.0), Some(&p[2]));
        assert_eq!(page_at(&p, 40.0), None, "after the last");
        assert_eq!(click(QUIT), Some(Done::Quit));
    }
}
