# Audio library: cpal

Decided by cthis on 2026-12-13.

The client plays sound through [cpal](https://crates.io/crates/cpal) (0.18).
cpal is a thin, cross-platform layer over each system's audio output
(WASAPI on Windows, CoreAudio on macOS, ALSA on Linux). It gives a stream
to fill, and nothing more.

That fits the port: the original's sounds and music are all uncompressed
AIFF, which `moo3_data::assets::Aiff` already reads, so no decoder library
is needed. The mixing (several sounds at once, a looped track,
resampling to the device's rate) is a small module of our own,
`moo3_client::mixer`, which has no device and is tested like the rest of
the library.

cpal is used only in `moo3-client`. The core, data, sim, net and headless
crates do not depend on it.
