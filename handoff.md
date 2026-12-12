# Handoff: graphics library comparison (2026-12-12)

* Done: comparison and recommendation in `docs/decisions/graphics-library.md`.
* Recommendation: wgpu + winit (egui for early/debug UI, custom 2D layer, kira/rodio for audio). Bevy is the fallback. SDL2 ruled out.
* Not done: no dependency added, plan item 6.1 still awaits Clay's decision.
* Next: once Clay decides, update docs/project-plan.md item 6.1 and the decisions table, then start 6.2 (`moo3-client`).
