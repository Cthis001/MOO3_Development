//! Writes pictures from the install as PNG files, to look at a button's
//! frames or a panel's tile beside the original's screenshots.
//!
//! `cargo run --release -p moo3-client --example pic_dump -- OUT_DIR NAME...`
//! (needs the install: `MOO3_INSTALL_DIR`).

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("usage: pic_dump OUT_DIR NAME...")?;
    let install = moo3_data::install::Install::from_env()
        .ok_or("set MOO3_INSTALL_DIR")?
        .map_err(|e| e.to_string())?;
    let mut assets = moo3_client::Assets::open(&install)?;
    for name in args {
        let Some(p) = assets.picture_named(&name) else {
            eprintln!("{name}: not found");
            continue;
        };
        let file = std::fs::File::create(format!("{out}/{name}.png")).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), p.width, p.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&p.rgba).map_err(|e| e.to_string())?;
        println!("{name}: {}x{}", p.width, p.height);
    }
    Ok(())
}
