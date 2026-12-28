---
name: nighthawk
description: Paint or revise deterministic oil textures with the Nighthawk CLI, including tileable materials, UV cutouts, .nh stroke programs, brush palettes and relief maps. Use for Nighthawk artwork and pipeline tasks.
---

# Paint with Nighthawk

Use the supplied executable, `nighthawk` on PATH or `./nighthawk`. In the Nighthawk source tree, build with `cargo build --release --locked` and use `./target/release/nighthawk`. Run `nighthawk guide` for the complete offline manual.

- Keep the artist's TOML fixed unless asked to change the art direction. Pass the same `-c PATH` to every painting command. Without a config, create a separate starter directory with `nighthawk init study`.
- Run `inspect` for names and settings. Use `inspect --example` to obtain a valid first stroke for this config. Render and view `swatches` to judge actual mixtures and brush behaviour. Use the names from the selected config in your script.
- Check `nighthawk --version`. Start new scripts with `nighthawk 1.1` above `seed` for stable randomness. Preserve the header or lack of one on existing paintings. Changing modes moves old marks.
- Write a replayable `.nh` file. For material studies, favour broad, irregular areas of related colours. Build a ground, vary pressure and brush angle, then drag a lighter load over dried ridges. Reserve small contrasting marks for intentional detail. See `guide strokes`.
- For wet blends, use `smudge` then `stroke` across wet colour. Repeat `smudge` to wipe the tips. For a changing pigment, use `load` then `fade PIGMENT PIXELS` before the stroke. Prefer high-softness brushes for hazy edges. Check the executable's `guide strokes` for support.
- With 1.1.1 or newer, use the header `nighthawk 1.1.1` to declare the minimum build without changing 1.1 randomness. Inside a repeat try `load pick(petrol pine) 1`, `mix pick(ochre mineral) 0.2` then `fade pick(lagoon foam foam) 400` on separate lines. Each picks one pigment with its material values per pass. Use spaces between names and repeat a name for more weight.
- For shadows, `dry 1`, load fully, then `glaze 0.2`. Confine strokes with `clip ragged 2 X Y -> X Y -> X Y` and clear with `clip off`. Use `soften 0.7` on a dry edge. Use `line` for corners, `dot` for pits and `repeat 8 turn 45 about X Y` for rings. See `guide strokes` for groups and brush state.
- Try `render FILE.nh --scale 0.5 -o draft.png` for layout. Use `who FILE.nh X Y` on original coordinates and `render --until LINE --crop X Y W H FILE.nh` to isolate a mark. With artist-supplied material tables, add `--material maps` for 16-bit channels. Keep the separate paint relief path distinct from material height.
- Run `check FILE.nh`, then `render FILE.nh -o colour.png --height height.png --lit preview.png` with fresh output paths. Inspect both colour and preview. On a tile, inspect a 2×2 repeat for seams and conspicuous motifs. For UV work, see `guide materials` before using a mask.
- Revise strokes with a fixed seed. Deliver the script, config reference and requested maps. Keep the lit preview separate from the unlit material colour. Report actual checks and any visible limitations.
