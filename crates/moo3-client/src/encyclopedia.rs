//! The Galactic Encyclopedia (`EncyclopediaScreen`), opened by the top
//! bar's ENCYCLOPEDIA button (`ency_rct`).
//!
//! Its words are all in the display strings: `wsEncyclopediaTitles.txt`
//! holds the table of contents (`EGH_nnnn`, "Chapter:KEY1,KEY2", in number
//! order; a line with no keys is a heading, ":" a gap) and, for each topic
//! `KEY`, its title (`EGT_KEY`), picture (`EGI_KEY`), search words
//! (`EGK_KEY`) and related topics (`EGR_KEY`); `wsEncyclopedia.txt` holds
//! its text (`EGC_KEY`).
//!
//! The port browses it: the table of contents or the subject index (every
//! topic by title) in the list on the left, and the picked topic's title,
//! picture, related topics and text on the right. Keyword search is not
//! ported.

use moo3_data::Strings;

use crate::image::Placed;
use crate::screen::{Align, Painter, TextStyle, View};

/// The window's layout and where it goes: under the top bar.
pub const LAYOUT: &str = "EncyclopediaScreen";
pub const AT: [f32; 2] = [0.0, 22.0];
/// The top bar's button that opens it.
pub const BUTTON: &str = "ency_rct";
/// The list box (`ListRect`): its rows' room and height
/// (`EncyclopediaEntry` is 218 by 21), and its scroll bar's left edge.
pub const LIST: &str = "ListRect";
pub const ROW: f32 = 21.0;
pub const LIST_INSIDE: [f32; 2] = [1.0, 1.0];
pub const LIST_WIDTH: f32 = 218.0;
pub const LIST_ROWS: usize = 18;
/// The topic's text list (`SR000000` in `BodyRect`).
pub const BODY: &str = "SR000000";
pub const BODY_BOX: &str = "BodyRect";
/// The see-also line, the radio buttons and CLOSE.
pub const ALSO: &str = "AlsoRect";
pub const CONTENTS_BUTTON: &str = "RadioTOC";
pub const INDEX_BUTTON: &str = "RadioInd";
pub const CLOSE: &str = "CloseRct";
/// The topic shown before any is picked (`0x4b7b60` falls back to
/// `EGT_EROR`): "*Welcome", picture `TFMetThe`, text "Please make your
/// selection.".
pub const WELCOME: &str = "EROR";

/// One topic.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Topic {
    pub key: String,
    pub title: String,
    pub text: String,
    /// The picture's name (`EncGalHuman`, `TFEconom`).
    pub picture: String,
    /// Related topics, by index.
    pub also: Vec<usize>,
}

/// A line of the table of contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Heading(String),
    Gap,
    /// A chapter and its topics, by index.
    Chapter(String, Vec<usize>),
    Topic(usize),
}

/// The whole encyclopedia.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Book {
    pub topics: Vec<Topic>,
    pub contents: Vec<Line>,
}

impl Book {
    pub fn from_strings(s: &Strings) -> Book {
        let mut book = Book::default();
        let mut keys: Vec<(u32, String)> = Vec::new();
        let mut topic_keys: Vec<String> = Vec::new();
        for t in s.tables() {
            for k in t.strings.keys() {
                if let Some(n) = k.strip_prefix("EGH_").and_then(|n| n.parse().ok()) {
                    keys.push((n, k.clone()));
                } else if let Some(key) = k.strip_prefix("EGT_") {
                    topic_keys.push(key.to_owned());
                }
            }
        }
        keys.sort();
        topic_keys.sort();
        topic_keys.dedup();
        let text = |k: String| s.get(&k).unwrap_or_default().to_owned();
        for key in &topic_keys {
            book.topics.push(Topic {
                key: key.clone(),
                title: text(format!("EGT_{key}")).trim().to_owned(),
                text: text(format!("EGC_{key}")),
                picture: text(format!("EGI_{key}")).trim().to_owned(),
                also: Vec::new(),
            });
        }
        let index = |k: &str| topic_keys.iter().position(|t| t == k.trim());
        for i in 0..book.topics.len() {
            let related = text(format!("EGR_{}", book.topics[i].key));
            book.topics[i].also = related.split(',').filter_map(index).collect();
        }
        for (_, k) in keys {
            let line = text(k);
            let (title, list) = line.split_once(':').unwrap_or((line.as_str(), ""));
            let title = title.trim();
            let topics: Vec<usize> = list.split(',').filter_map(index).collect();
            book.contents.push(if !topics.is_empty() {
                Line::Chapter(title.to_owned(), topics)
            } else if title.is_empty() {
                Line::Gap
            } else {
                Line::Heading(title.to_owned())
            });
        }
        book
    }

    /// The welcome topic ([`WELCOME`]), if the strings have it.
    pub fn welcome(&self) -> Option<usize> {
        self.topics.iter().position(|t| t.key == WELCOME)
    }

    /// The topics by title, for the subject index.
    pub fn index(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.topics.len()).collect();
        all.sort_by_key(|&i| self.topics[i].title.to_ascii_lowercase());
        all
    }
}

/// The open window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Window {
    /// The subject index rather than the table of contents.
    pub index: bool,
    /// The first line of the list shown, and of the topic's text.
    pub first: usize,
    pub text_first: usize,
    pub picked: Option<usize>,
}

/// A row of the list: its words, whether it is a heading, and the topic a
/// click on it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub words: String,
    pub heading: bool,
    pub topic: Option<usize>,
}

impl Window {
    /// The list's rows: the table of contents, each chapter followed by
    /// its topics when it has more than one, or the subject index.
    pub fn rows(&self, book: &Book) -> Vec<Row> {
        let topic = |i: usize, indent: &str| Row {
            words: format!("{indent}{}", book.topics[i].title),
            heading: false,
            topic: Some(i),
        };
        if self.index {
            return book.index().into_iter().map(|i| topic(i, "")).collect();
        }
        let mut out = Vec::new();
        for line in &book.contents {
            match line {
                Line::Heading(h) => out.push(Row {
                    words: h.trim_end_matches(':').to_owned(),
                    heading: true,
                    topic: None,
                }),
                Line::Gap => out.push(Row {
                    words: String::new(),
                    heading: false,
                    topic: None,
                }),
                Line::Chapter(title, topics) => {
                    out.push(Row {
                        words: title.clone(),
                        heading: false,
                        topic: topics.first().copied(),
                    });
                    if topics.len() > 1 {
                        out.extend(topics.iter().map(|&i| topic(i, "   ")));
                    }
                }
                Line::Topic(i) => out.push(topic(*i, "")),
            }
        }
        // No gap at the very top.
        while out.first().is_some_and(|r| r.words.is_empty()) {
            out.remove(0);
        }
        out
    }

    /// The last first row that still fills the list.
    pub fn last_first(&self, book: &Book) -> usize {
        self.rows(book).len().saturating_sub(LIST_ROWS)
    }

    /// Opens topic `i`, its text from the top.
    pub fn pick(&mut self, i: usize) {
        self.picked = Some(i);
        self.text_first = 0;
    }

    /// What the layout shows: the list's mode and the picked topic.
    pub fn view(&self, book: &Book) -> View {
        let mut v = View::default();
        v.radio.insert("RadIndex".into(), usize::from(self.index));
        v.checks.insert(CONTENTS_BUTTON.into(), !self.index);
        v.checks.insert(INDEX_BUTTON.into(), self.index);
        // The list's rows are drawn by [`Window::rows_drawn`].
        v.hide.push("SR000001".into());
        v.hide.push("TOCScrTh".into());
        // With none picked, the welcome topic (`0x4b7b60`); a title's
        // leading "*" is dropped (`0x4b7540`).
        let shown = self.picked.or_else(|| book.welcome());
        match shown.and_then(|i| book.topics.get(i)) {
            Some(t) => {
                let title = t.title.strip_prefix('*').unwrap_or(&t.title);
                v.texts.insert("TopicRct".into(), title.to_owned());
                v.texts.insert(BODY.into(), t.text.clone());
                v.scroll.insert(BODY.into(), self.text_first);
                v.sizes.insert(BODY.into(), [361.0, 168.0]);
                let also: Vec<&str> = t
                    .also
                    .iter()
                    .filter_map(|&i| book.topics.get(i))
                    .map(|t| t.title.as_str())
                    .collect();
                v.texts.insert(ALSO.into(), also.join(", "));
                if t.picture.is_empty() {
                    v.hide.push("TopicImg".into());
                } else {
                    v.pictures.insert("TopicImg".into(), t.picture.clone());
                }
            }
            None => {
                v.texts.insert("TopicRct".into(), String::new());
                v.texts.insert(BODY.into(), String::new());
                v.texts.insert(ALSO.into(), String::new());
                v.hide.push("TopicImg".into());
            }
        }
        v
    }

    /// The list's rows that show, as words in the list box at `list` (its
    /// top left inside).
    pub fn rows_drawn(&self, book: &Book, list: [f32; 2], paint: &mut dyn Painter) -> Vec<Placed> {
        let mut out = Vec::new();
        let k = paint.scale();
        for (n, row) in self
            .rows(book)
            .into_iter()
            .skip(self.first)
            .take(LIST_ROWS)
            .enumerate()
        {
            if row.words.is_empty() {
                continue;
            }
            let lit = row.topic.is_some() && row.topic == self.picked;
            // Dark words on the list's pale box; headings in red, the
            // open topic in blue.
            let colour = if row.heading {
                Some([120, 0, 0])
            } else if lit {
                Some([0, 0, 170])
            } else {
                Some([12, 14, 24])
            };
            let style = TextStyle {
                words: String::new(),
                key: None,
                size: 10.0,
                font: 1,
                align: Align::Left,
                valign: Align::Centre,
                wrap: false,
                breaks: false,
                one_line: false,
                inset: 0.0,
                drop: 0.0,
                colour,
            };
            let Some(image) = paint.text(&row.words, &style) else {
                continue;
            };
            let h = image.height as f32 / k;
            let w = (image.width as f32 / k).min(LIST_WIDTH - 10.0);
            let top = list[1] + n as f32 * ROW;
            out.push(Placed {
                image,
                at: [list[0] + 5.0, top + (ROW - h) / 2.0],
                size: [w, h],
            });
        }
        out
    }

    /// A click at `q` in the list box at `list`: the row's topic opens.
    pub fn list_click(&mut self, book: &Book, list: [f32; 2], q: [f32; 2]) -> bool {
        let y = q[1] - list[1];
        if y < 0.0 || q[0] < list[0] || q[0] >= list[0] + LIST_WIDTH {
            return false;
        }
        let n = self.first + (y / ROW) as usize;
        if let Some(i) = self.rows(book).get(n).and_then(|r| r.topic) {
            self.pick(i);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        let mut b = Book::default();
        for (key, title) in [
            ("SIT1", "Using the SitRep"),
            ("PL01", "Planets"),
            ("PL02", "Zoo"),
        ] {
            b.topics.push(Topic {
                key: key.into(),
                title: title.into(),
                ..Topic::default()
            });
        }
        b.topics[0].also = vec![1];
        b.contents = vec![
            Line::Gap,
            Line::Heading("Getting Started:".into()),
            Line::Chapter("Situation Report".into(), vec![0]),
            Line::Chapter("Planet Screen".into(), vec![1, 2]),
        ];
        b
    }

    #[test]
    fn the_contents_list_chapters_and_their_topics() {
        let b = book();
        let w = Window::default();
        let rows = w.rows(&b);
        let words: Vec<_> = rows.iter().map(|r| r.words.as_str()).collect();
        assert_eq!(
            words,
            [
                "Getting Started",
                "Situation Report",
                "Planet Screen",
                "   Planets",
                "   Zoo"
            ]
        );
        assert!(rows[0].heading);
        assert_eq!(rows[1].topic, Some(0));
        assert_eq!(rows[2].topic, Some(1));
    }

    #[test]
    fn the_index_lists_topics_by_title_and_a_pick_shows_one() {
        let b = book();
        let mut w = Window {
            index: true,
            ..Window::default()
        };
        let words: Vec<_> = w.rows(&b).into_iter().map(|r| r.words).collect();
        assert_eq!(words, ["Planets", "Using the SitRep", "Zoo"]);
        assert!(w.list_click(&b, [0.0, 0.0], [10.0, ROW * 1.5]));
        assert_eq!(w.picked, Some(0));
        let v = w.view(&b);
        assert_eq!(v.texts["TopicRct"], "Using the SitRep");
        assert_eq!(v.texts[ALSO], "Planets");
    }

    #[test]
    fn with_nothing_picked_the_welcome_topic_shows() {
        let mut b = book();
        b.topics.push(Topic {
            key: WELCOME.into(),
            title: "*Welcome".into(),
            text: "Please make your selection.".into(),
            picture: "TFMetThe".into(),
            also: Vec::new(),
        });
        let v = Window::default().view(&b);
        assert_eq!(v.texts["TopicRct"], "Welcome");
        assert_eq!(v.texts[BODY], "Please make your selection.");
        assert_eq!(v.pictures["TopicImg"], "TFMetThe");
        assert!(!v.hide.iter().any(|h| h == "TopicImg"));
    }
}

#[cfg(test)]
mod install_tests {
    use super::*;

    #[test]
    fn the_install_holds_the_whole_encyclopedia() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let strings = install.strings("English").unwrap();
        let book = Book::from_strings(&strings);
        assert!(book.topics.len() > 150, "{} topics", book.topics.len());
        let sitrep = book.topics.iter().find(|t| t.key == "SIT1").unwrap();
        assert_eq!(sitrep.title, "Using the SitRep");
        assert!(sitrep.text.contains("Situation Report"));
        let w = Window::default();
        let rows = w.rows(&book);
        assert_eq!(rows[0].words, "Getting Started");
        assert!(rows[0].heading);
        let welcome = &book.topics[book.welcome().unwrap()];
        assert_eq!(welcome.title, "*Welcome");
        assert_eq!(welcome.picture, "TFMetThe");
        assert!(welcome.text.contains("Please make your selection."));
        // Every topic is in the index once.
        assert_eq!(book.index().len(), book.topics.len());
    }
}
