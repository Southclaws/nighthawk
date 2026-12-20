---
name: nighthawk
description: Paint or revise deterministic oil textures with the Nighthawk CLI, including tileable materials, UV cutouts, .nh stroke programs, brush palettes and relief maps. Use for Nighthawk artwork and pipeline tasks.
---

# Paint with Nighthawk

Use the supplied executable, `nighthawk` on PATH or `./nighthawk`. In the Nighthawk source tree, build with `cargo build --release --locked` and use `./target/release/nighthawk`. Run `nighthawk guide` for the complete offline manual.

- Keep the artist's TOML fixed unless asked to change the art direction. Pass the same `-c PATH` to every painting command. Without a config, create a separate starter directory with `nighthawk init study`.
- Run `inspect` for names and settings. Use `inspect --example` to obtain a valid first stroke for this config. Render and view `swatches` to judge actual mixtures and brush behaviour. Use the names from the selected config in your script.
- Write a replayable `.nh` file. For material studies, favour broad, irregular areas of related colours. Build a ground, vary pressure and brush angle, then drag a lighter load over dried ridges. Reserve small contrasting marks for intentional detail. See `guide strokes`.
- For wet blends, use `smudge` then `stroke` across wet colour. Repeat `smudge` to wipe the tips. For a changing pigment, use `load` then `fade PIGMENT PIXELS` before the stroke. Prefer high-softness brushes for hazy edges. Check the executable's `guide strokes` for support.
- Run `check FILE.nh`, then `render FILE.nh -o colour.png --height height.png --lit preview.png` with fresh output paths. Inspect both colour and preview. On a tile, inspect a 2×2 repeat for seams and conspicuous motifs. For UV work, see `guide materials` before using a mask.
- Revise strokes with a fixed seed. Deliver the script, config reference and requested maps. Keep the lit preview separate from the unlit material colour. Report actual checks and any visible limitations.
