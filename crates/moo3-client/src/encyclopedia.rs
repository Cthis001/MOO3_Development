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
//! The port browses it: the table of contents, the subject index (every
//! topic by title, but those whose title starts with "*") or what a keyword
//! search found in the list on the left, and the picked topic's title,
//! picture, related topics and text on the right.

use moo3_data::Strings;

use crate::image::{clipped, Placed};
use crate::screen::{linked, place_text, scroll_step, Align, Area, Painter, TextStyle, View};
use crate::scroll_bar::{showing, Bar, Fit};
use crate::setup::{Key, TextField};

/// The window's layout and where it goes: under the top bar.
pub const LAYOUT: &str = "EncyclopediaScreen";
pub const AT: [f32; 2] = [2.0, 22.0];
/// The top bar's button that opens it.
pub const BUTTON: &str = "ency_rct";
/// The list box (`ListRect`): its rows' room and height
/// (`EncyclopediaEntry` is 218 by 21), and its scroll bar's left edge.
pub const LIST: &str = "ListRect";
pub const ROW: f32 = 21.0;
pub const LIST_INSIDE: [f32; 2] = [1.0, 1.0];
pub const LIST_WIDTH: f32 = 218.0;
pub const LIST_ROWS: usize = 18;
/// How much of the box shows rows: the nineteenth is cut.
pub const LIST_HEIGHT: f32 = 393.0;
/// How high the box is for its bar, which hangs on the whole of it
/// (`SCRRHOOK`): at its end the list is 2 short of its last pixel.
const LIST_ROOM: f32 = 395.0;
/// How high its bar's track is.
const LIST_TRACK: f32 = 363.0;
/// The rect of a row's words.
const WORDS: [f32; 2] = [85.0, 20.0];
/// The list's scroll bar thumb.
const LIST_THUMB: &str = "SH000001";
/// The keyword box, its words' place in it, and its button (`0x4b7890`,
/// which Enter in the box runs too).
pub const FIND_BOX: &str = "TextEntR";
const FIND_WORDS: &str = "TextEntR/@3,2";
pub const FIND: &str = "FindBRct";
/// The longest keyword (the last number of the box's `SRTXTEDT`).
pub const FIND_MAX: usize = 28;
/// The words a search leaves out (`UNI_ARTS`), and the order the index
/// sorts by (`UNI_SORT`: each entry's letters are alike).
const ARTICLES: &str = "UNI_ARTS";
const ORDER: &str = "UNI_SORT";
/// The topic's text list (`SR000000` in `BodyRect`).
pub const BODY: &str = "SR000000";
pub const BODY_BOX: &str = "BodyRect";
/// The see-also line, the radio buttons and CLOSE.
pub const ALSO: &str = "AlsoRect";
pub const CONTENTS_BUTTON: &str = "RadioTOC";
pub const INDEX_BUTTON: &str = "RadioInd";
pub const CLOSE: &str = "CloseRct";
/// Where a row's words start, and a topic's under its heading; and the
/// tile behind the picked one (`0x4b7bd0`).
const EDGE: f32 = 5.0;
const INDENT: f32 = 10.0;
const PICKED: &str = "c4white_semi";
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
    /// The words it is found by, in small letters.
    pub keywords: Vec<String>,
}

/// The whole encyclopedia.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Book {
    /// In the order a search lists them ([`stored`]).
    pub topics: Vec<Topic>,
    /// The table of contents: each heading, blanks before it and all, and
    /// its topics, by index.
    pub contents: Vec<(String, Vec<usize>)>,
    /// The words a search leaves out.
    pub articles: Vec<String>,
    /// The letters in the index's order, those alike together.
    pub order: Vec<String>,
}

/// Where the original's table of strings holds topic `key`'s search words: a
/// string's id is the first 8 letters of its key with the last the highest
/// byte (`0x6f0960`), so the table stands by key read from its end.
fn stored(key: &str) -> Vec<char> {
    let mut id: Vec<char> = "EGK_".chars().chain(key.chars()).take(8).collect();
    id.reverse();
    id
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
        topic_keys.sort_by_key(|k| stored(k));
        topic_keys.dedup();
        let text = |k: String| s.get(&k).unwrap_or_default().to_owned();
        for key in &topic_keys {
            book.topics.push(Topic {
                key: key.clone(),
                title: text(format!("EGT_{key}")).trim().to_owned(),
                text: text(format!("EGC_{key}")),
                picture: text(format!("EGI_{key}")).trim().to_owned(),
                also: Vec::new(),
                keywords: text(format!("EGK_{key}"))
                    .split(',')
                    .map(|w| w.trim().to_lowercase())
                    .filter(|w| !w.is_empty())
                    .collect(),
            });
        }
        book.articles = text(ARTICLES.into())
            .split(',')
            .map(|w| w.trim().to_lowercase())
            .collect();
        book.order = text(ORDER.into())
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let index = |k: &str| topic_keys.iter().position(|t| t == k.trim());
        for i in 0..book.topics.len() {
            let related = text(format!("EGR_{}", book.topics[i].key));
            let mut also: Vec<usize> = related.split(',').filter_map(index).collect();
            also.sort_by_key(|&t| book.rank(&book.topics[t].title));
            book.topics[i].also = also;
        }
        for (_, k) in keys {
            let line = text(k);
            let (title, list) = line.split_once(':').unwrap_or((line.as_str(), ""));
            let topics: Vec<usize> = list.split(',').filter_map(index).collect();
            book.contents.push((title.trim_end().to_owned(), topics));
        }
        book
    }

    /// The welcome topic ([`WELCOME`]), if the strings have it.
    pub fn welcome(&self) -> Option<usize> {
        self.topics.iter().position(|t| t.key == WELCOME)
    }

    /// Where a title sorts (`0x6eace0`): letter by letter by the order's
    /// entries, any other letter before them all, a shorter title first.
    fn rank(&self, title: &str) -> Vec<usize> {
        let place = |c| self.order.iter().position(|alike| alike.contains(c));
        title
            .chars()
            .map(|c| place(c).map_or(0, |n| n + 1))
            .collect()
    }

    /// The topics by title, for the subject index: those whose title
    /// starts with "*" are left out (`0x497cd0`).
    pub fn index(&self) -> Vec<usize> {
        let listed = |&i: &usize| !self.topics[i].title.starts_with('*');
        let mut all: Vec<usize> = (0..self.topics.len()).filter(listed).collect();
        all.sort_by_key(|&i| self.rank(&self.topics[i].title));
        all
    }

    /// The topics found by `words` (`0x498860`, `0x498b10`): one of their
    /// keywords is the words, in any letters, the articles left out of
    /// them. They are listed as they are stored, neither ranked nor sorted.
    pub fn find(&self, words: &str) -> Vec<usize> {
        let words = words.to_lowercase();
        let kept: Vec<&str> = words
            .split_whitespace()
            .filter(|w| !self.articles.iter().any(|a| a == w))
            .collect();
        let words = kept.join(" ");
        let found = |&i: &usize| self.topics[i].keywords.contains(&words);
        (0..self.topics.len()).filter(found).collect()
    }
}

/// What the list shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Listed {
    #[default]
    Contents,
    Index,
    /// What a keyword search found.
    Found(Vec<usize>),
}

/// The open window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Window {
    pub listed: Listed,
    /// Where the list's bar is, and the topic's text's.
    pub bar: Bar,
    /// How many pixels of the list are above its box, where its bar does
    /// not say: its rows changed under it, and the bar has not moved since.
    stands: Option<f32>,
    pub text_bar: Bar,
    pub picked: Option<usize>,
    /// A search has let go of the lit row: the topic stays, but no list
    /// lights its row until one is picked (`0x4b7ee0`).
    unlit: bool,
    /// The keyword box, and whether it takes the keys.
    pub keyword: TextField,
    pub typing: bool,
}

/// A row of the list: a heading, in bold letters, or the topic a click on
/// it opens, set in from the left under a heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub words: String,
    pub indent: f32,
    pub topic: Option<usize>,
}

impl Window {
    /// The window as it opens, on the table of contents and `picked`.
    pub fn open(picked: Option<usize>) -> Window {
        Window {
            picked,
            keyword: TextField::new(FIND_MAX),
            ..Window::default()
        }
    }

    /// The list's rows: the table of contents and the subject index with
    /// their headings (`0x4b7c90`; the index has one at each new first
    /// letter), or the topics found.
    pub fn rows(&self, book: &Book) -> Vec<Row> {
        let heading = |words: &str| Row {
            words: words.to_owned(),
            indent: EDGE,
            topic: None,
        };
        let topic = |i: usize, indent: f32| Row {
            words: book.topics[i].title.clone(),
            indent,
            topic: Some(i),
        };
        let mut out = Vec::new();
        match &self.listed {
            Listed::Contents => {
                for (title, topics) in &book.contents {
                    out.push(heading(title));
                    out.extend(topics.iter().map(|&i| topic(i, INDENT)));
                }
            }
            Listed::Index => {
                let mut last = Vec::new();
                for i in book.index() {
                    let title = &book.topics[i].title;
                    let first: String = title.chars().take(1).collect();
                    let rank = book.rank(&first);
                    if rank != last {
                        out.push(heading(&first));
                        last = rank;
                    }
                    out.push(topic(i, INDENT));
                }
            }
            Listed::Found(topics) => out.extend(topics.iter().map(|&i| topic(i, EDGE))),
        }
        out
    }

    /// Shows the table of contents or the index; nothing changes when it
    /// shows already. The list stays as many pixels down as it was, past
    /// the end of a shorter one too, which then shows nothing until its bar
    /// moves (`0x4b7af0`; kept: `docs/original-bugs.md`). Only a thumb past
    /// its new way is pulled back. In 1.3 a shorter list shows its end, and
    /// the thumb stands where the list does.
    pub fn list(&mut self, listed: Listed, book: &Book, edition: moo3_sim::Edition) {
        if self.listed != listed {
            let above = self.above(book);
            self.listed = listed;
            if !edition.is_original() {
                self.stands = None;
                self.bar = Bar::at(above, self.fit(book));
                return;
            }
            self.stands = Some(above);
            self.bar = self.bar.step(0, self.fit(book));
        }
    }

    /// The topic whose row is lit.
    fn lit(&self) -> Option<usize> {
        self.picked.filter(|_| !self.unlit)
    }

    /// How many pixels of the list are above its box.
    fn above(&self, book: &Book) -> f32 {
        let by_bar = || self.bar.above(self.fit(book));
        self.stands.unwrap_or_else(by_bar)
    }

    /// `n` presses of the list's arrow: it goes where the thumb says.
    fn step(&mut self, n: isize, book: &Book) {
        self.bar = self.bar.step(n, self.fit(book));
        self.stands = None;
    }

    /// A press `y` down the list's bar. The track moves the list from where
    /// it stands (`0x704070`), and the thumb after it; all else puts the
    /// list where the thumb is.
    pub fn press_bar(&mut self, y: f32, book: &Book) {
        let fit = self.fit(book);
        let way = self.bar.track(y, fit);
        match self.stands.take().filter(|_| way != 0) {
            Some(stands) => {
                let end = (fit.tall - fit.room).max(0.0);
                let to = stands + f32::from(way) * fit.room;
                let to = if way > 0 { to.min(end) } else { to.max(0.0) };
                self.bar = Bar::at(to, fit);
                self.stands = Some(to);
            }
            None => self.bar = self.bar.press(y, fit),
        }
    }

    /// FIND IT, or Enter in the box: lists the topics the keyword finds;
    /// nothing while the box is empty.
    pub fn find(&mut self, book: &Book) {
        if !self.keyword.text.is_empty() {
            self.listed = Listed::Found(book.find(&self.keyword.text));
            self.bar = Bar::default();
            self.stands = None;
            self.unlit = true;
        }
    }

    /// A key while the box takes them; Tab leaves it. Escape is the
    /// screen's own and closes it.
    pub fn key(&mut self, key: &Key, book: &Book) {
        match key {
            Key::Enter => self.find(book),
            Key::Tab => self.typing = false,
            key => {
                self.keyword.key(key);
            }
        }
    }

    /// How the list fits its box.
    pub fn fit(&self, book: &Book) -> Fit {
        Fit::even(self.rows(book).len(), ROW, LIST_ROOM).on_track(LIST_TRACK)
    }

    /// Opens topic `i`, its text from the top.
    pub fn pick(&mut self, i: usize) {
        self.picked = Some(i);
        self.unlit = false;
        self.text_bar = Bar::default();
    }

    /// What the layout shows: the list's mode and the picked topic.
    pub fn view(&self, book: &Book) -> View {
        let mut v = View::default();
        // After a search neither button is pressed.
        let (contents, index) = (
            self.listed == Listed::Contents,
            self.listed == Listed::Index,
        );
        let chosen = [contents, index].iter().position(|&on| on);
        v.radio
            .insert("RadIndex".into(), chosen.unwrap_or(usize::MAX));
        v.checks.insert(CONTENTS_BUTTON.into(), contents);
        v.checks.insert(INDEX_BUTTON.into(), index);
        // The pressed one's words go 2 right and down (`0x4b7a50`).
        for (button, on) in [(CONTENTS_BUTTON, contents), (INDEX_BUTTON, index)] {
            if on {
                v.nudge.insert(button.into(), [2.0, 2.0]);
            }
        }
        v.texts
            .insert(FIND_WORDS.into(), self.keyword.shown(self.typing));
        // The list's rows are drawn by [`Window::rows_drawn`].
        v.hide.push("SR000001".into());
        self.bar.show_thumb(LIST_THUMB, self.fit(book), &mut v);
        // With none picked, the welcome topic (`0x4b7b60`); a title's
        // leading "*" is dropped (`0x4b7540`).
        let shown = self.picked.or_else(|| book.welcome());
        match shown.and_then(|i| book.topics.get(i)) {
            Some(t) => {
                let title = t.title.strip_prefix('*').unwrap_or(&t.title);
                v.texts.insert("TopicRct".into(), title.to_owned());
                v.texts.insert(BODY.into(), t.text.clone());
                v.scroll.insert(BODY.into(), self.text_bar);
                v.sizes.insert(BODY.into(), [361.0, 168.0]);
                // Each a link on a line of its own (`0x4b7240`).
                let also: Vec<String> = t
                    .also
                    .iter()
                    .map(|&i| linked(&book.topics[i].title))
                    .collect();
                v.texts.insert(ALSO.into(), also.join("/p"));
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
        let end = [list[0] + LIST_WIDTH, list[1] + LIST_HEIGHT];
        let rows = self.rows(book);
        let above = self.above(book);
        for (n, down) in showing(&vec![ROW; rows.len()], above, LIST_HEIGHT) {
            let (row, top) = (&rows[n], list[1] + down);
            let mut put = |image, at, size| {
                out.extend(clipped(Placed { image, at, size }, list, end));
            };
            if row.topic.is_some() && row.topic == self.lit() {
                if let Some(image) = paint.picture(PICKED) {
                    put(image, [list[0], top], [LIST_WIDTH, ROW]);
                }
            }
            // `EncyclopediaEntry`'s words, a heading's in the wide font.
            let style = TextStyle {
                words: String::new(),
                key: None,
                size: 12.0,
                font: if row.topic.is_some() { 4 } else { 2 },
                align: Align::Left,
                valign: Align::Centre,
                wrap: false,
                // Keeps the blanks a chapter's name starts with.
                breaks: true,
                one_line: true,
                inset: 0.0,
                drop: -1.0,
                colour: Some([0, 0, 0]),
            };
            let mut words = Vec::new();
            let at = [list[0] + row.indent, top];
            place_text(at, WORDS, &row.words, &style, paint, &mut words);
            for w in words {
                put(w.image, w.at, w.size);
            }
        }
        out
    }

    /// The wheel at `q` among the window's `parts`, as `by` presses of an
    /// arrow: the list or the topic's text under it scrolls.
    pub fn wheel(&mut self, book: &Book, parts: &[Area], q: [f32; 2], by: isize) {
        let on = |name: &str| parts.iter().any(|a| a.name == name && a.contains(q));
        if on(LIST) {
            self.step(by, book);
        } else if on(BODY_BOX) {
            self.text_bar = scroll_step(BODY, self.text_bar, by);
        }
    }

    /// A click at `q` in the list box at `list`: the row's topic opens.
    pub fn list_click(&mut self, book: &Book, list: [f32; 2], q: [f32; 2]) -> bool {
        let y = q[1] - list[1];
        if y < 0.0 || q[0] < list[0] || q[0] >= list[0] + LIST_WIDTH {
            return false;
        }
        let n = ((y + self.above(book)) / ROW) as usize;
        if let Some(i) = self.rows(book).get(n).and_then(|r| r.topic) {
            self.pick(i);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_sim::Edition;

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
            ("  Getting Started".into(), vec![]),
            (String::new(), vec![]),
            ("Situation Report".into(), vec![0]),
            ("Planet Screen".into(), vec![1, 2]),
        ];
        b.order = ["Pp", "Uu", "Zz"].map(str::to_owned).to_vec();
        b.articles = ["a", "the"].map(str::to_owned).to_vec();
        b.topics[1].keywords = vec!["planet".into(), "home world".into()];
        b.topics[2].keywords = vec!["planet".into()];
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
                "  Getting Started",
                "",
                "Situation Report",
                "Using the SitRep",
                "Planet Screen",
                "Planets",
                "Zoo"
            ]
        );
        assert_eq!(rows[2].topic, None);
        assert_eq!((rows[3].topic, rows[3].indent), (Some(0), INDENT));
    }

    #[test]
    fn the_index_lists_topics_by_title_and_a_pick_shows_one() {
        let b = book();
        let mut w = Window {
            listed: Listed::Index,
            ..Window::default()
        };
        let words: Vec<_> = w.rows(&b).into_iter().map(|r| r.words).collect();
        assert_eq!(words, ["P", "Planets", "U", "Using the SitRep", "Z", "Zoo"]);
        // A heading opens nothing.
        assert!(w.list_click(&b, [0.0, 0.0], [10.0, ROW * 2.5]));
        assert_eq!(w.picked, None);
        assert!(w.list_click(&b, [0.0, 0.0], [10.0, ROW * 3.5]));
        assert_eq!(w.picked, Some(0));
        let v = w.view(&b);
        assert_eq!(v.texts["TopicRct"], "Using the SitRep");
        assert_eq!(v.texts[ALSO], linked("Planets"));
        // Several stand one a line.
        let mut b = b;
        b.topics[0].also = vec![1, 2];
        let two = [linked("Planets"), linked("Zoo")].join("/p");
        assert_eq!(w.view(&b).texts[ALSO], two);
    }

    /// The contents' end is a box of 395 down, whole words at the top.
    #[test]
    fn the_end_of_the_list_is_a_whole_row() {
        let mut b = book();
        b.contents = vec![("A".into(), vec![0; 99])];
        let mut w = Window::default();
        w.step(1000, &b);
        assert_eq!(w.above(&b), 100.0 * ROW - 395.0);
        // The words start (20 - 12) / 2 down their row.
        assert_eq!(w.above(&b) % ROW, 4.0);
    }

    /// The index after the end of the contents is empty until its bar
    /// moves (`0x4b7af0`).
    #[test]
    fn the_index_stands_where_the_contents_did() {
        let mut b = book();
        let one = b.topics[2].clone();
        b.topics.resize(60, one);
        b.contents = vec![("A".into(), vec![0; 199])];
        let end = 200.0 * ROW - 395.0;
        let mut w = Window::default();
        // From the top it opens at the top.
        w.list(Listed::Index, &b, Edition::Original);
        assert_eq!(w.above(&b), 0.0);
        w.list(Listed::Contents, &b, Edition::Original);
        w.step(1000, &b);
        w.list(Listed::Index, &b, Edition::Original);
        let tall = w.fit(&b).tall;
        assert!(tall > 395.0 && tall < end);
        assert_eq!(w.above(&b), end);
        // A click on the empty list picks nothing.
        assert!(w.list_click(&b, [0.0, 0.0], [10.0, 30.0]));
        assert_eq!(w.picked, None);
        // The contents again stand where they did.
        let empty = w.clone();
        w.list(Listed::Contents, &b, Edition::Original);
        assert_eq!(w.above(&b), end);
        // An arrow or the wheel, either way, puts the list by its thumb.
        for (n, y) in [(-1, 5.0), (1, 390.0)] {
            let (mut w, mut arrow) = (empty.clone(), empty.clone());
            w.step(n, &b);
            arrow.press_bar(y, &b);
            assert_eq!(w, arrow);
            assert!(w.above(&b) <= tall - 395.0);
        }
        // The track goes a box up from where the list stands.
        let mut track = empty.clone();
        track.press_bar(20.0, &b);
        assert_eq!(track.above(&b), end - 395.0);
        while track.above(&b) > 0.0 {
            track.press_bar(16.0, &b);
        }
        // A held thumb puts the list where it is.
        let mut held = empty.clone();
        crate::thumb::press([0.0; 2], || held.press_bar(379.0, &b));
        assert_eq!(held.above(&b), tall - 395.0);
        crate::thumb::release();
        // A search starts at the top.
        let mut found = empty;
        found.keyword.text = "planet".into();
        found.find(&b);
        assert_eq!(found.above(&b), 0.0);
    }

    /// In 1.3 a shorter list shows its end, and the bar says so.
    #[test]
    fn a_shorter_list_shows_its_end_in_1_3() {
        let mut b = book();
        let one = b.topics[2].clone();
        b.topics.resize(60, one);
        b.contents = vec![("A".into(), vec![0; 199])];
        let mut w = Window::default();
        w.list(Listed::Contents, &b, Edition::V1_3);
        w.step(1000, &b);
        w.list(Listed::Index, &b, Edition::V1_3);
        let end = w.fit(&b).tall - 395.0;
        assert!((w.above(&b) - end).abs() <= 1.0);
        assert!(w.list_click(&b, [0.0, 0.0], [10.0, 30.0]));
        assert!(w.picked.is_some() || w.stands.is_none());
        // Back in the longer one it stands there still.
        w.list(Listed::Contents, &b, Edition::V1_3);
        assert!((w.above(&b) - end).abs() <= 2.0);
        // An arrow goes on from there.
        w.step(1, &b);
        assert!(w.above(&b) > end);
        // One that fits stands at its top.
        b.topics.truncate(4);
        b.contents = vec![("A".into(), vec![0; 199])];
        w.step(1000, &b);
        w.list(Listed::Index, &b, Edition::V1_3);
        assert_eq!(w.above(&b), 0.0);
    }

    /// The original's list after FIND IT, and TABLE OF CONTENTS after that.
    #[test]
    fn a_search_lets_go_of_the_lit_row() {
        let b = book();
        let mut w = Window::default();
        w.pick(1);
        assert_eq!(w.lit(), Some(1));
        w.list(Listed::Index, &b, Edition::Original);
        assert_eq!(w.lit(), Some(1));
        w.find(&b);
        assert_eq!(w.lit(), Some(1), "nothing is looked for");
        w.keyword.text = "planet".into();
        w.find(&b);
        assert_eq!((w.picked, w.lit()), (Some(1), None));
        w.list(Listed::Contents, &b, Edition::Original);
        assert_eq!(w.lit(), None);
        w.pick(1);
        assert_eq!(w.lit(), Some(1));
    }

    /// The wheel moves what the pointer is on, the list or the text.
    #[test]
    fn the_wheel_scrolls_the_list_and_the_text() {
        let mut b = book();
        let one = b.topics[2].clone();
        b.topics.resize(60, one);
        let mut w = Window {
            listed: Listed::Index,
            ..Window::default()
        };
        let area = |name: &str, x: f32| Area {
            name: name.into(),
            at: [x, 0.0],
            size: [100.0; 2],
            opens: None,
            clickable: false,
            label: String::new(),
            press: "",
            rollover: None,
            local: [x, 0.0],
            lights: false,
            repeats: false,
            track: None,
            waits: false,
        };
        let parts = [area(LIST, 0.0), area(BODY_BOX, 200.0)];
        let text = Fit::new(100.0, 300.0);
        crate::screen::drew_list(BODY, text);
        w.wheel(&b, &parts, [150.0, 50.0], 4);
        assert_eq!((w.bar, w.text_bar), (Bar::default(), Bar::default()));
        w.wheel(&b, &parts, [50.0, 50.0], 4);
        let fit = w.fit(&b);
        assert_eq!(w.bar, Bar::default().step(4, fit));
        assert!(w.bar.above(fit) > 0.0);
        w.wheel(&b, &parts, [250.0, 50.0], 4);
        assert_eq!(w.text_bar, Bar::default().step(4, text));
    }

    #[test]
    fn a_keyword_lists_the_topics_it_finds() {
        let b = book();
        let mut w = Window::open(None);
        // Enter in the empty box does nothing.
        w.key(&Key::Enter, &b);
        assert_eq!(w.listed, Listed::Contents);
        w.key(&Key::Text("The Planet".into()), &b);
        w.key(&Key::Enter, &b);
        assert_eq!(w.listed, Listed::Found(vec![1, 2]));
        let rows = w.rows(&b);
        assert_eq!((rows[0].topic, rows[0].indent), (Some(1), EDGE));
        let v = w.view(&b);
        assert!(!v.checks[CONTENTS_BUTTON] && !v.checks[INDEX_BUTTON]);
        assert!(v.nudge.is_empty());
        // The pressed button's words are lower.
        let v = Window::open(None).view(&b);
        assert_eq!(v.nudge[CONTENTS_BUTTON], [2.0, 2.0]);
        assert!(!v.nudge.contains_key(INDEX_BUTTON));
        // Only a whole keyword counts.
        assert_eq!(b.find("home world"), [1]);
        assert!(b.find("home").is_empty());
        assert!(b.find("the").is_empty());
    }

    /// What a search finds stands by key read from its end, a short key's
    /// blanks in front of it (`0x6f0960`).
    #[test]
    fn a_search_lists_topics_by_the_ends_of_their_keys() {
        let mut lines = String::new();
        for key in ["AAA9", "ABB1", "BAA1", "CAB", "ZZZ1", "ZZAB"] {
            lines += &format!("\\*EGT_{key} Topic {key}\n\\*EGK_{key} comet,tail\n");
        }
        let mut s = Strings::default();
        s.insert(moo3_data::StringTable::parse_str("wsInvented.txt", &lines));
        let b = Book::from_strings(&s);
        let found: Vec<_> = b.find("comet").iter().map(|&i| &b.topics[i].key).collect();
        assert_eq!(found, ["BAA1", "ABB1", "ZZZ1", "AAA9", "CAB", "ZZAB"]);
    }

    #[test]
    fn with_nothing_picked_the_welcome_topic_shows() {
        let mut b = book();
        b.topics.push(Topic {
            key: WELCOME.into(),
            title: "*Welcome".into(),
            text: "Please make your selection.".into(),
            picture: "TFMetThe".into(),
            ..Topic::default()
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
        assert_eq!(rows[0].words.trim(), "Getting Started");
        assert_eq!(rows[0].topic, None);
        // A search finds the race by its name.
        let found = book.find("the Psilon");
        assert!(found.iter().any(|&i| book.topics[i].key == "4PSI"));
        let welcome = &book.topics[book.welcome().unwrap()];
        assert_eq!(welcome.title, "*Welcome");
        assert_eq!(welcome.picture, "TFMetThe");
        assert!(welcome.text.contains("Please make your selection."));
        // The index leaves out the jokes, whose titles start with "*".
        let index = book.index();
        assert!(index.len() > 100 && index.len() < book.topics.len());
        assert!(!index.iter().any(|&i| book.topics[i].title.starts_with('*')));
    }

    /// The lists of the original's own screen (QA, 2027-01-01).
    #[test]
    fn a_search_of_the_install_lists_as_the_original_does() {
        let Some(Ok(install)) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let book = Book::from_strings(&install.strings("English").unwrap());
        let design = [
            "Ship Design Overview",
            "Direct Fire Weapons",
            "Missiles",
            "Fighters",
            "Engines",
            "Ship Defenses",
            "Ship Specials",
        ];
        let ship = [
            "Space Combat Staging",
            "Ship Design Overview",
            "Overarching Rules of Space Combat",
            "Direct Fire Weapons",
            "Commanding Your Space Forces",
            "Missiles",
            "Fighters",
            "Engines",
            "Ship Defenses",
            "Military",
            "Ship Specials",
        ];
        let klackon = [
            "Insectoid Backstory",
            "Klackon",
            "Tachidi",
            "Insectoid Overview",
        ];
        let lists: [(&str, &[&str]); 8] = [
            ("ship", &ship),
            ("fleet", &["System Survey, Fleets", "Military"]),
            ("FLEET", &["System Survey, Fleets", "Military"]),
            ("klackon", &klackon),
            ("ship design", &design),
            ("antaran", &["Victory Conditions", "Antaran Expeditions"]),
            ("fle", &[]),
            ("xyzzy", &[]),
        ];
        for (words, titles) in lists {
            let found = book.find(words);
            // A race's title goes on with how to say it.
            let found: Vec<_> = found
                .iter()
                .map(|&i| book.topics[i].title.split('[').next().unwrap().trim())
                .collect();
            assert_eq!(found, titles, "{words}");
        }
    }
}
