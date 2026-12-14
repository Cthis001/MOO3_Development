//! The CREDITS screen (plan 6.8), opened from the main menu: the
//! original's `Credits_Screen` (built at `0x42a3c0`), with
//! `credits.txt`'s pages shown one after another to the music of
//! `Unified Field Modulation.aif`.
//!
//! Each page of `credits.txt` is a picture's name (`Credits01.png`, under
//! `Graphics/UI/Credits`, or `x` for none), then its lines up to a `*`.
//! A line is a title and names split at `~`, names apart by `/p`. The
//! timer (`0x429b30`) fades a page in, shows it for
//! `creditsShowForXSeconds` (7 by default), fades it out and waits
//! `creditsSecondsInBetween` (2) before the next; after the last page the
//! screen stays empty. The port shows and hides the pages without the
//! fades.

use crate::main_screen::{ScreenContent, Table};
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
            page.lines
                .push((title.replace("/p", " ").trim().to_owned(), names));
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
    let each = SHOW_SECONDS + BETWEEN_SECONDS;
    let n = (seconds.max(0.0) / each) as usize;
    let into = seconds.max(0.0) - n as f32 * each;
    (into < SHOW_SECONDS).then(|| pages.get(n)).flatten()
}

/// The screen: the page's picture, and its lines as rows (a title, then
/// its names under one another beside it).
pub fn content(page: Option<&Page>) -> ScreenContent {
    let mut view = View::default();
    let mut rows = Vec::new();
    if let Some(page) = page {
        if let Some(p) = &page.picture {
            // Pictures go by their file name without its extension.
            let stem = p.rsplit_once('.').map_or(p.as_str(), |(s, _)| s);
            view.pictures
                .insert(PICTURE.into(), stem.to_ascii_lowercase());
        }
        for (title, names) in &page.lines {
            let mut names = names.iter();
            rows.push(vec![
                title.clone(),
                names.next().cloned().unwrap_or_default(),
            ]);
            rows.extend(names.map(|n| vec![String::new(), n.clone()]));
        }
    }
    ScreenContent {
        view,
        tables: vec![Table {
            rect: LINES,
            columns: vec![0, 470],
            headings: Vec::new(),
            rows,
            clicks: Vec::new(),
        }],
    }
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

    const SAMPLE: &str = "Credits01.png\r\nA STUDIO\r\n\r\nLead~Ann Smith\r\nTesters~Bo /pCy\r\n\r\n*\r\nx\r\n*\r\nCredits02.png\r\n*\r\n";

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
            ]
        );
        assert_eq!(p[1].picture, None);
        assert!(p[2].lines.is_empty());
        let c = content(Some(&p[0]));
        assert_eq!(c.tables[0].rows[3], ["Testers", "Bo"]);
        assert_eq!(c.tables[0].rows[4], ["", "Cy"]);
        assert_eq!(c.view.pictures[PICTURE], "credits01");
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
        assert_eq!(page_at(&p, 0.0), Some(&p[0]));
        assert_eq!(page_at(&p, 7.5), None, "between pages");
        assert_eq!(page_at(&p, 9.5), Some(&p[1]));
        assert_eq!(page_at(&p, 18.0), Some(&p[2]));
        assert_eq!(page_at(&p, 40.0), None, "after the last");
        assert_eq!(click(QUIT), Some(Done::Quit));
    }
}
