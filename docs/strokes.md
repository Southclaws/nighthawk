# Stroke language

Write one instruction per line in a UTF-8 .nh file. Names are case-sensitive.
Whitespace separates tokens, including the -> arrow. A # starts a comment.
Coordinates are pixels from the top left, increasing right and down. Positions
can be fractional or outside the canvas. Amounts and pressures range from 0 to 1.

    seed 42
    brush broad
    repeat 6 offset 172 0 scatter 12 35 jitter 22 {
        load petrol 1
        mix lagoon 0.34
        stroke 42 -70 0.7 -16 -> 86 493 1 20 -> 67 1100 0.62
    }
    dry 0.85
    brush scrape
    load foam 0.55
    angle 28
    pressure 0.65
    stroke 70 360 -> 412 575 -> 769 721
    rewet 0.7
    stroke 593 113 -> 970 361

This example uses the init palette. Adapt names and positions using inspect.
Use at least one stroke. These are all instructions.

    seed N
Optional unsigned 64-bit integer, first instruction only. Default 0. Controls
brush variation, grain, scatter and jitter. Keep it fixed while comparing edits.

    brush NAME
Select a clean brush. Selecting even the same brush discards its paint.
Pressure and angle defaults persist across brush changes.

    load PIGMENT AMOUNT
Set every bristle's pigment and fill fraction. Restores flow, ends smudging
and cancels any fade. Load 1 for body, about 0.3 for broken coverage. Each
bristle depletes and can carry colour from wet paint. After brush, choose
load or smudge before the first stroke.

    mix PIGMENT FRACTION
Blend the given fraction into each bristle using Mixbox. 0.25 adds one part
new colour to three parts current colour. Preserves remaining quantity
and any ongoing fade. Requires a loaded brush.

    fade PIGMENT DISTANCE
Gradually mix the loaded bristles toward a palette pigment over a positive
distance in pixels. For example, load petrol 1 then fade foam 400 for a
pale tail. Each tip advances while on the canvas. A lifted brush pauses
the fade. Clumped tufts change at different rates. The fade continues
across strokes until the distance runs out. A new fade starts from the
current mixture. It adds no paint and does not restore flow. A short
drying_distance or low capacity may stop the mark before it reaches the
target. Wet pickup can still change the colour along the way.

    smudge
Clean the selected brush and switch to moving wet paint. Use ordinary
stroke lines to pick up pigment and relief and drag them along the path.
Carried paint can mark bare canvas and persists into the next stroke.
Use smudge again to wipe the brush, or load to resume painting. Clean
tips leave dried layers alone. With wetness or pickup at zero a clean
brush collects nothing. Brush drying_distance applies to loaded strokes.
The mix, fade and rewet commands require a fresh load after smudge.

Try this with the init palette. Compare with dry 1 before smudge.

    brush broad
    load petrol 1
    stroke 300 140 -> 300 870
    load foam 1
    stroke 620 140 -> 620 870
    smudge
    stroke 260 420 0.7 -> 490 550 1 -> 811 460 0.5

    pressure P
Set default pressure, initially 0.7. More pressure broadens the mark and
increases contact. Zero lifts the brush.

    angle DEGREES
Set default clockwise rotation relative to travel, initially 0. At 0 the
wide face crosses the path. At 90 the edge leads. Negative angles work.
Round, soft brushes turn gradually and show less change in line width.

    stroke X Y [P [ANGLE]] -> X Y [P [ANGLE]] [-> ...]
Give at least two points with nonzero travel. Two points make a straight
path. More give a smooth curve through the points that can overshoot bends.
Optional pressure and angle override defaults at that point only. Both
interpolate between points. Include pressure to specify angle. Use separate
strokes for sharp corners. Moving to a new stroke consumes no paint.

    dry FRACTION
Bind this fraction of the canvas film into the background. At 1 later
strokes cover it without picking it up. Brush state is unchanged. The
canvas only dries on request.

    rewet FRACTION
Restore this fraction of lost brush flow without adding pigment. At 1 the
remaining paint flows freely. Reload an exhausted brush. Brush flow decays
with travel in contact with the canvas when drying_distance is positive.

    repeat N [offset DX DY] [scatter SX SY] [jitter J] {
        ...instructions...
    }
Use each option at most once. Keep { at the end of the header and } alone
on a line. Offset accumulates from zero. Scatter shifts the whole group
randomly by up to SX and SY on each axis. Jitter moves each point by up to
J on each axis. All three are in pixels. Nested offsets and variation add.
State carries through iterations and out of the block. Load inside for
fresh copies, before for fading copies.

Limits include 1..10000 repeats per block, 12 levels of nesting, 250000
expanded tokens and a work budget based on bristle travel and drying passes.
Reduce repeats, bristle counts or full-canvas drying passes if check rejects
the estimated cost. Numeric stroke parameters must be finite and within
±100000, apart from the seed.
