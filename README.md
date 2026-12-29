# Nighthawk

Paint textures from a text file. Choose the brushes, pigments and paint behaviour in [TOML](nighthawk.toml). Write the strokes yourself or give a coding agent the palette and let it write a `.nh` script. Replay a seed to refine a painting one stroke at a time.

![Blue, lemon and carmine mixed on the canvas with a soft mop and a split brush](renders/pigment/current.png)

[Paint in the browser](https://southclaws.github.io/nighthawk/) · [Download Nighthawk](https://github.com/Southclaws/nighthawk/releases/latest) · [Strokes for this painting](examples/pigment/current.nh) · [New in 1.2](#new-in-12) · [Texture gallery](#forest-and-mineral-surfaces) · [Offline guide](docs/materials.md)

## Install

Nighthawk runs locally on the CPU. The bundled [Mixbox pigment engine](#dependency-licenses) is for **non-commercial use**.

**macOS and Linux** · [Read the Bash installer](install.sh)

```sh
curl -fsSL https://raw.githubusercontent.com/Southclaws/nighthawk/main/install.sh | bash
```

**Windows x64** · [Read the PowerShell installer](install.ps1)

```powershell
irm https://raw.githubusercontent.com/Southclaws/nighthawk/main/install.ps1 | iex
```

Both commands install the latest release for your user. Run the same command to update. The installer checks the archive against the release's `SHA256SUMS` and runs the new CLI before replacing an existing copy.

On macOS and Linux the executable goes in `~/.local/bin`. Follow the printed PATH instructions if needed. On Windows it goes in `%LOCALAPPDATA%\Programs\Nighthawk\bin` and the installer updates PATH for this PowerShell session and future terminals.

Set `NIGHTHAWK_VERSION` to a release tag such as `v1.2` to pin a version. Set `NIGHTHAWK_INSTALL` to an absolute directory to choose a different installation root. The installer puts the executable under `bin` and the editable examples, palettes, manual and licenses under `share/nighthawk/<tag>`. Reinstalling the same version keeps your edits.

## Make your first texture

Run these commands in a fresh directory with Nighthawk on PATH.

```sh
nighthawk --version
nighthawk init
nighthawk render study.nh -o sea.png --height relief.png
nighthawk guide examples
```

### Manual download

[Download the archive](https://github.com/Southclaws/nighthawk/releases/latest) for your machine and extract it. Each archive includes the example paintings as editable scripts, the brushes and palettes, and the manual.

| Platform | Choose the archive ending in |
| --- | --- |
| Windows x64 | `windows-x86_64.zip` |
| Mac with Apple Silicon | `macos-arm64.tar.gz` |
| Mac with Intel | `macos-x86_64.tar.gz` |
| Linux x64 | `linux-x86_64.tar.gz` |
| Linux ARM64 | `linux-arm64.tar.gz` |

Open a terminal in the extracted folder. On macOS or Linux, use the following command.

```sh
./nighthawk render -c examples/pigment/oils.toml examples/pigment/current.nh -o colour.png --height height.png --lit preview.png
```

Use this command in Windows PowerShell.

```powershell
.\nighthawk.exe render -c examples/pigment/oils.toml examples/pigment/current.nh -o colour.png --height height.png --lit preview.png
```

| Colour | Paint height | Side-lit preview |
| --- | --- | --- |
| ![Unlit albedo](renders/pigment/current.png) | ![Grayscale relief](renders/pigment/current-height.png) | ![Wet paint in raking light](renders/pigment/current-lit.png) |

Use the colour and height maps in a material. The preview lets you inspect the brushwork under a light. Try editing `examples/pigment/current.nh` and inserting `dry 1` just before the first `smudge`. Re-render to see how setting the paint changes the green and orange transitions.

To use `nighthawk` from other directories, put the executable on your PATH. Then run `nighthawk init study` to create a fresh canvas and a matching script.

## New in 1.2

Start a painting with `nighthawk 1.2` before the seed. Keep the brush loaded for long strokes and vary how much of the canvas it touches. Press a palette knife into a cliff, drag colour across dry paint or reflect an entire layer in water. Run `nighthawk guide examples` for [recipes and matching palettes](docs/examples.md).

### Six brush studies

These [editable studies](examples/marks) share [one brush library](examples/marks/oils.toml). Click a title to open the strokes.

| [Brush tips](examples/marks/tips.nh) | [Contact ramps](examples/marks/contact.nh) |
| --- | --- |
| ![Five tips pressed and dragged under side lighting](renders/marks/tips-lit.png) | ![Three strokes with constant, falling and rising contact](renders/marks/contact.png) |
| Press a flat, square, angled, knife or worn tip with `dab`. Compare the missing bristles at two angles. | Let one stroke break up gradually. Reverse the ramp on a glaze. |
| **[Dry blending](examples/marks/blend.nh)** | **[Arcs](examples/marks/arcs.nh)** |
| ![Four rows of swatches with different dry blending distances](renders/marks/blend.png) | ![Fine arcs of light over the clouds](renders/marks/arcs.png) |
| Compare the untouched stripes with short, long and textured pulls across dry colour. | Fade a luminous arc with `opacity 1 -> 0.23` while keeping pressure fixed. |
| **[Headland](examples/marks/headland.nh)** | **[Soundings](examples/marks/soundings.nh)** |
| ![Pines on a cliff above a golden sea](renders/marks/headland.png) | ![A ferry and its rippled reflection](renders/soundings.png) |
| Scatter scaled pines along a cliff. Use nested clips to confine the sunset reflection. | Light one edge of a cloud with `contact across 1 0.18`. Break up the reflection with clipped stamps. |

From the extracted archive, render Headland and isolate its water. When building from source, substitute `./target/release/nighthawk` for `./nighthawk`.

```sh
./nighthawk check examples/marks/headland.nh -c examples/marks/oils.toml
./nighthawk render examples/marks/headland.nh -c examples/marks/oils.toml -o coast.png
./nighthawk render examples/marks/headland.nh -c examples/marks/oils.toml --section water -o water.png
```

### Sirocco and Sea mist · tileable materials

| [Sirocco](examples/tiles/sirocco.nh) · [Palette](examples/tiles/sirocco.toml) | [Sea mist](examples/fields/sea-mist.nh) · [Palette](examples/fields/oils.toml) |
| --- | --- |
| ![Teal cloth with faded stripes and frayed threads](renders/tiles/sirocco.png) | ![Broken crests of pale paint over blue-green oils](renders/fields/sea-mist.png) |

Sirocco uses a single weave across all the dyes. Change a band width in the script and the threads still align. Compare the raised fibres in `relief.png` with the pigment values in `maps/height.png` and `maps/roughness.png`. Sea mist uses a full brush with low contact to pick out individual flecks of light.

```sh
./nighthawk render examples/tiles/sirocco.nh -c examples/tiles/sirocco.toml -o cloth.png --height relief.png --material maps
./nighthawk render examples/fields/sea-mist.nh -c examples/fields/oils.toml -o mist.png
```

### Lochan · reflections and atmosphere

![Sunlit mountain ridges, pine silhouettes and their reflections on a Scottish loch](renders/lochan.png)

[Lochan](examples/lochan.nh) uses [three brushes](examples/lochan.toml). A single height parameter controls the width and branch count of each fir. The water reuses three layers, then softens the reflection before painting the ripples. Try changing the blur radius while keeping the shore sharp.

```sh
./nighthawk render examples/lochan.nh -c examples/lochan.toml -o lochan.png
./nighthawk render examples/lochan.nh -c examples/lochan.toml --watch -o live.png
```

Save the script to repaint. Edit the last few strokes to reuse the in-memory checkpoint. Use Ctrl-C to stop. The [stroke guide](docs/strokes.md) covers gradients, layer transforms, brush volume and arithmetic.

### Dry brushing

To leave gaps across a long stroke, keep the brush full and reduce `contact`. Use `opacity` to lower colour strength while keeping the paint ridges. For a broken film without relief, combine `contact` with `glaze`. Each new load resets both controls.

```text
nighthawk 1.2
seed 42
brush broad width 115
load chalk 1
opacity 0.65
contact 0.82 -> 0.28
stroke 85 410 0.5 -> 360 352 1 -> 900 438 0.34
```

Try this with the `nighthawk init` palette. The canvas keeps the same tooth between layers. In the artist's TOML, `grain` controls the contrast and optional `tooth_scale` controls the size of the texture. See the [stroke guide](docs/strokes.md) for details.

## Meridian · painted metal

![Painted brass compass rose in a worn blue-green plate](renders/meridian.png)

[Meridian](examples/meridian.nh) starts with a chipped octagonal `clip`. Broad pulls of honey and bronze fill the folded points. A single `repeat 64 turn 5.625 about 384 384` draws the scale. Follow the rim clockwise from the top to see where `soften` blurs the dry tick marks. The [palette](examples/meridian.toml) also gives each pigment a height, roughness and metal value.

```sh
./nighthawk render examples/meridian.nh -c examples/meridian.toml -o compass.png --material maps --height relief.png
./nighthawk who examples/meridian.nh -c examples/meridian.toml 384 384
```

One pass writes colour, the physical brush relief and three 16-bit maps in `maps/`. The dark incisions sit low in `maps/height.png`, even where the brush left a ridge in `relief.png`. Use the maps as linear data. [Configure up to six channels](docs/config.md#optional-material-channels) for your own materials.

**Keep the original header when editing older artwork.** In 1.2, brush widths from 1 to 3 pixels ease from linear coverage into normal spread. Earlier headers keep their original width response. The 1.1 and 1.2 headers share the same random sequence. Each mark gets its own random variation. An unrelated stroke no longer reshuffles the painting. Wet pickup, brush depletion and the order of identical instructions still matter. Unversioned files and `nighthawk 1.0` retain the original random sequence. Adding the header to existing art changes the result.

- Use `glaze 0.2` after a full load for a translucent shadow. Use `line` for cracks, `dot` for pits, and `stroke closed` for loops.
- Put a reusable detail in a `define` block and place it by name. Try `load pick(sea deep salt) 1` to vary colour in a repeat. Version 1.1.1 and later also support selectors in `mix` and `fade`. Try `mix pick(umber mist) 0.2` for a subtle tint and `fade pick(bronze honey) 190` to vary the destination. Each command independently chooses one pigment and its material values per pass. See the [stroke guide](docs/strokes.md).
- Trace a mark with `who`, isolate it with `render --until LINE --crop X Y W H`, draft with `--scale 0.5`, then repaint at `--scale 2`. [Export guide](docs/materials.md).

## Hand the executable to an agent

Start with `nighthawk --help`. The executable includes an [offline workflow](docs/materials.md), [stroke reference](docs/strokes.md), [config reference](docs/config.md), starter painting and [Codex skill](.agents/skills/nighthawk/SKILL.md). None of the learning commands needs a checkout or a config.

```sh
nighthawk guide
nighthawk guide examples
nighthawk guide strokes
nighthawk guide config
nighthawk guide materials
```

For an existing palette, generate a stroke using the actual brush names, pigments and dimensions. Choose fresh paths for the script and PNGs.

```sh
nighthawk inspect -c palette.toml --example > first.nh
nighthawk check -c palette.toml first.nh
nighthawk render -c palette.toml first.nh -o first.png --lit preview.png
```

Without a palette, run `nighthawk init study` to create `study/nighthawk.toml` and `study/study.nh`. Run the painting commands from that folder. The starter paints Sea mist with the 1.2 header.

For Codex, the local skill lives in this project. In another project run `nighthawk skill` to review the instructions and `nighthawk skill --install` from the project root to create `.agents/skills/nighthawk/SKILL.md`. Invoke it with `$nighthawk`. Both setup commands preserve existing files. For an existing installation, compare `nighthawk skill` with the project copy before merging updates. The agent still needs access to the executable.

## Wet pigment studies

[Current](examples/pigment/current.nh) uses blue, lemon, carmine and white. All the oranges and greens come from wet crossings. The first passes use a broad, soft mop. Four clean pulls move the paint in both directions. A sparse brush brings back the fine yellow strands. Compare the opening image with the [side-lit preview](renders/pigment/current-lit.png) and [height map](renders/pigment/current-height.png).

| Starting point | Change |
| --- | --- |
| ![Wet crossings](renders/pigment/sweep.png) | ![The same paint after four pulls](renders/pigment/pull.png) |
| [Sweep](examples/pigment/sweep.nh) uses six loaded strokes on a wet ground with [primaries.toml](examples/pigment/primaries.toml). | [Pull](examples/pigment/pull.nh) adds four `smudge` passes. Each starts with clean bristles. Try `dry 1` before the first one to lock the surface. |
| ![Natural pigment depletion](renders/pigment/depletion.png) | ![The same strokes faded to white](renders/pigment/tints.png) |
| [Depletion](examples/pigment/depletion.nh) lets the bristles run out of paint on white paper. | [Tints](examples/pigment/tints.nh) adds only three `fade white` instructions. The tips mix toward white as the paint runs out. Both use [tints.toml](examples/pigment/tints.toml). |

Try [Mist](examples/pigment/mist.nh) for [soft overlapping tints](renders/pigment/mist.png) or [Verdant](examples/pigment/verdant.nh) for [a range of greens](renders/pigment/verdant.png) mixed entirely from blue, lemon and white. The studies are unwrapped so the edges of each mark stay visible.

```sh
cargo build --release --locked
./target/release/nighthawk render -c examples/pigment/oils.toml examples/pigment/current.nh -o current.png
./target/release/nighthawk render -c examples/pigment/oils.toml examples/pigment/verdant.nh -o verdant.png
./target/release/nighthawk render -c examples/pigment/tints.toml examples/pigment/mist.nh -o mist.png
```

## Forest and mineral surfaces

![Bark, thicket, maple, exposed aggregate, poured slabs and crystals](renders/surfaces/studies.png)

All seven 1024² studies wrap in both directions. Each [script](examples/surfaces) has an [unlit colour, brush height and side-lit preview](renders/surfaces). The upper row uses [forest.toml](examples/surfaces/forest.toml) for bark, thicket and canopy. The lower row uses [quarry.toml](examples/surfaces/quarry.toml) for concrete, brutalist and prism. The same mineral palette also drives [Relic](renders/surfaces/relic-lit.png), an experiment with weathered bronze terraces.

```sh
./target/release/nighthawk render -c examples/surfaces/forest.toml examples/surfaces/thicket.nh -o leaves.png
./target/release/nighthawk render -c examples/surfaces/quarry.toml examples/surfaces/relic.nh -o bronze.png
```

## Broad brush textures

![Side-lit views of Deep, Oxide, Chalk and Lichen](renders/fields/fields.png)

These 1024 × 1024 tiles share [a palette and three brushes](examples/fields/oils.toml) ranging from 158 to 370 pixels wide. The preview shows the raised paint under light from the upper left. Use the unlit colour and height maps for materials.

| Study | Colour | Height | Script |
| --- | --- | --- | --- |
| Deep | [Blue-green](renders/fields/deep.png) | [Relief](renders/fields/deep-height.png) | [deep.nh](examples/fields/deep.nh) |
| Oxide | [Iron red](renders/fields/oxide.png) | [Relief](renders/fields/oxide-height.png) | [oxide.nh](examples/fields/oxide.nh) |
| Chalk | [Warm white](renders/fields/chalk.png) | [Relief](renders/fields/chalk-height.png) | [chalk.nh](examples/fields/chalk.nh) |
| Lichen | [Olive and yellow](renders/fields/lichen.png) | [Relief](renders/fields/lichen-height.png) | [lichen.nh](examples/fields/lichen.nh) |

## Build from source

From this directory, using Rust 1.92 or newer, run the following commands.

```sh
cargo build --release --locked
./target/release/nighthawk inspect -c examples/fields/oils.toml
./target/release/nighthawk swatches -c examples/fields/oils.toml -o swatches.png
./target/release/nighthawk check -c examples/fields/oils.toml examples/fields/deep.nh
./target/release/nighthawk render -c examples/fields/oils.toml examples/fields/deep.nh -o deep.png --height height.png --lit preview.png
```

To experiment, halve `drying_distance` in a copy of the config and use `-c` to point at that copy. Re-render the same strokes. The brush starts to skip sooner and exposes the colour underneath. The swatch sheet shows equal pigment mixtures, pressure, low load and wet crossings.

## Paint handling

![Drying, rewetting, turning the brush and scumbling](renders/impasto-lit.png)

The first blue pass dries as it travels. The second uses a fresh load, then `rewet 1` halfway across. The vermilion pass turns the brush edge-on and back. At the bottom a thin layer of cream catches on dried ridges. See [the instructions](examples/impasto.nh) and [medium](examples/impasto.toml).

```sh
./target/release/nighthawk render -c examples/impasto.toml examples/impasto.nh -o marks.png --lit marks-lit.png
```

## A first painting

Use the [repository palette](nighthawk.toml) and save this as `study.nh` in the repository root. Try changing `dry 0.2` to `dry 1` and watch how far the blue-green travels through the gold.

```text
nighthawk 1.2
seed 9
brush flat
repeat 8 offset 0 72 jitter 16 {
    load jade 1
    stroke 130 230 0.2 -> 550 250 1 -> 895 187 0.6
}

dry 0.2
repeat 4 offset 125 0 {
    load gold 0.85
    mix light 0.25
    stroke 260 80 0.1 -> 310 480 1 -> 246 952 0.2
}
```

```sh
./target/release/nighthawk render study.nh -o study.png --height relief.png
```

See the [stroke guide](docs/strokes.md) for the full grammar and the [art direction guide](docs/config.md) for all brush and medium controls. The CLI embeds these same files.

## Banners and materials

![Sunburst, moth, linen, verdigris, slate and shell](renders/tiles/materials.png)

[Five 1024px tile scripts](examples/tiles) share [materials.toml](examples/tiles/materials.toml). The [colour and height maps](renders/tiles) include two banners, linen, oxidised copper and slate. The 512px shell uses its own config below.

For UV cutouts, supply a full-canvas PNG mask. White keeps the paint and black hides it. Mask brightness times alpha sets the exported colour and preview alpha and scales the height. The mask is applied after painting and before optional resizing. Brush pickup can cross island boundaries. This assumes an existing UV layout and provides no automatic unwrapping or seam padding. See the [example mask](examples/tiles/islands.png) and [masked moth](renders/tiles/moth-uv.png).

```sh
./target/release/nighthawk render -c examples/tiles/materials.toml examples/tiles/moth.nh -o moth.png --height moth-height.png
./target/release/nighthawk render -c examples/tiles/materials.toml examples/tiles/moth.nh --mask examples/tiles/islands.png -o moth-uv.png
```

## Texture studies

| Weathered timber | Blue-green shell |
| --- | --- |
| ![Wood grain and a knot](renders/timber.png) | ![Overlapping teal and gold scales](renders/shell.png) |
| [Script](examples/timber.nh) · [Height](renders/timber-height.png) | [Script](examples/shell.nh) · [Config](examples/shell.toml) · [Height](renders/shell-height.png) |

```sh
./target/release/nighthawk render examples/timber.nh -o timber.png --height timber-height.png
./target/release/nighthawk render examples/shell.nh -c examples/shell.toml -o shell.png --height shell-height.png
```

Wrapping works at the bristle level. Consider drawing order across the seam, especially for overlapping motifs. The shell study lays down all the plates before gilding the edges.

## Painting studies

[Last light](renders/vesper.png) and [Moonrise](renders/moonrise.png) use [the same strokes](examples/vesper.nh). The [moonrise config](examples/moonrise.toml) changes only the ground and pigments. Compare [the original brush with the current one](renders/comparison.png) or inspect the [lit surface](renders/vesper-lit.png).

## Browser studio

[Open the live editor](https://southclaws.github.io/nighthawk/#editor) and change `load lemon 0.94` to `load gold 0.7` in the [wet mix study](examples/studio/wet.nh). The preview updates as you type. Draw on it with a mouse, pen or touch to append strokes. If a line is incomplete, the last successful render stays visible.

- **Wet oil** picks up and carries pigment from earlier strokes. Lower the load to pick up more colour. Insert `dry 1` before a new stroke to keep the colours apart.
- **Smudge** starts with clean bristles. Pull from blue into yellow. To lift pigment from the [landscape](examples/eyrie/eyrie.nh) itself, choose **Wet Eyrie** in the editor or enable **Lift landscape colour** in the brush menu.
- **Copy code** and download the [studio palette](examples/studio/nighthawk.toml) as `nighthawk.toml` to replay the strokes on paper with `nighthawk render study.nh`. **Save PNG** includes the selected ground.

The [Pages build](.github/pages.py) paints Eyrie with the CLI. The browser runs the Rust engine in a WebAssembly worker at half resolution, with a limit of 50 marks after expanding repeats. Wet Eyrie gives the rendered landscape a fresh film of its own pigments. The original landscape strokes and their paint history stay outside the editable script.

To serve the site locally, install Rust, Python 3 and the WebP tools (`cwebp`), then run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown
python3 -B .github/pages.py
python3 -m http.server 8080 --directory dist/pages
```

## Renderer

The CPU renderer samples curved paths at subpixel intervals. Each bristle carries its own load and pigment mixture. Pressure changes contact and spread, and the grain breaks up the mark. A pixel has a dry background and a wet film. Wet paint mixes in Mixbox pigment space and transfers onto passing bristles. Drying preserves the visible colour while making the underlying layer less available for mixing.

By default, colour is an unlit RGB PNG. The optional `--lit` preview shades accumulated paint and wet highlights separately. Optional height is a compressed 8-bit grayscale measure of deposited paint, with black for untouched pixels. It is a relative artistic control, without physical units. The model approximates oil paint. It has no fluid solver or wall-clock evaporation. A 1024² canvas uses about 80 MiB for pixel state, or 128 MiB with material channels. The limit is 16 megapixels. The parser also bounds nested repeats and estimated rendering work.

## Releases

Run `cargo test --release --locked` for the CLI behaviour tests. To publish, update the package version in Cargo.toml and Cargo.lock, then push a matching tag such as `v1.2` for `1.2.0`. The [release workflow](.github/workflows/release.yml) tests each native build, renders a painting from the packaged examples and publishes archives with SHA-256 checksums.

## Dependency licenses

Nighthawk includes the unmodified [Mixbox 2.0 Rust crate](https://github.com/scrtwpns/mixbox) by Sarka Sochorova and Ondrej Jamriska, © 2022 Secret Weapons. Mixbox is licensed under [Creative Commons Attribution-NonCommercial 4.0](https://creativecommons.org/licenses/by-nc/4.0/). Use these builds for non-commercial purposes. For commercial licensing, contact [Secret Weapons](mailto:mixbox@scrtwpns.com). See the [full Mixbox license](LICENSES/Mixbox-2.0.0.txt) from [upstream](https://github.com/scrtwpns/mixbox/blob/a1bdb75a668f638ba066aa74bfd32809ed7fef45/LICENSE).

Each platform archive includes `THIRD-PARTY-NOTICES.txt` with the Cargo dependency notices for that build. The [v1.0 notices bundle](https://github.com/Southclaws/nighthawk/releases/download/v1.0/nighthawk-v1.0-notices.zip) also includes the Rust standard library notices and the full Mixbox license. The release workflow includes these files under `LICENSES/` in v1.1 and later builds.

These licenses apply to their respective dependencies only.
