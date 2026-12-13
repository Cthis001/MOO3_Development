# Decision: graphics library for the MOO3 frontend

Status: **Accepted** by cthis on 2026-12-12: wgpu + winit (plan item 6.1). Written 2026-12-12.

## Plan of execution (followed)

1. Re-read the ground rules (core/sim never depend on graphics; sim is deterministic and headless).
2. Check current release status of each candidate.
3. Score each against the criteria below and recommend one.
4. No dependency is added; nothing in `moo3-core`/`moo3-sim` changes.

## Constraints from the codebase

* `moo3-core` and `moo3-sim` must never depend on a graphics crate. The frontend
  lives in a separate `moo3-client` crate (plan item 6.2) that reads sim state and
  sends commands, exactly like `moo3-headless` does.
* Lockstep multiplayer: the client must never feed frame time or float rendering
  state back into the sim.
* The UI must work at any resolution, aspect ratio and DPI (the original was fixed
  at low resolutions).
* Workspace forbids `unsafe` by default; a client crate may opt out only with a reason.

## Candidates (status as of Dec 2026)

| | **wgpu (+ winit)** | **SDL (SDL2 / SDL3)** | **Bevy** |
|---|---|---|---|
| What it is | GPU API (Vulkan/DX12/Metal/GL) + windowing crate | C multimedia library: window, input, audio, 2D renderer | Full ECS game engine (uses wgpu + winit inside) |
| Maintenance | Very active, major release roughly quarterly (v30 out) | SDL2 is in maintenance only; SDL3 is current. Rust `sdl3` crate is pre-1.0 (0.2x) | Very active; 0.18, 0.19, 0.20 shipped in 2026, each with breaking API changes |
| 2D / UI | Low-level: we write a 2D sprite/text layer, or add `egui`/`glyphon` on top | Built-in simple 2D renderer; no UI toolkit | Sprites, text, UI layout (flexbox), widgets still maturing |
| Windowing / input | winit: solid, keyboard/mouse/IME | Excellent, plus gamepads | via winit, good |
| Widescreen / DPI | winit reports scale factor and resize; we own the layout math | SDL3 has good high-DPI support; SDL2's is weaker | Handled; UI scale factor built in |
| Audio | Separate crate needed (e.g. `kira`/`rodio`) | Included (and SDL_mixer) | Included |
| Licence | MIT/Apache-2.0 | zlib | MIT/Apache-2.0 |
| Windows build | Pure Rust, `cargo build` just works | Needs the C library: `bundled` feature builds it with CMake, or ship a DLL | Pure Rust, but large: slow first builds, big binary |
| Fit as a separate crate | Clean: client owns a loop, calls sim between frames | Clean, same shape | Bevy wants to own the app and the ECS world; sim must sit behind a resource/plugin boundary. Workable, but every Bevy release forces client churn |
| `unsafe` | wgpu's surface creation needs none from us | Bindings wrap C; little in our code | None in our code |

## Assessment

* **SDL2** is out: superseded by SDL3, weaker DPI handling. If the SDL route is
  wanted, use SDL3, but its Rust bindings are still pre-1.0 and it adds a C build
  step on Windows.
* **Bevy** gives the most out of the box (audio, UI, asset loading), but its ECS
  and app model duplicate what our sim already is, and its frequent breaking
  releases would cost upkeep across a long rewrite. Its UI is still maturing,
  and MOO3 is a UI-heavy game.
* **wgpu + winit** sits cleanly in `moo3-client`, is pure Rust, handles any
  resolution and DPI through winit, and leaves the sim untouched. The cost is
  that we build or pick a 2D/text/UI layer and an audio crate ourselves.

## Recommendation

**wgpu + winit**, with `egui` for debug/early screens and a small custom 2D layer
for the game's own screens (which come from the original's `DataTags` layouts
anyway, so a generic widget toolkit would be re-skinned regardless). Add `kira`
or `rodio` for sound when phase 6 reaches audio.

Fallback: if building our own 2D layer proves too slow, Bevy is the upgrade path,
since it uses the same wgpu/winit underneath.

Nothing is added to `Cargo.toml` until phase 6 starts.

## Sources

* Bevy releases: <https://bevy.org/news/bevy-0-20/>, <https://bevy.org/news/bevy-0-19/>
* wgpu releases: <https://sourceforge.net/projects/wgpu.mirror/files/v30.0.0/>
* SDL3 Rust bindings: <https://github.com/revmischa/sdl3-rs>, <https://docs.rs/crate/sdl3/latest>
