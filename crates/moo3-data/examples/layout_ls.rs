//! Prints the layouts of a `DataTags.mob` as rect trees.
//!
//! Usage: `cargo run -p moo3-data --example layout_ls -- PATH/DataTags.mob [FILE-FILTER]`
//! (with `LAYOUT_VALUES` set, every hook's values are printed too)

use std::process::ExitCode;

use moo3_data::layout::{Layout, Node};

fn show(layout: &Layout, rect: &Node, depth: usize) {
    let pos = rect.position().unwrap_or_default();
    let size = rect.size().unwrap_or_default();
    let hooks: Vec<String> = layout
        .hooks(rect)
        .iter()
        .map(|h| match h.first_text() {
            _ if std::env::var_os("LAYOUT_VALUES").is_some() => {
                format!("{}{:?}", h.class, h.values)
            }
            Some(t) if !t.is_empty() => format!("{}({t})", h.class),
            _ => h.class.text(),
        })
        .collect();
    println!(
        "{:indent$}{} {} at {:?} size {:?} {}",
        "",
        rect.class,
        rect.name,
        pos,
        size,
        hooks.join(" "),
        indent = depth * 2
    );
    for child in layout.children(rect) {
        show(layout, child, depth + 1);
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: layout_ls DataTags.mob [FILE-FILTER]");
        return ExitCode::from(2);
    };
    let filter = args.next().unwrap_or_default().to_ascii_lowercase();
    let files = match moo3_data::layout::from_mob_file(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (name, file) in files {
        if !name.to_ascii_lowercase().contains(&filter) {
            continue;
        }
        println!("== {name}");
        for e in &file.errors {
            println!("  unreadable: {e}");
        }
        for layout in &file.layouts {
            println!("-- {} ({} nodes)", layout.name, layout.nodes.len());
            for root in layout.roots() {
                show(layout, root, 1);
            }
        }
    }
    ExitCode::SUCCESS
}
