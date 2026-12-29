# Painting examples

## With just the executable

Run these commands in an empty directory. The starter, Sea mist, is a
tile of broad oils over a dark ground. Compare the broken crests in the
colour image with the raised strokes in the relief map.

    nighthawk init
    nighthawk check study.nh
    nighthawk render study.nh -o sea.png --height relief.png --lit lit.png

For a single dry stroke, save this as rim.nh beside the starter palette.

    nighthawk 1.2
    seed 42
    fill petrol
    brush broad width 115
    load chalk 1
    contact 0.9 -> 0.28
    contact across 1 0.22
    opacity 0.85 -> 0.35
    stroke 85 410 0.5 -> 360 352 1 -> 900 438 0.34


Run nighthawk render rim.nh -o rim.png. Swap the two values after
contact across to move the solid edge underneath. Leave load at 1
for reach. To flatten the relief, put volume 0.1 after load.

## With the examples directory

The release archive and source tree contain the same editable studies.
Run from their root with nighthawk on PATH. In an extracted archive you
can use ./nighthawk or .\nighthawk.exe instead. Keep the matching TOML.

    nighthawk render examples/marks/contact.nh -c examples/marks/oils.toml -o contact.png

Substitute any of these filenames for contact.nh in the same directory.

- contact.nh compares a fixed touch, a fading pull and a broken glaze.
- tips.nh presses each footprint twice. Add --lit tips-lit.png for the knife lip.
- blend.nh drags dry paint across stripes. Compare the last two rows for grain.
- arcs.nh layers thin lines over a dim halo. Try --scale 2 --size 840.
- headland.nh scatters pines along a cliff. Add --section water to isolate the sea.
- soundings.nh reflects a ferry with clipped stamps. Try fewer wavelets.

## Landscapes and tileable materials

For haze, gradients and layered reflections, change the soften radius in
Lochan. Save the script to repaint. Stop with Ctrl-C.

    nighthawk render examples/lochan.nh -c examples/lochan.toml --watch -o lochan.png

For sun-bleached cloth, vary the width of a band in Sirocco. Compare
maps/height.png and maps/roughness.png with the relief of the actual
brush strokes. Each pigment carries its own material values.

    nighthawk render examples/tiles/sirocco.nh -c examples/tiles/sirocco.toml -o cloth.png --height fibres.png --material maps

For worn brass and patina, inspect the height, roughness and metal tables
in examples/meridian.toml. Use a separate directory for these channels.

    nighthawk render examples/meridian.nh -c examples/meridian.toml -o brass.png --material brass-maps
