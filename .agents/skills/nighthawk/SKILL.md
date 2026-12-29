---
name: nighthawk
description: Paint and revise deterministic Nighthawk textures and illustrations from .nh scripts and TOML palettes. Use for oil brushwork, layered landscapes, tileable materials, UV cutouts and PBR maps.
---

# Paint with Nighthawk

## Start a painting

- Run `nighthawk --version` and `nighthawk guide examples`. Use the supplied executable or the one on PATH. In the source tree, build with `cargo build --release --locked` and use `./target/release/nighthawk`.
- Keep the artist's TOML fixed unless asked to change the art direction. Pass the same `-c PATH` to every painting command. Run `inspect` for names, footprints and material tables. Use `inspect --example` for a runnable first stroke. Render and view `swatches -o swatches.png` to judge actual mixtures.
- Without a palette, run `nighthawk init study` and work inside the new directory. It contains a complete Sea mist tile. Start new scripts with `nighthawk 1.2` above `seed`. Keep existing headers or their absence when revising older work. Keep the seed fixed while editing.
- Use `nighthawk guide strokes` for grammar, `guide config` for TOML and `guide materials` for exports. The guides work offline. The paths below are relative to the release archive or source checkout.

## Choose the mark

- For broken paint keep `load PIGMENT 1` for reach. Then try `contact 0.35` for gaps or `contact 0.8` for a nearly solid mark. Use `contact 0.82 -> 0.28` for a dusty tail. Add `contact across 1 0.25` to keep the upper edge of a rightward stroke more solid. Swap the pair for the other edge. The two controls multiply. See `examples/marks/contact.nh`.
- For faint raised fibres put `opacity 0.25`, `volume 1.5` and `pickup 0` on separate lines after loading. Use `dry 1` before a clean overlay. Use `glaze 0.2` for a flat film. Contact also works on a glaze. Reapply these settings after each load. See `examples/tiles/sirocco.nh` and its matching TOML.
- Press a configured flat, square, angled or knife brush with `dab 80 42 0.9 -24`. For arcs try `brush NAME width 0.65`, load, then `opacity 1 -> 0.1`. Pressure scales width linearly through 1px and eases into normal brush spread by 3px. See `examples/marks/tips.nh` and `arcs.nh`.
- For wet mixing use `smudge` then `stroke`. Repeat `smudge` to wipe the tips. For dry paint use `blend 0.75 distance 64 grain 0.6`. Start the pull in the colour you want to carry. For haze draw one continuous line with a wide brush and `soften 0.8 radius 35 falloff 0.9`.
- With the starter palette try `load pick(petrol pine) 1`, `mix pick(ochre mineral) 0.2` and `fade pick(lagoon foam foam) 400` inside a repeat. Each independently chooses one pigment and its material values per pass. Use spaces between names. Repeat a name for more weight.

## Compose and revise

- Use `fill petrol 0 0 -> foam 0 540` for a gradient. For a silhouette, use `clip ragged 2 X Y -> X Y -> X Y`, then `fill NAME` and `clip off`. Nest masks with `clip push` and `clip pop`. Use `line` for sharp corners.
- A top-level `layer ridge {` block appears automatically. Use `layer ridge scope far {` to give it a separate random sequence. Mask a reflection with a clip and `stamp ridge flip-y about 0 540 opacity 0.65`. For ripples, stamp once, then offset narrow clipped patches. See `examples/marks/soundings.nh`.
- Use `define` with parameters for repeated motifs. Sample `let h = rand(20..90)` once inside a repeat and use `($h*0.3)`, `$index` and `$progress` for related variations. See `examples/lochan.nh` for firs and `examples/marks/headland.nh` for ellipse scatter along paths.
- Run `check FILE.nh` to list layers and sections. Draft with `render FILE.nh --scale 0.5 -o draft.png`. Trace a mark with `who FILE.nh X Y` on original coordinates. Use `--section NAME` with render or who, or isolate an edit with `render FILE.nh --until LINE --crop X Y W H`. Inspect the whole painting afterwards.
- For long paintings, `render FILE.nh --watch --checkpoint LINE` keeps paint through LINE in memory. Save edits below that point, inspect the PNG, then stop with Ctrl-C. Omit --checkpoint for automatic placement. Restart when the config or mask changes.

## Export

Run `render FILE.nh -o colour.png --height relief.png --lit preview.png` with fresh paths. Add `--material maps` for configured 16-bit linear channels. Keep `maps/height.png` separate from the 8-bit deposited paint relief. Inspect both unlit colour and lit preview. For tiles inspect a 2×2 repeat for seams and conspicuous motifs. For UVs use a full-canvas mask and plan island padding separately. Deliver the replayable script, config reference and requested maps. Report actual checks and visible limitations.
