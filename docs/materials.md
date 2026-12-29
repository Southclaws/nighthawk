# Materials and export

Run these commands in a fresh directory with nighthawk on PATH.

    nighthawk init
    nighthawk inspect
    nighthawk swatches -o swatches.png
    nighthawk check study.nh
    nighthawk render study.nh -o colour.png --height height.png --lit preview.png

The starter is Sea mist, a tile painted with broad oils. Try lowering the
first contact setting to expose more of the ground. Run nighthawk guide
examples for other styles and their matching palettes.

For an existing config, skip init. Make a starter from its own names and dimensions.

    nighthawk inspect -c palette.toml --example > first.nh
    nighthawk check -c palette.toml first.nh
    nighthawk render -c palette.toml first.nh -o first.png

Use -c PATH on each painting command to work with another config. Check, who
and render accept - for stdin. Check validates names, ranges, stroke state
and work limits. It does not read masks or write images. Correct the reported
file and line before rendering. Failures exit nonzero and write to stderr.
Rendering reports saved paths and dimensions on stdout. Create output
directories first and use distinct paths. Existing PNGs can be overwritten.

Read the swatch matrix by row and column for equal mixtures. Below it,
each brush shows a pressure ramp, low load and a wet crossing. View the
actual PNGs to judge coverage. Keep the binary, config, script and seed
together for exact replay. Rebuilds can change floating-point rounding.

How to paint a surface
  Start with a broad ground. Keep nearby colours close in value for tiles.
  Reload inside a repeat to keep coverage. Use scatter for grouped accents
  and jitter for movement within them. Dry before adding clean edges.
  For long broken marks keep load at 1, then try contact 0.35. Lower
  opacity to soften the colour while keeping the same brush relief.
  Add glaze for a film without relief. Contact also breaks up a glaze.
  Low load catches high ridges but runs out faster. Rewet restores flow
  while a fresh load replenishes pigment and resets opacity and contact.
  Dark muddy crossings often need dry 1 or less pickup.
  For a visible mixture, keep the first stroke wet. Try the next colour at
  half load, then smudge across their boundary. Start each pull in the
  colour you want to carry. Wipe with smudge before reversing direction.
  For a tinted tail use fade with a pale pigment. Lower load or faster
  drying reveals the ground without changing the pigment itself.
  Bark works well with long vertical pulls and interrupted light edges.
  For foliage, vary pressure and layer short angled pulls in loose groups.
  For cut stone, use a stiff dense brush, low wobble and separate strokes
  for the faces. Taper one end to zero to make a triangular facet.

## Inspect a mark

Run check to list layers and sections. Add --section NAME to render or who to
start one section on the configured ground. Other sections do not paint.
Earlier layers remain available for stamps.
Use a full render to check interactions with underlying colours. For an
isolated branch or cliff, select a section, then use --crop for detail.

    nighthawk who study.nh 512 300
    nighthawk render study.nh --until 12 --crop 384 172 256 256 -o detail.png
    nighthawk render study.nh --scale 0.5 -o draft.png
    nighthawk render study.nh --scale 2 -o final.png

Who replays the original canvas before masking. It lists strokes that
worked the pixel, including overpainted marks, in paint order. It gives
1-based source lines and expanded stroke numbers, plus the outer call
line for a group. A transformed copy reports the stamp line. An untouched
pixel reports ground.

  --until LINE    Render through this source line. The full script is checked.
                  Playback stops at the first later operation. Use a closing
                  brace to include every repeat. Group calls count as one line.
  --scale FACTOR  Repaint at 0.25 to 4 times the dimensions. Brush widths,
                  bristle counts, distances and geometry scale together.
                  Fine grain and individual hairs may change. Scaled canvases
                  still need to fit the 16 megapixel limit.
  --crop X Y W H  Export only this rectangle in scaled pixels. The rest of
                  the painting still contributes to pickup and wet blending.

## Repaint while editing

    nighthawk render study.nh --watch -o live.png
    nighthawk render study.nh --watch --checkpoint 120 -o live.png

Save the .nh file to repaint. Stop with Ctrl-C. The first render saves one
in-memory snapshot before the last quarter of the marks (at most 500 marks
left to replay). Use --checkpoint LINE to keep the state through a specific
line instead. Pick the closing brace before the part you plan to edit.
A change before the checkpoint triggers a full repaint. The CLI checks
the expanded instructions, seed and need for canvas tooth before reuse.
Invalid edits print a diagnostic and keep the last successful PNGs.

Watch mode takes extra memory for the wet canvas and brush. It accepts a
regular file. Restart to pick up a new TOML, mask or scale. For a large
painting, try --scale 0.5 while adjusting composition.

## PNG outputs

  -o FILE         Unlit RGB colour, default painting.png. Use as albedo.
  --material DIR  Create DIR and write NAME.png for every [material.NAME]
                  as 16-bit grayscale data. Read as linear values in a shader.
                  See guide config. With a height table choose a different
                  path for paint relief, such as --height relief.png.
  --height FILE   8-bit grayscale paint buildup, black where untouched.
                  This measures brush relief, not the geometry of the subject.
  --lit FILE      Side-lit preview of the paint, including wet highlights.
  --size N        Downsample all outputs to a maximum edge of N pixels.
                  No upscaling. Simulation still runs at full canvas size.
  --mask FILE     Full-canvas PNG of UV islands. White keeps, black hides.
                  Brightness times alpha sets colour and preview alpha and
                  scales height and material channels. Supply the original
                  canvas size. Masks scale with --scale and apply before
                  --crop, then --size runs last.
                  Pickup can cross islands. No automatic unwrapping or padding.

For tiling, use wrap = true and extend the path past the edge in unwrapped
coordinates. On a 1024-wide tile, x=970 to x=1080 continues at x=0.
Inspect a 2×2 repeat for hard seams and conspicuous recurring marks.
For UVs, provide a filled mask, not a wireframe. Review albedo, relief and
lit preview separately. Keep source files alongside your exports.

The CPU renderer approximates oils with Mixbox pigment mixing. A 1024²
canvas uses about 72 MiB of pixel state, or 120 MiB with material
channels. Softening uses extra scratch space for the stroke footprint. Mixbox is distributed under
CC BY-NC 4.0 for non-commercial use. See github.com/scrtwpns/mixbox.
