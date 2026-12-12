# Handoff: graphics library decision (2026-12-12)

* Decided: Clay chose **wgpu + winit** (2026-12-12). Write-up in `docs/decisions/graphics-library.md` (status Accepted).
* Plan updated: decisions table and item 6.1 (Done) in `docs/project-plan.md`.
* Not done (on purpose): no dependency added. wgpu/winit go only in `moo3-client` when phase 6 starts; core and sim never depend on them.
* Next: plan item 6.2 (`moo3-client` crate) when phase 6 begins.
