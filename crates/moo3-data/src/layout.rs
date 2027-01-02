//! Reader for the screen layouts (`.dat`) in `GameData/Common/DataTags.mob`.
//!
//! Each file holds one or more named layouts ("buffers"). A layout is a flat
//! list of nodes written by the game's UI editor; the nodes point at each
//! other by the ids they had in the editor's memory. The format was read out
//! of the original executable (file loader `0x6f3370`, buffer reader
//! `0x6ee3a0`, class factories `0x5d31f0` and `0x6073f0`, one read method
//! per class at vtable slot 3); `docs/reverse-engineering/ui-layouts.md`
//! has the details.
//!
//! * A file is a list of records: an 8-byte type tag (always `Buffer`), a
//!   `u16` of flags, the layout's name (a `u32` length, then byte pairs whose
//!   XOR is the character) and the layout's bytes (a `u32` length, then the
//!   bytes).
//! * A layout is a list of nodes: a `u32` id, an 8-byte class tag, an 8-byte
//!   name tag, then the class's fields.
//! * Numbers are big-endian; tags are 8 bytes stored in reverse order;
//!   byte strings are a `u32` length and the bytes; wide strings are a `u32`
//!   length in bytes and UTF-16LE text.
//!
//! There are three kinds of node. *Rects* are the boxes of a screen: they
//! sit in a tree (first child, parent, siblings), have a position relative
//! to their parent and a size. *Hooks* hang off a rect in a chain and give
//! it its look and behaviour: a picture, a text, a button. *Nodes* are rect
//! bases with no size of their own.
//!
//! A few nodes in the shipped files were saved before the last field or two
//! of their class existed. Where the next node would otherwise not start
//! with a known class, the reader drops those trailing fields.

use std::fmt;
use std::io::{Read, Seek};
use std::path::Path;

use crate::error::{DataError, Result};
use crate::mob::MobArchive;

/// An 8-byte tag, as the game spells it (the file stores it reversed).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Tag(pub [u8; 8]);

impl Tag {
    /// The tag's text without its NUL or space padding.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0)
            .trim_matches(|c| c == '\0' || c == ' ')
            .to_owned()
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.text())
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

/// What a node is: see the module notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rect,
    Node,
    Hook,
}

/// One stored field.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    U8(u8),
    U16(u16),
    /// Ids, counts and `f32` bit patterns alike.
    U32(u32),
    Tag(Tag),
    Str(String),
    WStr(String),
    Tags(Vec<Tag>),
    Strs(Vec<String>),
    NumStrs(Vec<(u16, String)>),
}

impl Value {
    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Value::U32(v) => Some(*v),
            _ => None,
        }
    }

    /// The field as an `f32` (positions, sizes and scales are stored so).
    pub fn as_f32(&self) -> Option<f32> {
        self.as_u32().map(f32::from_bits)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) | Value::WStr(s) => Some(s),
            _ => None,
        }
    }
}

/// The class table: tag, kind and field codes (`b` u8, `h` u16, `i` u32,
/// `t` tag, `s` string, `w` wide string, `T` tag list, `S` string list,
/// `N` list of numbered strings), each class's fields after its bases'.
const CLASSES: &[(&str, Kind, &str)] = &[
    ("    CONT", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("  BUTTON", Kind::Hook, "iiibti"),         // tBasicButton
    ("  DDMENU", Kind::Hook, "iiibStssT"),      // tDropDownMenu
    ("  SRLINE", Kind::Hook, "iiihiiiiiib"),    // tComponentContentSRLine
    ("  SRTEXT", Kind::Hook, "iiiwtihhbibb"),   // tSRTextDisplay
    (" ANIMBMP", Kind::Hook, "iiisbibiii"),     // tAnimatedBitmapDisplay
    (" AUTOPOS", Kind::Hook, "iiibiiiihh"),     // tUINodeRectAutoPosition
    (" BMPDISP", Kind::Hook, "iiiSb"),          // tBitmapDisplay
    (" EUIBASE", Kind::Node, "iiiiiiiiiiihhh"), // tEditableUIBase
    (" FTSTEXT", Kind::Rect, "iiiiiiiiiiihhhiiiiiihishb"), // tFreeTypeSlabText
    (" KEYHITC", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    (" LINETXT", Kind::Rect, "iiiiiiiiiiihhhiiiiiihishb"), // tLineArtText
    (" SRFRECT", Kind::Hook, "iiih"),           // tContentFillRect
    (" SVSVYMD", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    (" SVTACMD", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("ACCORBTN", Kind::Hook, "iiibStbssiS"),    // tAccordionPanelButton
    ("ACCORSFX", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("ACDNCHCE", Kind::Hook, "iiibS"),          // tAccordionListChoice
    ("ACDNLBTN", Kind::Hook, "iiibS"),          // tAccordionListControlButton
    ("ACDNLIST", Kind::Hook, "iiitibisssi"),    // tAccordionListButton
    ("ANIMEXPN", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("ANIMRPOS", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("ANIMRSZE", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("APERTBTN", Kind::Hook, "iiibtissssis"),   // tAperturePanelButton
    ("APTURATO", Kind::Hook, "iiibStsssi"),     // tApertureEffectCallBackButtonAuto
    ("AUTOSCRL", Kind::Hook, "iiibiiiiii"),     // tUINodeRectAutoScroll
    ("AUTOSIZE", Kind::Hook, "iiibiihh"),       // tUINodeRectAutoSize
    ("AUTOSTCK", Kind::Hook, "iiibibhh"),       // reader 0x5de8c0
    ("BEVELBDR", Kind::Hook, "iiihhhhbb"),      // tBevelBorder
    ("BINFODSP", Kind::Hook, "iiisiib"),        // reader 0x5e2380
    ("BKNDTILE", Kind::Hook, "iiis"),           // tBackgroundTileDisplay
    ("BNKMMDSP", Kind::Hook, "iii"),            // reader 0x616860
    ("BRDRTILE", Kind::Hook, "iiiSs"),          // tBorderTileDisplay
    ("CALBKATO", Kind::Hook, "iiibSt"),         // tCallBackButtonAuto
    ("CALBKI32", Kind::Hook, "iiibSti"),        // tCallBackButtonInt32
    ("CALLFUNC", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("CAUTOPOS", Kind::Hook, "iiihiiii"),       // tUINodeRectCornerAutoPosition
    ("CFBUTTON", Kind::Hook, "iiibtihhh"),      // tColorFillBasicButton
    ("CHATDISP", Kind::Hook, "iiiwtihhbibb"),   // tSRTextChatDisplay
    ("CHECKBOX", Kind::Hook, "iiibbbbssthbt"),  // tSimpleCheckbox
    ("CLSAPERT", Kind::Hook, "iiibtis"),        // tCloseApertureButton
    ("CNSRLINE", Kind::Hook, "iiihbiiibb"),     // tContentSRLine
    ("CNSRRECT", Kind::Hook, "iiihiibb"),       // tContentSRRect
    ("CNSTRNBD", Kind::Hook, "iiiiiiib"),       // tConstrainToBounds
    ("CONLINES", Kind::Hook, "iiib"),           // reader 0x5e2ea0
    ("DBLAPERT", Kind::Hook, "iiibtissssissss"), // tDoubleAperturePanelButton
    ("DDCHOICE", Kind::Hook, "iiibS"),          // tDropDownChoice
    ("DDMENUTX", Kind::Hook, "iiibStssT"),      // tDropDownMenuText
    ("DDMNHOOK", Kind::Hook, "iii"),            // tDropDownMenuHook
    ("DRAGDROP", Kind::Hook, "iiibti"),         // tUINodeRectDroppableDrag
    ("DTADJBTN", Kind::Hook, "iiibtissi"),      // tDataTagValueAdjustButton
    ("DTMNUCHC", Kind::Hook, "iiibtiss"),       // tDataTagMenuChoice
    ("EUINDRAG", Kind::Hook, "iiib"),           // tUINodeRectDrag
    ("EUINDROP", Kind::Hook, "iiibi"),          // reader 0x5de280
    ("EUINLIST", Kind::Hook, "iiibbb"),         // tUINodeRectList
    ("EUINRECT", Kind::Rect, "iiiiiiiiiiihhhiiiiiihi"), // reader 0x5d76f0
    ("EUINRRSZ", Kind::Hook, "iiib"),           // tUINodeRectResize
    ("EUINSLCT", Kind::Hook, "iiib"),           // tUINodeRectSelector
    ("EUIPANEL", Kind::Rect, "iiiiiiiiiiihhhiiiiiihi"), // tUIEditPanel
    ("FADERECT", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("FPMNUCHC", Kind::Hook, "iiibtishhh"),     // tFunctionPtrMenuChoice
    ("GFBUTTON", Kind::Hook, "iiibtis"),        // tGraphicalBasicButton
    ("GRASTHMB", Kind::Hook, "iiitb"),          // tGraphicScrollThumb
    ("GRIDLINE", Kind::Hook, "iii"),            // tUIToolGridLines
    ("GRPHDISP", Kind::Hook, "iiiiiiihhhbbb"),  // reader 0x604e30
    ("GRPHICBB", Kind::Hook, "iiibS"),          // tDropDownMenuBase
    ("HYPRLINK", Kind::Hook, "iii"),            // tHyperlinkHandler
    ("LISTITEM", Kind::Hook, "iiibt"),          // tUINodeListItem
    ("LISTSLCT", Kind::Hook, "iiisb"),          // tUINodeRectListSelector
    ("LISTVIEW", Kind::Hook, "iiibit"),         // tUINodeRectListView
    ("LSACRBTN", Kind::Hook, "iiibStsii"),      // tLesserAccordionPanelButton
    ("LTXTEDIT", Kind::Hook, "iiib"),           // tEditLineArtText
    ("MENUCHCE", Kind::Hook, "iiibtis"),        // tMenuChoiceBase
    ("MOTXTHOK", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("MOUSEHDL", Kind::Hook, "iiiti"),          // tMouseButtonHandler
    ("MSNDPLYR", Kind::Hook, "iiisiibtb"),      // reader 0x5ee0e0
    ("NODEDATA", Kind::Hook, "iiiiiii"),        // tUINodeRectData
    ("OLDMVDSP", Kind::Hook, "iiisb"),          // tMovieDisplay
    ("PMNUHOOK", Kind::Hook, "iiibb"),          // tPopupMenuHook
    ("PUIGDISP", Kind::Hook, "iiissss"),        // reader 0x60c480
    ("QSMDISPL", Kind::Hook, "iiisiiiiiiiiiiiib"), // reader 0x60ef70
    ("RBTNHOOK", Kind::Hook, "iiibbsst"),       // tRadioButtonHook
    ("RMONMDWN", Kind::Hook, "iii"),            // tRemoveOnMouseDownHook
    ("RTCLKITM", Kind::Hook, "iiis"),           // tRightClickItemHook
    ("RTMBHDLR", Kind::Hook, "iiiti"),          // reader 0x5d8dc0
    ("SCNADJST", Kind::Hook, "iiibib"),         // tUINodeRectSceneAdjuster
    ("SCRLTHMB", Kind::Hook, "iiibt"),          // tScrollThumb
    ("SCRRHOOK", Kind::Hook, "iiibt"),          // tScrollRegionHook
    ("SDGIMBLE", Kind::Hook, "iiibiii"),        // reader 0x5e0e10
    ("SDPANNER", Kind::Hook, "iiibSbb"),        // tStarDisplayPanner
    ("SDYNHOOK", Kind::Hook, "iiibtbtiiii"),    // tDynamicScrollHook
    ("SDYNTHMB", Kind::Hook, "iiibtb"),         // tDynamicScrollThumb
    ("SLDRTHMB", Kind::Hook, "iiiiiss"),        // tSliderThumb
    ("SLIDRBAR", Kind::Hook, "iiibhbNs"),       // tSliderBar
    ("SMPLDRAG", Kind::Hook, "iiii"),           // tSimpleDragUINodeRect
    ("SMRBHOOK", Kind::Hook, "iiitbbs"),        // tSmartRadioButtonHook
    ("SMRTAPTR", Kind::Hook, "iiibStssssii"),   // tSmartApertureButtonAuto
    ("SMSTTILE", Kind::Hook, "iiisiii"),        // tSmartStretchTile
    ("SMVALBTN", Kind::Hook, "iiibStibb"),      // reader 0x5d8a80
    ("SNAPSHOT", Kind::Hook, "iii"),            // tUINodeRectBasicButton
    ("SNDPLAYR", Kind::Hook, "iiisiib"),        // tSoundFilePlayer
    ("SPCBKI32", Kind::Hook, "iiibStiii"),      // tSpinnerCallBackButtonInt32
    ("SRDTTEXT", Kind::Hook, "iiiwtihhbibbsbb"), // tSRTextDataTagDisplay
    ("SRMOVRTX", Kind::Hook, "iiiwt"),          // tSRTextMouseOver
    ("SRTEDCSR", Kind::Hook, "iiih"),           // tSRTextEditCursor
    ("SRTEXTTM", Kind::Hook, "iiiwtihhbibbwi"), // tSRTextDisplayTimed
    ("SRTXTEDT", Kind::Hook, "iiiwtihhbibbstihhbhi"), // tSRTextEditField
    ("SRTXTUID", Kind::Hook, "iiiwtihhbibb"),   // tSRTextUIDisplay
    ("STRDSPLY", Kind::Hook, "iiiss"),          // tStarDisplay
    ("STRTARGT", Kind::Hook, "iii"),            // tStarTargetingSystem
    ("TGGLRECT", Kind::Hook, "iiibt"),          // tToggleRect
    ("TGLRLSTH", Kind::Hook, "iii"),            // tToggleRectListHook
    ("THMBINDC", Kind::Hook, "iiibtt"),         // tThumbIndicator
    ("THMBPAGE", Kind::Hook, "iiibt"),          // tThumbPage
    ("THUMBBSE", Kind::Hook, "iiibt"),          // reader 0x5dc1c0
    ("TMADJBTN", Kind::Hook, "iiibStbb"),       // tThumbAdjustButton
    ("TREEVIEW", Kind::Hook, "iiibit"),         // tUINodeRectTreeView
    ("TRISTILE", Kind::Hook, "iiisiii"),        // tTripleSmartStretchTile
    ("UIBDTDSP", Kind::Hook, "iii"),            // tBasicDataTagLineArtDisplay
    ("UIBTNCBF", Kind::Hook, "iii"),            // tUIGenericEditButton
    ("UISLDRBR", Kind::Hook, "iiihsbii"),       // tUISliderBar
    ("UISLDRTM", Kind::Hook, "iiibtt"),         // tUISliderBarThumb
    ("VALUEBTN", Kind::Hook, "iiibbbbsst"),     // reader 0x5e7dd0
    ("VLSPNBTN", Kind::Hook, "iiibSi"),         // tValueSpinnerButton
    ("VLSPNHOK", Kind::Hook, "iiiiit"),         // tValueSpinnerHook
    ("VOXLDISP", Kind::Hook, "iiissiiiiiiiiiiib"), // tVoxelDisplay
];

/// Fields every rect and node starts with: five links, then its
/// transform (scale x, y, z and position x, y, z as `f32`, three `u16`).
const LINKS: usize = 5;
const SCALE: usize = 5;
const POSITION: usize = 8;
/// A rect's own fields follow the 14 shared ones; its width and height are
/// the fourth and fifth.
const RECT_SIZE: usize = 17;
/// A rect's flags (`+0xb0` in the game), and the one that cuts what is
/// drawn in the rect at its edges ("Clipping" in the game's UI editor,
/// `0x6ef940`; `0x6efba0`).
const RECT_FLAGS: usize = 20;
const CLIPS: u16 = 0x10;

fn class(tag: &Tag) -> Option<(Kind, &'static str)> {
    let text = std::str::from_utf8(&tag.0).ok()?;
    CLASSES
        .iter()
        .find(|(t, _, _)| *t == text)
        .map(|(_, k, f)| (*k, *f))
}

/// One node of a layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: u32,
    pub class: Tag,
    pub name: Tag,
    pub kind: Kind,
    pub values: Vec<Value>,
}

/// How a rect sits in the layout's tree; 0 means none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Links {
    pub first_child: u32,
    pub parent: u32,
    pub previous: u32,
    pub next: u32,
    /// The first of the rect's hooks.
    pub first_hook: u32,
}

impl Node {
    fn f32s<const N: usize>(&self, from: usize) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for (k, v) in out.iter_mut().enumerate() {
            *v = self.values.get(from + k)?.as_f32()?;
        }
        Some(out)
    }

    fn u32_at(&self, at: usize) -> Option<u32> {
        self.values.get(at)?.as_u32()
    }

    /// A rect's or node's place in the tree.
    pub fn links(&self) -> Option<Links> {
        if self.kind == Kind::Hook {
            return None;
        }
        Some(Links {
            first_child: self.u32_at(0)?,
            parent: self.u32_at(1)?,
            previous: self.u32_at(2)?,
            next: self.u32_at(3)?,
            first_hook: self.u32_at(LINKS - 1)?,
        })
    }

    /// A rect's or node's position, relative to its parent's corner.
    pub fn position(&self) -> Option<[f32; 2]> {
        if self.kind == Kind::Hook {
            return None;
        }
        self.f32s::<2>(POSITION)
    }

    pub fn scale(&self) -> Option<[f32; 2]> {
        if self.kind == Kind::Hook {
            return None;
        }
        self.f32s::<2>(SCALE)
    }

    /// A rect's width and height.
    pub fn size(&self) -> Option<[f32; 2]> {
        if self.kind != Kind::Rect {
            return None;
        }
        self.f32s::<2>(RECT_SIZE)
    }

    /// Whether a rect cuts what is drawn in it at its edges.
    pub fn clips(&self) -> bool {
        let flags = self.values.get(RECT_FLAGS);
        self.kind == Kind::Rect && matches!(flags, Some(Value::U16(f)) if f & CLIPS != 0)
    }

    /// A hook's rect, and the hooks before and after it in the rect's chain.
    pub fn hook_links(&self) -> Option<(u32, u32, u32)> {
        if self.kind != Kind::Hook {
            return None;
        }
        Some((self.u32_at(0)?, self.u32_at(1)?, self.u32_at(2)?))
    }

    /// The first text field, such as a tile's picture name or a text
    /// display's words.
    pub fn first_text(&self) -> Option<&str> {
        self.values.iter().find_map(Value::as_str)
    }
}

/// One named layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub name: String,
    pub flags: u16,
    pub nodes: Vec<Node>,
}

impl Layout {
    pub fn node(&self, id: u32) -> Option<&Node> {
        if id == 0 {
            return None;
        }
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The rects with no parent in this layout.
    pub fn roots(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(move |n| {
            n.kind == Kind::Rect && n.links().is_some_and(|l| self.node(l.parent).is_none())
        })
    }

    /// A rect's children, in order.
    pub fn children(&self, rect: &Node) -> Vec<&Node> {
        let mut out = Vec::new();
        let mut at = rect.links().map_or(0, |l| l.first_child);
        while let Some(n) = self.node(at) {
            if out.iter().any(|o: &&Node| o.id == n.id) {
                break;
            }
            out.push(n);
            at = n.links().map_or(0, |l| l.next);
        }
        out
    }

    /// Puts a copy of the rect `from`, with its hooks but not its
    /// children, into the rect `into` as its last child, named `name`, at
    /// `at` there and of `size`: for a part the game's layouts do not have.
    /// The copy's id, or `None` when either rect is missing.
    pub fn copy_rect(
        &mut self,
        from: u32,
        into: u32,
        name: Tag,
        at: [f32; 2],
        size: [f32; 2],
    ) -> Option<u32> {
        let part = self.part(from)?;
        self.put_part(part, into, name, at, size)
    }

    /// Moves the rect `id` to `at` in the one it is in.
    pub fn place(&mut self, id: u32, at: [f32; 2]) {
        let is = |n: &&mut Node| n.id == id && n.kind == Kind::Rect;
        if let Some(rect) = self.nodes.iter_mut().find(is) {
            let slots = rect.values.iter_mut().skip(POSITION);
            slots
                .zip(at)
                .for_each(|(v, x)| *v = Value::U32(x.to_bits()));
        }
    }

    /// [`Self::copy_rect`] of a rect of another layout, `other`.
    pub fn copy_rect_of(
        &mut self,
        other: &Layout,
        from: u32,
        into: u32,
        name: Tag,
        at: [f32; 2],
        size: [f32; 2],
    ) -> Option<u32> {
        self.put_part(other.part(from)?, into, name, at, size)
    }

    /// The rect `id` and its hooks.
    fn part(&self, id: u32) -> Option<(Node, Vec<Node>)> {
        let rect = self.node(id).filter(|n| n.kind == Kind::Rect)?;
        let hooks = self.hooks(rect).into_iter().cloned().collect();
        Some((rect.clone(), hooks))
    }

    fn put_part(
        &mut self,
        (rect, hooks): (Node, Vec<Node>),
        into: u32,
        name: Tag,
        at: [f32; 2],
        size: [f32; 2],
    ) -> Option<u32> {
        let last = self.children(self.node(into)?).last().map(|n| n.id);
        let id = self.nodes.iter().map(|n| n.id).max()?.checked_add(1)?;
        let count = u32::try_from(hooks.len()).ok()?;
        id.checked_add(count)?;
        let set = |n: &mut Node, k: usize, v: u32| {
            if let Some(slot) = n.values.get_mut(k) {
                *slot = Value::U32(v);
            }
        };
        let mut copies = Vec::new();
        for (k, mut h) in (0..count).zip(hooks) {
            let own = id + 1 + k;
            h.id = own;
            set(&mut h, 0, id);
            set(&mut h, 1, if k == 0 { 0 } else { own - 1 });
            set(&mut h, 2, if k + 1 == count { 0 } else { own + 1 });
            copies.push(h);
        }
        let mut copy = rect;
        copy.id = id;
        copy.name = name;
        let first_hook = if count == 0 { 0 } else { id + 1 };
        let links = [0, into, last.unwrap_or(0), 0, first_hook];
        for (k, v) in links.into_iter().enumerate() {
            set(&mut copy, k, v);
        }
        for k in 0..2 {
            set(&mut copy, POSITION + k, at[k].to_bits());
            set(&mut copy, RECT_SIZE + k, size[k].to_bits());
        }
        let (tied, link) = match last {
            Some(l) => (l, 3),
            None => (into, 0),
        };
        let n = self.nodes.iter_mut().find(|n| n.id == tied)?;
        set(n, link, id);
        self.nodes.push(copy);
        self.nodes.extend(copies);
        Some(id)
    }

    /// A rect's hooks, in order.
    pub fn hooks(&self, rect: &Node) -> Vec<&Node> {
        let mut out = Vec::new();
        let mut at = rect.links().map_or(0, |l| l.first_hook);
        while let Some(n) = self.node(at) {
            if out.iter().any(|o: &&Node| o.id == n.id) {
                break;
            }
            out.push(n);
            at = n.hook_links().map_or(0, |(_, _, next)| next);
        }
        out
    }
}

/// Every layout of one `.dat` file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutFile {
    pub layouts: Vec<Layout>,
    /// Layouts that could not be read, with the reason. The shipped files
    /// have a few in `Test/test.dat` only.
    pub errors: Vec<String>,
}

struct Cursor<'a> {
    d: &'a [u8],
    at: usize,
    file: &'a str,
}

impl<'a> Cursor<'a> {
    fn err(&self, message: impl Into<String>) -> DataError {
        DataError::Binary {
            file: self.file.to_owned(),
            offset: self.at,
            message: message.into(),
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.d.len());
        let Some(end) = end else {
            return Err(self.err("runs past the end"));
        };
        let s = &self.d[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn tag(&mut self) -> Result<Tag> {
        let b = self.take(8)?;
        let mut t = [0; 8];
        for (k, v) in t.iter_mut().enumerate() {
            *v = b[7 - k];
        }
        Ok(Tag(t))
    }

    fn len(&mut self) -> Result<usize> {
        let n = self.u32()? as usize;
        if n > self.d.len() - self.at {
            return Err(self.err("length runs past the end"));
        }
        Ok(n)
    }

    fn str(&mut self) -> Result<String> {
        let n = self.len()?;
        Ok(self.take(n)?.iter().map(|&b| char::from(b)).collect())
    }

    fn wstr(&mut self) -> Result<String> {
        let n = self.len()?;
        let units: Vec<u16> = self
            .take(n)?
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&units))
    }

    fn value(&mut self, code: char) -> Result<Value> {
        Ok(match code {
            'b' => Value::U8(self.u8()?),
            'h' => Value::U16(self.u16()?),
            'i' => Value::U32(self.u32()?),
            't' => Value::Tag(self.tag()?),
            's' => Value::Str(self.str()?),
            'w' => Value::WStr(self.wstr()?),
            'T' => {
                let n = self.len()?;
                Value::Tags((0..n).map(|_| self.tag()).collect::<Result<_>>()?)
            }
            'S' => {
                let n = self.len()?;
                Value::Strs((0..n).map(|_| self.str()).collect::<Result<_>>()?)
            }
            'N' => {
                let n = self.len()?;
                let mut out = Vec::new();
                for _ in 0..n {
                    let v = self.u16()?;
                    out.push((v, self.str()?));
                }
                Value::NumStrs(out)
            }
            _ => return Err(self.err(format!("bad field code {code}"))),
        })
    }

    /// Does a known node start here (or the layout end)?
    fn node_starts(&self, at: usize) -> bool {
        if at == self.d.len() {
            return true;
        }
        let Some(b) = self.d.get(at + 4..at + 12) else {
            return false;
        };
        let mut t = [0; 8];
        for (k, v) in t.iter_mut().enumerate() {
            *v = b[7 - k];
        }
        class(&Tag(t)).is_some()
    }
}

fn read_layout(file: &str, d: &[u8]) -> Result<Vec<Node>> {
    let mut c = Cursor { d, at: 0, file };
    let mut nodes = Vec::new();
    while c.at < d.len() {
        let id = c.u32()?;
        let class_tag = c.tag()?;
        let name = c.tag()?;
        let Some((kind, codes)) = class(&class_tag) else {
            return Err(c.err(format!("unknown node class {class_tag}")));
        };
        let mut values = Vec::new();
        let mut ends = Vec::new();
        for code in codes.chars() {
            values.push(c.value(code)?);
            ends.push(c.at);
        }
        if !c.node_starts(c.at) {
            // Saved before the class's last fields existed: drop them.
            let fits = (1..=3)
                .find(|&drop| ends.len() > drop && c.node_starts(ends[ends.len() - 1 - drop]));
            let Some(drop) = fits else {
                return Err(c.err(format!("no node follows this {class_tag}")));
            };
            c.at = ends[ends.len() - 1 - drop];
            values.truncate(values.len() - drop);
        }
        nodes.push(Node {
            id,
            class: class_tag,
            name,
            kind,
            values,
        });
    }
    Ok(nodes)
}

impl LayoutFile {
    pub fn parse(file: &str, d: &[u8]) -> Result<LayoutFile> {
        let mut c = Cursor { d, at: 0, file };
        let mut out = LayoutFile::default();
        while c.at < d.len() {
            let kind = c.tag()?;
            let flags = c.u16()?;
            let n = c.len()?;
            let raw = c.take(n)?;
            let name: String = raw
                .chunks_exact(2)
                .map(|p| char::from(p[0] ^ p[1]))
                .collect();
            let n = c.len()?;
            let body = c.take(n)?;
            if kind.text() != "Buffer" {
                return Err(c.err(format!("unknown record {kind}")));
            }
            match read_layout(file, body) {
                Ok(nodes) => out.layouts.push(Layout { name, flags, nodes }),
                Err(e) => out.errors.push(format!("{name}: {e}")),
            }
        }
        Ok(out)
    }
}

/// Every `.dat` file of a `DataTags.mob`, by path inside the archive.
pub fn read_all<R: Read + Seek>(mob: &mut MobArchive<R>) -> Result<Vec<(String, LayoutFile)>> {
    let names: Vec<String> = mob
        .files()
        .filter(|e| e.name.to_ascii_lowercase().ends_with(".dat"))
        .map(|e| e.name.clone())
        .collect();
    let mut out = Vec::new();
    for name in names {
        let bytes = mob.read(&name)?;
        let file = LayoutFile::parse(&name, &bytes)?;
        out.push((name, file));
    }
    Ok(out)
}

/// Reads every layout file of the archive at `path`.
pub fn from_mob_file(path: impl AsRef<Path>) -> Result<Vec<(String, LayoutFile)>> {
    read_all(&mut MobArchive::open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(s: &str) -> Vec<u8> {
        let mut b = [b' '; 8];
        b[8 - s.len()..].copy_from_slice(s.as_bytes());
        b.iter().rev().copied().collect()
    }

    fn f(v: f32) -> [u8; 4] {
        v.to_bits().to_be_bytes()
    }

    /// A rect with the given links, position and size.
    fn rect(id: u32, name: &str, links: [u32; 5], pos: [f32; 2], size: [f32; 2]) -> Vec<u8> {
        let mut b = id.to_be_bytes().to_vec();
        b.extend(tag("EUINRECT"));
        b.extend(tag(name));
        for l in links {
            b.extend(l.to_be_bytes());
        }
        for v in [1.0, 1.0, 1.0, pos[0], pos[1], 0.0] {
            b.extend(f(v));
        }
        b.extend([0; 6]);
        for v in [0.0, 0.0, 0.0, size[0], size[1], 0.0] {
            b.extend(f(v));
        }
        b.extend([0; 2 + 4]);
        b
    }

    /// A stretched picture hook.
    fn tile(id: u32, owner: u32, picture: &str, full: bool) -> Vec<u8> {
        let mut b = id.to_be_bytes().to_vec();
        b.extend(tag("SMSTTILE"));
        b.extend([0; 8]);
        for v in [owner, 0, 0, picture.len() as u32] {
            b.extend(v.to_be_bytes());
        }
        b.extend(picture.as_bytes());
        b.extend([0, 0, 0, 1]);
        b.extend(f(2.0));
        if full {
            b.extend(f(3.0));
        }
        b
    }

    fn file(name: &str, body: &[u8]) -> Vec<u8> {
        let mut b = tag("Buffer");
        b.extend(9u16.to_be_bytes());
        b.extend(((name.len() * 2) as u32).to_be_bytes());
        for ch in name.bytes() {
            b.extend([0x5a, ch ^ 0x5a]);
        }
        b.extend((body.len() as u32).to_be_bytes());
        b.extend(body);
        b
    }

    #[test]
    fn reads_a_rect_tree_and_its_hooks() {
        let mut body = rect(10, "Outer", [20, 0, 0, 0, 30], [5.0, 6.0], [100.0, 50.0]);
        body.extend(tile(30, 10, "pic_frame", true));
        body.extend(rect(
            20,
            "Inner",
            [0, 10, 0, 0, 0],
            [2.0, 3.0],
            [40.0, 20.0],
        ));
        let lf =
            LayoutFile::parse("t.dat", &file("Panel", &body)).unwrap_or_else(|e| panic!("{e}"));
        assert!(lf.errors.is_empty());
        let l = &lf.layouts[0];
        assert_eq!((l.name.as_str(), l.flags, l.nodes.len()), ("Panel", 9, 3));
        let roots: Vec<_> = l.roots().collect();
        assert_eq!(roots.len(), 1);
        let outer = roots[0];
        assert_eq!(outer.name.text(), "Outer");
        assert_eq!(outer.position(), Some([5.0, 6.0]));
        assert_eq!(outer.size(), Some([100.0, 50.0]));
        let kids = l.children(outer);
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0].size(), Some([40.0, 20.0]));
        let hooks = l.hooks(outer);
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].class.text(), "SMSTTILE");
        assert_eq!(hooks[0].first_text(), Some("pic_frame"));
        assert_eq!(hooks[0].hook_links(), Some((10, 0, 0)));
    }

    #[test]
    fn drops_fields_an_older_node_lacks() {
        let mut body = tile(30, 10, "pic", false);
        body.extend(rect(10, "R", [0, 0, 0, 0, 30], [0.0, 0.0], [1.0, 1.0]));
        let lf = LayoutFile::parse("t.dat", &file("Old", &body)).unwrap_or_else(|e| panic!("{e}"));
        let l = &lf.layouts[0];
        assert_eq!(l.nodes.len(), 2);
        assert_eq!(l.nodes[0].values.len(), 6);
        assert_eq!(l.nodes[1].size(), Some([1.0, 1.0]));
    }

    #[test]
    fn reports_a_layout_it_cannot_read() {
        let mut body = rect(10, "R", [0; 5], [0.0, 0.0], [1.0, 1.0]);
        body.extend([1, 2, 3, 4]);
        body.extend(tag("NOSUCHXX"));
        body.extend([0; 8]);
        let mut bytes = file("Bad", &body);
        bytes.extend(file("Good", &rect(1, "R", [0; 5], [0.0, 0.0], [1.0, 1.0])));
        let lf = LayoutFile::parse("t.dat", &bytes).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(lf.layouts.len(), 1);
        assert_eq!(lf.layouts[0].name, "Good");
        assert_eq!(lf.errors.len(), 1);
    }
}
