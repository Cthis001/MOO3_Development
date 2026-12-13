//! The game's window.
//!
//! Usage: `moo3-client [--seed N] [--stars N] [--galaxy KEY] [--install DIR] [--play] [--turns N] [--layout NAME] [--screenshot FILE]`
//!
//! Shows the galaxy map of a new game: stars, star lanes, the empires'
//! systems (a ring in their colour) and task forces. Drag to pan, scroll
//! to zoom, Home to see the whole galaxy, Enter or Space to end the turn.
//! `--galaxy` takes one of the original's galaxy shapes and its rules,
//! from `--install` or `MOO3_INSTALL_DIR`. With `--play` you hold the
//! first empire (no screens to give orders yet); otherwise every empire
//! is the computer's and you watch. `--turns` plays that many turns
//! first; `--layout` draws one of the original's screen layouts (by its
//! name, as `moo3-data`'s `layout_ls` example lists them) over the map;
//! `--screenshot` draws the whole galaxy to a BMP file and exits
//! without opening a window.

mod render;

use std::process::ExitCode;
use std::sync::Arc;

use moo3_client::{Assets, Camera, Image, Placed, Scene, Session};
use moo3_data::rules::galaxy::GalaxyMenu;
use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const USAGE: &str =
    "usage: moo3-client [--seed N] [--stars N] [--galaxy KEY] [--install DIR] [--play] [--turns N] [--layout NAME] [--screenshot FILE]";

struct Args {
    seed: u64,
    stars: Option<u32>,
    galaxy: Option<String>,
    install: Option<String>,
    play: bool,
    turns: u32,
    screenshot: Option<String>,
    layout: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        seed: 1,
        stars: None,
        galaxy: None,
        install: None,
        play: false,
        turns: 0,
        screenshot: None,
        layout: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--seed" => {
                args.seed = value("--seed")?
                    .parse()
                    .map_err(|e| format!("--seed: {e}"))?
            }
            "--stars" => {
                args.stars = Some(
                    value("--stars")?
                        .parse()
                        .map_err(|e| format!("--stars: {e}"))?,
                )
            }
            "--galaxy" => args.galaxy = Some(value("--galaxy")?),
            "--install" => args.install = Some(value("--install")?),
            "--play" => args.play = true,
            "--turns" => {
                args.turns = value("--turns")?
                    .parse()
                    .map_err(|e| format!("--turns: {e}"))?
            }
            "--screenshot" => args.screenshot = Some(value("--screenshot")?),
            "--layout" => args.layout = Some(value("--layout")?),
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

/// A galaxy of one of the original's shapes, with its races and ships.
fn original_galaxy(wanted: &str, install: Option<&str>) -> Result<GalaxyConfig, String> {
    let install = match install {
        Some(dir) => moo3_data::Install::open(dir),
        None => moo3_data::Install::from_env().ok_or_else(|| {
            format!(
                "--galaxy needs the original game: pass --install DIR or set {}",
                moo3_data::install::INSTALL_DIR_ENV
            )
        })?,
    }
    .map_err(|e| e.to_string())?;
    let rules = install.rules().map_err(|e| e.to_string())?;
    let rows = moo3_data::rules::galaxy::load(&rules).map_err(|e| e.to_string())?;
    let shape = rows
        .iter()
        .filter(|g| g.menu == GalaxyMenu::Shape)
        .find(|g| g.key.eq_ignore_ascii_case(wanted) || g.name.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| format!("no galaxy shape {wanted:?}"))?;
    let specials = moo3_data::rules::specials::load(&rules).ok();
    let sheet = moo3_data::rules::starsheet::load(&rules).ok().map(Arc::new);
    let game = rules.game_rules().ok();
    let designs = install.ship_designs().ok();
    let c = GalaxyConfig::from_original(shape, specials.as_ref())
        .ok_or_else(|| format!("galaxy shape {:?} has no star count", shape.name))?;
    Ok(GalaxyConfig {
        systems: sheet,
        start: moo3_data::rules::start::load(&rules).unwrap_or_default(),
        races: game.as_ref().map(|g| moo3_sim::RaceRules::new(g, 2)),
        fleet: game
            .as_ref()
            .zip(designs.as_ref())
            .map(|(g, d)| Arc::new(moo3_sim::FleetRules::new(g, d))),
        ..c
    })
}

/// The turn bar's look: the game's own font and the empire's flag, when
/// the install is there.
struct Hud {
    font: Option<ab_glyph::FontVec>,
    flag: Option<Image>,
    /// A screen layout from the original, drawn under the turn bar.
    screen: Vec<Placed>,
}

/// Pictures from the install and text in its font.
struct InstallPainter<'a> {
    assets: &'a mut Assets,
    font: Option<&'a ab_glyph::FontVec>,
}

impl moo3_client::screen::Painter for InstallPainter<'_> {
    fn picture(&mut self, name: &str) -> Option<Image> {
        self.assets.picture_named(name)
    }

    fn text(&mut self, words: &str, height: f32) -> Option<Image> {
        let font = self.font?;
        Some(Image::from_text(font, height, words, [235, 235, 220]))
    }
}

/// The layout called `name` in any of the install's layout files.
fn find_layout(
    install: &moo3_data::Install,
    name: &str,
) -> Result<moo3_data::layout::Layout, String> {
    for (_, file) in Assets::layouts(install)? {
        if let Some(l) = file
            .layouts
            .into_iter()
            .find(|l| l.name.eq_ignore_ascii_case(name))
        {
            return Ok(l);
        }
    }
    Err(format!("no screen layout called {name}"))
}

impl Hud {
    fn load(install: Option<&moo3_data::Install>, slot: u32, layout: Option<&str>) -> Hud {
        let mut assets = install.and_then(|i| Assets::open(i).ok());
        let font = assets.as_mut().and_then(|a| {
            let file = a
                .font_table
                .files
                .iter()
                .find(|f| f.eq_ignore_ascii_case("EUBC____.ttf"))
                .or_else(|| a.font_table.files.first())
                .cloned()?;
            a.font(&file).ok()
        });
        let flag = assets.as_mut().and_then(|a| {
            a.picture(&format!("Graphics/Player Flags/pflag{slot:02}_cr.png"))
                .ok()
        });
        let mut screen = Vec::new();
        if let (Some(install), Some(name), Some(assets)) = (install, layout, assets.as_mut()) {
            match find_layout(install, name) {
                Ok(l) => {
                    let mut painter = InstallPainter {
                        assets,
                        font: font.as_ref(),
                    };
                    screen = moo3_client::screen::lay_out(&l, [0.0, 0.0], &mut painter);
                }
                Err(e) => eprintln!("{e}"),
            }
        }
        Hud { font, flag, screen }
    }

    /// The pictures for a line of text at the top left.
    fn pictures(&self, line: &str) -> Vec<Placed> {
        let mut out = self.screen.clone();
        let mut x = 12.0;
        if let Some(flag) = &self.flag {
            out.push(Placed::at(flag.clone(), [x, 10.0]));
            x += flag.width as f32 + 10.0;
        }
        if let Some(font) = &self.font {
            out.push(Placed::at(
                Image::from_text(font, 22.0, line, [220, 230, 255]),
                [x, 14.0],
            ));
        }
        out
    }
}

struct App {
    session: Session,
    hud: Hud,
    camera: Camera,
    scene: Scene,
    window: Option<Arc<Window>>,
    renderer: Option<render::Renderer>,
    cursor: [f32; 2],
    dragging: bool,
    error: Option<String>,
}

impl App {
    fn title(&self) -> String {
        let who = match self.session.player {
            Some(e) => format!("empire {}", e.0),
            None => "watching".to_owned(),
        };
        format!(
            "Master of Orion 3 (rewrite) | turn {} | {who} | Enter: end turn, Home: whole galaxy",
            self.session.state.turn
        )
    }

    fn status(&self) -> String {
        let who = match self.session.player {
            Some(e) => format!("Empire {}", e.0),
            None => "Watching".to_owned(),
        };
        format!("Turn {}   {who}   Enter: end turn", self.session.state.turn)
    }

    fn refresh(&mut self) {
        self.scene = Scene::build(&self.session.state);
        let pictures = self.hud.pictures(&self.status());
        if let Some(r) = &mut self.renderer {
            r.set_scene(&self.scene);
            r.set_overlay(&pictures);
        }
        if let Some(w) = &self.window {
            w.set_title(&self.title());
            w.request_redraw();
        }
    }

    fn fit(&mut self) {
        if let Some((lo, hi)) = self.scene.bounds {
            self.camera.fit(lo, hi);
        }
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.title())
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(format!("no window: {e}"));
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        self.camera.viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        match render::Renderer::new(window.clone(), event_loop.owned_display_handle()) {
            Ok(r) => self.renderer = Some(r),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window);
        self.refresh();
        self.fit();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.camera.viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height);
                }
                self.redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Some(r) = &mut self.renderer {
                    r.draw(&self.camera);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let now = [position.x as f32, position.y as f32];
                if self.dragging {
                    self.camera
                        .pan(now[0] - self.cursor[0], now[1] - self.cursor[1]);
                    self.redraw();
                }
                self.cursor = now;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left | MouseButton::Right,
                ..
            } => self.dragging = state == ElementState::Pressed,
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
                };
                self.camera.zoom_at(self.cursor, 1.15_f32.powf(steps));
                self.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::Enter | NamedKey::Space) => {
                        self.session.end_turn();
                        self.refresh();
                    }
                    Key::Named(NamedKey::Home) => {
                        self.fit();
                        self.redraw();
                    }
                    Key::Named(NamedKey::Escape) => event_loop.exit(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let mut config = match &args.galaxy {
        None => GalaxyConfig::default(),
        Some(g) => match original_galaxy(g, args.install.as_deref()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        },
    };
    if let Some(stars) = args.stars {
        config.star_count = stars;
    }
    let empires: Vec<_> = (0..8)
        .map(|i| EmpireSetup {
            name: format!("Empire {}", i + 1),
            controller: if i == 0 && args.play {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: i as u8,
        })
        .collect();
    let state = GameState::with_empires(args.seed, &config, &empires);
    // Slot 0 is the New Orions; the first player's empire is slot 1.
    let player = args
        .play
        .then(|| state.empires.get(1).map(|e| e.id))
        .flatten();
    let install = match &args.install {
        Some(dir) => moo3_data::Install::open(dir).ok(),
        None => moo3_data::Install::from_env().and_then(Result::ok),
    };
    let hud = Hud::load(
        install.as_ref(),
        player.map_or(1, |e| e.0),
        args.layout.as_deref(),
    );
    let mut session = Session::new(state, player);
    for _ in 0..args.turns {
        session.end_turn();
    }
    if let Some(path) = &args.screenshot {
        let scene = Scene::build(&session.state);
        let mut camera = Camera::new([1280.0, 800.0]);
        if let Some((lo, hi)) = scene.bounds {
            camera.fit(lo, hi);
        }
        let turn = session.state.turn;
        let who = player.map_or("Watching".to_owned(), |e| format!("Empire {}", e.0));
        let pictures = hud.pictures(&format!("Turn {turn}   {who}   Enter: end turn"));
        return match render::screenshot(&scene, &camera, &pictures)
            .and_then(|b| std::fs::write(path, b).map_err(|e| format!("{path}: {e}")))
        {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let mut app = App {
        session,
        hud,
        camera: Camera::new([1280.0, 800.0]),
        scene: Scene::default(),
        window: None,
        renderer: None,
        cursor: [0.0; 2],
        dragging: false,
        error: None,
    };
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: no event loop: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    match app.error {
        Some(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}
