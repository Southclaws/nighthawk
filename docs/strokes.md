# Stroke language

Write one instruction per line in a UTF-8 .nh file. Names are case-sensitive.
Whitespace separates tokens, including the -> arrow. A # starts a comment.
Coordinates are pixels from the top left, increasing right and down. Positions
can be fractional or outside the canvas. Amounts and pressures range from 0 to 1.

    nighthawk 1.1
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

    nighthawk 1.1
Optional first instruction. Use this for new paintings. Without it, or with
nighthawk 1.0, a script uses the original shared random sequence. Adding
the header to an old painting changes its brushwork. Compare a copy first.
Both modes accept the new tools in this build.

    nighthawk 1.1.1
Include a patch number to request a minimum build. For example, use 1.1.1
for mix pick or fade pick. It gives exactly the same random sequence as
1.1. Builds from 1.1.1 onward report the required and running versions
when a script asks for a newer build. Older releases reject three-part
headers as unsupported. Preview builds accept their target patch.

In 1.1 each mark gets randomness from its tokens, seed, enclosing repeats
and group calls. Whitespace, comments, palette RGB values and unrelated
marks leave its random choices alone. Identical instructions in one scope
are numbered in order. Inserting another identical one can shift them.
Brush load, pickup, wet paint and pressure still carry between strokes.
Reload for independent marks and dry the underpainting to prevent pickup.

    seed N
Optional unsigned 64-bit integer before any painting commands. Default 0. Controls
brush variation, grain, scatter and jitter. Keep it fixed while comparing edits.

    brush NAME [width PIXELS]
Select a clean brush. Selecting even the same brush discards its paint.
Pressure and angle defaults persist across brush changes. Override width
for this selection only, in 1..1024 pixels. Bristle count stays fixed.
Widening a sparse brush leaves more space between hairs.

    load PIGMENT AMOUNT
    load pick(NAME NAME ...) AMOUNT
Set every bristle's pigment and fill fraction. Restores flow, ends smudging
and cancels any fade. Load 1 for body, about 0.3 for broken coverage. Each
bristle depletes and can carry colour from wet paint. After brush, choose
load, smudge or soften before the first stroke. Inside a repeat, try
load pick(petrol lagoon lagoon) 1 for twice the chance of lagoon.

Separate names with spaces. Each pick chooses one pigment and its material
values for the entire brush. In 1.1 mode, load, mix and fade make independent
seeded choices. Put the instruction inside a repeat to pick on each pass.

    glaze STRENGTH
After loading, limit opacity per pixel for each stroke. A retraced path
builds up to this limit. Separate strokes layer. Use load 1 then glaze 0.2
over dry paint for even shade. The brush keeps its load, ignores grain
and adds no relief. Pressure and tip density still affect coverage. Mix
and fade still work. A new load, brush, smudge or soften ends glazing.

    soften STRENGTH
Select a clean brush and use strokes to blur colour and material values
inside its footprint, even after dry 1. Wider brushes reach farther.
The touched film binds dry and brush relief stays in place. Use 0 for
no effect. Load again to paint. For example, lose part of a hard edge
with brush broad width 96, then soften 0.8, then stroke along the edge.

    clip [ragged PIXELS] X Y -> X Y -> X Y [-> ...]
    clip off
Tape off everything outside a polygon. Use at least three corners. Closing
is automatic. Ragged varies the edge by up to the given distance. The
shape follows group and repeat transforms and wraps on a tile. It limits
deposition, pickup and softening until replaced or cleared. Dry still
acts on the whole painting. For a chipped plate with a thin shadow try

    clip ragged 3 80 60 -> 480 60 -> 480 360 -> 92 391
    brush broad
    load lagoon 1
    stroke 0 158 1 -> 580 174 1
    dry 1
    load petrol 1
    glaze 0.24
    line 0 62 -> 600 62
    clip off

    mix PIGMENT FRACTION
    mix pick(NAME NAME ...) FRACTION
Blend the given fraction into each bristle using Mixbox. 0.25 adds one part
new colour to three parts current colour. Preserves remaining quantity
and any ongoing fade. Requires a loaded brush. From 1.1.1, try
mix pick(ochre mineral) 0.2 to vary the tint while keeping the same base.

    fade PIGMENT DISTANCE
    fade pick(NAME NAME ...) DISTANCE
Gradually mix the loaded bristles toward a palette pigment over a positive
distance in pixels. For example, load petrol 1 then fade foam 400 for a
pale tail. Each tip advances while on the canvas. A lifted brush pauses
the fade. Clumped tufts change at different rates. The fade continues
across strokes until the distance runs out. A new fade starts from the
current mixture. It adds no paint and does not restore flow. A short
drying_distance or low capacity may stop the mark before it reaches the
target. Wet pickup can still change the colour along the way.

From 1.1.1, fade pick(lagoon foam foam) 400 chooses one target for the
whole fade, even across strokes. This example uses the init palette.

    nighthawk 1.1.1
    seed 42
    brush broad width 100
    repeat 8 offset 0 120 {
        load pick(petrol pine) 1
        mix pick(ochre mineral) 0.2
        fade pick(lagoon foam foam) 400
        stroke 80 80 -> 920 80
    }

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
interpolate between points. Include pressure to specify angle. Moving to
a new stroke consumes no paint. Zero-length paths give a warning and are
skipped. A painting still needs at least one usable mark.

    line X Y [P [ANGLE]] -> X Y [P [ANGLE]] [-> ...]
    stroke closed X Y -> X Y -> X Y [-> ...]
    line closed X Y -> X Y -> X Y [-> ...]
Use line for sharp corners. Add closed after either command to return
to the first point. Give three or more points and omit the repeated
start. Curves share the tangent at the join. Long paths still deplete.
Use glaze on a dense brush for an even ring.

    dot X Y [P]
Stamp a round impression with diameter equal to brush width times pressure.
A stamp has no travel, so it advances neither fade nor brush drying.

    define NAME {
        ...instructions...
    }
    NAME at X Y
Declare a group at top level before using it. The body is expanded and
checked when called. Its coordinates are relative to the placement.
Brush and clip state carry out of the group. For example

    define stud {
        brush scrape width 32
        load foam 1
        dot 0 0 1
    }
    repeat 12 turn 30 about 512 512 {
        stud at 512 160
    }

    dry FRACTION
Bind this fraction of the canvas film into the background. At 1 later
strokes cover it without picking it up. Brush state is unchanged. The
canvas only dries on request.

    rewet FRACTION
Restore this fraction of lost brush flow without adding pigment. At 1 the
remaining paint flows freely. Reload an exhausted brush. Brush flow decays
with travel in contact with the canvas when drying_distance is positive.

    repeat N [offset DX DY] [scatter SX SY] [jitter J] [turn DEGREES about X Y] {
        ...instructions...
    }
Use each option at most once. Keep { at the end of the header and } alone
on a line. Offset accumulates from zero. Scatter shifts the whole group
randomly by up to SX and SY on each axis. Jitter moves each point by up to
J on each axis. All three are in pixels. Nested offsets and variation add.
Turn rotates each successive copy clockwise around a pivot, starting
at zero. Offset and scatter translate the rotated copy in parent axes.
State carries through iterations and out of the block. Load inside for
fresh copies, before for fading copies.

Limits include 1..10000 repeats per block, 12 levels of nesting including groups, 500000
expanded tokens and a work budget based on bristle travel, dot size,
clip area and drying passes at design resolution.
Reduce repeats, bristle counts or full-canvas drying passes if check rejects
the estimated cost. Numeric stroke parameters must be finite and within
±100000, apart from the seed.
