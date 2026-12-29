# Art direction in TOML

By default painting commands read nighthawk.toml in the working directory.
Use -c PATH for another file. Keep an artist-supplied config fixed unless
asked to adjust it. Use nighthawk init study for a complete editable pair.
Here is a smaller valid example.

    [canvas]
    width = 1024
    height = 1024
    ground = "#18313D"
    grain = 0.38
    wrap = true

    [medium]
    wetness = 0.8
    thickness = 0.9
    viscosity = 0.74
    pickup = 0.23
    drying_distance = 640
    coagulation = 0.6

    [palette]
    petrol = "#1B3A40"
    lagoon = "#466C66"
    foam = "#89A499"

    [brushes.broad]
    width = 240
    bristles = 670
    spread = 0.14
    stiffness = 0.42
    capacity = 0.95
    clumping = 0.55
    wobble = 0.51
    softness = 0.8

    [brushes.scrape]
    width = 144
    bristles = 301
    spread = 0.16
    stiffness = 0.87
    capacity = 0.72

Unknown fields fail validation. Include the sections above and at least one
brush and pigment. Names use ASCII letters, digits, hyphens or underscores.
Colours are quoted sRGB #RRGGBB. Except where stated, controls range from
0 to 1 inclusive. Only fields marked optional may be
omitted. For a new palette, inspect and swatches show the available names,
colour mixtures and brush handling.

Canvas
  width, height   Positive integer pixels, at most 16777216 pixels total.
  ground          Opaque starting colour.
  grain           Surface texture. Higher values break up sparse marks.
                  With contact below 1, try 0.3–0.5 for dry brushing.
                  At 0 the paper is smooth.
  tooth_scale     Optional, 0.25..8, default 1. Sets the size of the fibres,
                  knots and broader patches revealed by contact below 1.
                  Try 0.7 for fine paper or 2 for coarse canvas. The field
                  follows the seed and canvas coordinates, wraps on tiles
                  and scales with --scale. Full contact keeps the old grain.
  wrap            Optional boolean, default false. True wraps bristles on
                  both axes, false clips at the boundary.

Medium
  wetness         How strongly newly laid paint mixes on the surface.
  thickness       Body, coverage and deposited relief.
  viscosity       Higher values slow depletion and colour pickup.
  pickup          How much wet colour transfers into passing bristles.
                  At zero, smudge cannot lift paint.
  drying_distance Optional, default 0. Positive pixels of brush travel
                  for flow to halve. Zero disables decay, depletion still applies.
  coagulation     Optional, default 0. Makes drier tufts skip and leave gaps.

Each brushes.NAME
  width           Nominal pixels, 0.01..1024. Pressure and rotation change the print.
  bristles        Integer 1..4096. More hairs fill gaps and cost more to render.
  spread          Splay and drift of the tips.
  stiffness       Higher values reduce backward bend.
  capacity        Greater than 0, at most 1. Higher lasts longer.
                  A wide, high capacity brush carries smudges farther.
  clumping        Optional, default 0. Groups hairs into uneven tufts.
  wobble          Optional, default 0. Adds seeded movement, rotation and
                  pressure changes. Keep low for planes and straight cuts.
  softness        Optional, default 0. A flat edge at 0 rounds into a
                  feathered mop at 1. Soft tips trail turns and catch in
                  patches. Allow space around the start and end of the
                  path. Try 0.15 for streaks or 0.9 with 6–10 bristles
                  per pixel of width for soft, overlapping sweeps.
  footprint       Optional string. "classic" uses the original swept head.
                  "flat" is a thin rectangle, "square" has equal sides,
                  "angled" has a slanted edge and "knife" tapers to a point.
                  These shapes apply to dab and moving bristles. Dot stays round.
  leading         Optional, default 0. Chip the forward edge of the tip.
  trailing        Optional, default 0. Chip the back edge independently.
  gaps            Optional, default 0. Leave clusters of hairs missing at
                  fixed positions across the head. Try 0.3 for a worn brush.
                  These three settings range from 0 to 1. A classic brush
                  with chipped edges or gaps uses the shaped head for strokes.
  linear          Optional boolean, default false. With a 1.2 header, widths
                  up to 1 design pixel use linear coverage and widths from 1
                  to 3 ease into classic spread. Earlier scripts switch at 1.
                  Set true to use linear coverage at all widths. It follows
                  width × pressure, with fractional coverage at each edge.
                  Use low spread, angle 0, wobble 0 and 24 or more bristles
                  for a fine, continuous line.

Example knife to append to a palette

    [brushes.blade]
    footprint = "knife"
    width = 96
    bristles = 330
    stiffness = 0.92
    spread = 0.04
    capacity = 1
    leading = 0.08
    trailing = 0.5
    gaps = 0.1


## Optional material channels

Add up to six tables to the same TOML. Use one value per pigment from
0 to 1. The special key ground is the starting value on bare canvas.
Unlisted values default to zero. Use distinct names for the canvas
ground and any pigment if they need different values.

    [material.height]
    ground = 0.25
    petrol = 0.1
    lagoon = 0.55
    foam = 0.78

    [material.roughness]
    ground = 0.8
    petrol = 0.65
    lagoon = 0.35
    foam = 0.6

    [material.metal]
    lagoon = 1

Channel names become PNG filenames. Use at most 128 ASCII letters,
digits, underscores or hyphens, distinct ignoring case. Use similar
tables for emission masks, rust or any other scalar property. Each
value rides with the pigment through mixing, fades, pickup, smudging,
glazes and drying. Scalar mixtures are linear. Colour uses Mixbox.
Use render --material maps to write all configured channels in one pass.
