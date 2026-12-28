# Materials and export

Run these commands in a fresh directory with nighthawk on PATH.

    nighthawk init
    nighthawk inspect
    nighthawk swatches -o swatches.png
    nighthawk check study.nh
    nighthawk render study.nh -o colour.png --height height.png --lit preview.png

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
  Lower the load to catch high ridges. If paint vanishes, reload or rewet.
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

    nighthawk who study.nh 512 300
    nighthawk render study.nh --until 12 --crop 384 172 256 256 -o detail.png
    nighthawk render study.nh --scale 0.5 -o draft.png
    nighthawk render study.nh --scale 2 -o final.png

Who replays the original canvas before masking. It lists strokes that
worked the pixel, including overpainted marks, in paint order. It gives
1-based source lines and expanded stroke numbers, plus the outer call
line for a group. An untouched pixel reports ground.

  --until LINE    Render through this source line. The full script is checked.
                  Playback stops at the first later operation. Use a closing
                  brace to include every repeat. Group calls count as one line.
  --scale FACTOR  Repaint at 0.25 to 4 times the dimensions. Brush widths,
                  bristle counts, distances and geometry scale together.
                  Fine grain and individual hairs may change. Scaled canvases
                  still need to fit the 16 megapixel limit.
  --crop X Y W H  Export only this rectangle in scaled pixels. The rest of
                  the painting still contributes to pickup and wet blending.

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
