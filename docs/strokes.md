# Stroke language

Write one instruction per line in a UTF-8 .nh file. Names are case-sensitive.
Whitespace separates tokens, including the -> arrow. A # starts a comment.
Coordinates are pixels from the top left, increasing right and down. Positions
can be fractional or outside the canvas. Amounts and pressures range from 0 to 1.

    nighthawk 1.2
    seed 42
    brush broad
    repeat 6 offset 172 0 scatter 12 35 jitter 22 {
        load petrol 1
        mix lagoon 0.34
        stroke 42 -70 0.7 -16 -> 86 493 1 20 -> 67 1100 0.62
    }
    dry 0.85
    brush scrape
    load foam 1
    contact 0.8 -> 0.28
    angle 28
    pressure 0.65
    stroke 70 360 -> 412 575 -> 769 721
    rewet 0.7
    stroke 593 113 -> 970 361

This example uses the init palette. Adapt names and positions using inspect.
Include at least one painted mark. A fill counts as a mark.

    nighthawk 1.2
Optional first instruction. Use 1.2 for the new painting and composition tools. It keeps
the 1.1 random sequence. Without a header, or with
nighthawk 1.0, a script uses the original shared random sequence. Adding
the header to an old painting changes its brushwork. Compare a copy first.
Both modes accept the new tools in this build.

    nighthawk 1.1.1
Include a patch number to request a minimum build. For example, use 1.1.1
for mix pick or fade pick. It gives exactly the same random sequence as
1.1. Builds from 1.1.1 onward report the required and running versions
when a script asks for a newer build. Older releases reject three-part
headers as unsupported.

From 1.1 each mark gets randomness from its tokens, seed, enclosing repeats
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
for this selection only, in 0.01..1024 pixels. Bristle count stays fixed.
Widening a sparse brush leaves more space between hairs.
In 1.2 scripts, width follows pressure linearly through one design pixel.
Between 1 and 3 pixels, the brush eases into its usual spread. Set linear
= true on a brush to keep the linear response at every width. Older
headers and unversioned scripts retain classic spread from 1 pixel up.
See guide config.

    load PIGMENT AMOUNT
    load pick(NAME NAME ...) AMOUNT
Set every bristle's pigment and fill fraction. Restores flow, ends smudging
and cancels any fade. Load 1 for body, about 0.3 for broken coverage. Each
bristle depletes and can carry colour from wet paint. After brush, choose
load, smudge or soften before the first stroke. Inside a repeat, try
load pick(petrol lagoon lagoon) 1 for twice the chance of lagoon.

Separate names with spaces. Each pick chooses one pigment and its material
values for the entire brush. From 1.1, load, mix and fade make independent
seeded choices. Put the instruction inside a repeat to pick on each pass.

    volume MULTIPLIER
    pickup FRACTION
Use after load for ordinary paint. Volume scales the new paint relief
from 0 (flat) to 4, default 1. Pickup controls how much mobile pigment
each bristle takes from wet paint, from 0 (clean) to 1 (maximum). Wet
films still mix at the point of contact. Use dry 1 for a clean overlay.
A new load resets volume to 1 and pickup to the medium setting.
Glaze stays flat and carries no pigment away. For a faint raised stroke
use ordinary paint with opacity 0.25, volume 1.5 and pickup 0.

    opacity STRENGTH
    opacity START -> END
    contact STRENGTH
    contact START -> END
    contact across LEFT RIGHT
From 1.2. Use after load, in either order. Each ranges from 0 to 1 and
defaults to 1. A new load or brush resets both. Mix, fade, dry, glaze
and rewet keep the settings. Use a constant 0 to skip the stroke.

Opacity limits how much one stroke covers each pixel. At 0.5, even a
dense pull of black over dry white leaves at least half the white showing.
Retracing within the same stroke respects the limit. Separate strokes
build up colour. Positive opacity keeps the brush relief and paint supply.
For independent control over brightness, try opacity 0.1 -> 0.95 with
constant pressure. The ramp restarts on each stroke or line. It follows
the path from first to last point, weighting segments by the distance
between their endpoints. A stationary impression uses the start value.

Contact sets how far the bristles reach into the canvas tooth. At 1 the
brush paints as before. Try 0.8 for mostly solid edges, 0.55 for mottled
paint or 0.35 for broken highlights. Gaps leave colour, material and
relief underneath untouched. Pressure, grain and tip density affect how
many gaps remain. Contact is not a percentage of pixels.

For a sunlit rim over a broken underside, paint from left to right with
contact across 1 0.25. The first number controls the left side as you
travel along the stroke (the upper edge when moving right). The second
controls the right side. Swap the numbers to swap edges. The in-between
values multiply the contact setting along the path, even on a glaze.
A dab reads left to right across the rotated tip. A dot uses its local
horizontal axis. Use contact across 1 1 to clear the bias. Reloading
resets both the lateral and lengthwise settings.

Use a contact ramp to change the gaps over the same travel as the opacity
ramp. Each line or stroke restarts both ramps, including on a glaze. A dot
or dab uses the start value. Keep load high for a long trail. Try this
for a cloud that breaks into flecks at the far end.

    brush broad width 86
    load foam 1
    contact 0.82 -> 0.28
    contact across 1 0.38
    opacity 0.7 -> 0.15
    volume 0.2
    stroke 80 350 0.8 -> 480 310 1 -> 920 365 0.8

Try a long dry brush pass with the init palette. Keep load high for reach.

    nighthawk 1.2
    seed 42
    brush broad width 115
    load chalk 1
    opacity 0.65
    contact 0.35
    stroke 85 410 0.5 -> 360 352 1 -> 900 438 0.34

    glaze STRENGTH
After loading, limit opacity per pixel for each stroke. A retraced path
builds up to this limit. Separate strokes layer. Use load 1 then glaze 0.2
over dry paint for even shade. The brush keeps its load and adds no relief.
For a broken film add contact 0.45. At full contact a glaze ignores grain.
Opacity multiplies glaze strength. Pressure and tip density still affect coverage. Mix
and fade still work. A new load, brush, smudge or soften ends glazing.

    soften STRENGTH
Select a clean brush and use strokes to blur colour and material values
inside its footprint, even after dry 1. Wider brushes reach farther.
The touched film binds dry and brush relief stays in place. Use 0 for
no effect. Load again to paint. For example, lose part of a hard edge
with brush broad width 96, then soften 0.8, then stroke along the edge.

    soften STRENGTH [radius PIXELS] [falloff FRACTION]
Adding either option switches to a smooth round tool. Width times pressure
sets its diameter. Radius sets the blur distance independently (0.01..1024
design pixels, rounded to at least one rendered pixel). Without radius,
use 5.5% of the brush width with a minimum of one design pixel. Falloff
sets the fraction of the brush radius that feathers inward. At 0 the
edge is sharp. At 1 only the centre gets full strength. Default 0.

    brush broad width 600
    soften 0.8 radius 35 falloff 0.9
    line -50 240 1 -> 1100 240 1

A single continuous pass takes the strongest touch at each point. It
can sample beyond the brush rim but excludes paint outside active clips.
The filter approximates a Gaussian with three box passes. Dot and dab
use a smooth disc, regardless of bristles. Omit both options to retain
the original brush texture and width-dependent blur.

    blend PICKUP distance PIXELS grain PRESERVATION
Drag visible colour and material values in the direction of a stroke or
line. Start inside the source colour. Works across dry paint, binds wet
paint where touched and leaves physical relief in place. Pickup (0..1)
limits the transferred colour. Distance is the positive travel over which
each bristle replaces half its sample. Higher grain preservation (0..1)
leaves more of the underlying colour in the hollows. Tips carry between
strokes. Repeat blend to clear them or load to resume painting. For example

    dry 1
    brush broad width 70
    blend 0.75 distance 64 grain 0.6
    stroke 235 360 0.7 -> 488 347 1 -> 731 388 0.2

    clip [ragged PIXELS] X Y -> X Y -> X Y [-> ...]
    clip push [ragged PIXELS] X Y -> X Y -> X Y [-> ...]
    clip pop
    clip off
Tape off everything outside a polygon. Use at least three corners. Closing
is automatic. Ragged varies the edge by up to the given distance. The
shape follows group and repeat transforms and wraps on a tile. It limits
deposition, pickup and softening until replaced or cleared. Use clip push
to intersect another polygon with the active mask. Clip pop restores the
parent. Clip off clears only the current level. Balance every push with
a pop, up to eight levels deep. Dry still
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

    dab X Y [P [ANGLE]]
Press the selected tip once. At zero degrees the width runs horizontally
and the leading edge points up. Positive angles rotate clockwise. Angle
and pressure fall back to their current defaults. Reloading the tip keeps
its missing clusters. Try dab 200 300 0.8 -20 with a knife or angled tip.

    fill PIGMENT [opacity FRACTION]
    fill A X Y -> B X Y [opacity FRACTION]
Fill the active clip or the whole canvas without selecting a brush.
The gradient runs from pigment A at the first point to B at the second,
holding the endpoint colours beyond them. Both forms are dry, flat and
independent of brush state. They blend RGB and material values linearly,
leaving existing physical relief in place. Use load and mix for wet
pigment mixtures. Coordinates follow group transforms.

    layer NAME [scope ID] [opacity FRACTION] {
        ...instructions...
    }
    stamp NAME [flip-x] [flip-y] [scale SX SY] [rotate DEGREES] [about X Y] [offset DX DY] [opacity FRACTION]
A top-level layer starts on transparent canvas with the same grain.
It appears once where defined. Set layer opacity 0 to save a hidden
source. Each stamp copies the original layer with independent opacity.
Opacity defaults to 1. Layer boundaries reset brush, angle, pressure and
clip. Close nested clips before crossing a boundary. Mask the source
with a clip inside the layer, or put a clip around a stamp to mask
only the copy. Layers can stamp earlier layers. Names must be unique.

With stable randomness, a layer inherits the surrounding random sequence.
Renaming it and updating stamp references preserves the brushwork. Moving
strokes into a layer keeps their random choices, but a transparent ground
and dry compositing can change the result. To give a layer independent
randomness, write layer mountains scope distant { and keep the scope ID
when renaming it.

    nighthawk 1.2
    fill petrol 0 0 -> foam 0 540
    layer mountains {
        clip ragged 3 -1 530 -> 351 188 -> 862 530
        fill lagoon 0 188 -> petrol 0 530
    }
    clip -1 540 -> 1025 540 -> 1025 1025 -> -1 1025
    stamp mountains flip-y about 0 540 opacity 0.65
    clip off

Use each stamp option at most once. For water, stamp one complete
reflection, then clip narrow patches of it and stamp the same source
again with small offsets. Put the copies inside one layer and set its
opacity once to avoid darkening overlaps. The compiler and renderer
count only the intersection of the clip bounding boxes for each copy.

Flip and scale about the pivot, rotate clockwise, then translate. The
pivot defaults to 0 0. Use positive scale factors. Coordinates outside
the source are transparent unless wrap is enabled. Stamps interpolate
colour, alpha and material together. Relief adds at the same opacity.
Compositing binds paint where it lands. Wet exchange stays inside the
layer. Keep layers for isolated effects and reusable silhouettes. Use
sections when strokes need to pick up paint from the earlier composition.

    let NAME = NUMBER
    let NAME = (EXPRESSION)
Bind a numeric value for the rest of this block. Groups and nested
blocks can read outer names. Inner values stay local. Use letters,
digits and underscores in names. Write arithmetic as one token inside
parentheses with no spaces. Use + - * / and parentheses, round(VALUE)
for integer repeat counts, and rand(LOW..HIGH) for a fresh seeded value.
Refer to $name to reuse a sampled value. Inside repeat, $index counts
from zero and $progress goes from 0 to 1 (0 for a single copy). They
describe iteration order, independent of random placement along a path.

    let y = 320
    repeat 12 offset 75 0 {
        let h = rand(30..120)
        brush broad width ($h*0.24)
        load petrol 1
        mix foam ($progress*0.6)
        line 50 $y 1 -> 50 ($y-$h) 0.03
    }

    define NAME [PARAM ...] {
        ...instructions...
    }
    NAME at X Y [VALUE ...] [scale SX SY]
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

Pass one token per parameter, in order. Refer to each with a dollar sign
as a separate token. Scale uses positive factors along the local axes and
transforms paths, clips, dots and dabs. A travelling brush keeps its own
width. Pass a width parameter to resize it too.

    define petal colour size {
        brush broad width $size
        load $colour 1
        dab 0 0 1 -32
    }
    petal at 120 250 foam 96 scale 1.4 0.6

    section NAME {
        ...instructions...
    }
Use unique names at the top level. Select a brush in each section.
Section boundaries reset the brush, pressure, angle and clip, and leave
the painted surface in place. Close nested clips before the boundary.
Check lists section names. Use render FILE.nh --section NAME or
who FILE.nh X Y --section NAME to replay just that section on the configured
ground. The whole script is checked. A blend or glaze can look different
in isolation because the earlier paint is absent.

    dry FRACTION
Bind this fraction of the canvas film into the background. At 1 later
strokes cover it without picking it up. Brush state is unchanged. The
canvas only dries on request.

    rewet FRACTION
Restore this fraction of lost brush flow without adding pigment. At 1 the
remaining paint flows freely. Reload an exhausted brush. Brush flow decays
with travel in contact with the canvas when drying_distance is positive.

    repeat N [offset DX DY] [scatter SX SY] [jitter J] [turn DEGREES about X Y] [along X Y -> X Y ...] {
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

Replace scatter with ellipse RX RY to sample uniformly inside an ellipse
with those radii. Put along last to pick a random origin along a polyline
weighted by segment length. Combine both to scatter near a trail.
Use rand(MIN..MAX) as one numeric token, with no spaces, for a seeded
uniform choice on each expansion. MIN is inclusive and MAX is exclusive.
Passing a random argument to a group samples it once for that call.

    repeat 32 ellipse 12 6 along 30 115 -> 310 142 -> 716 76 {
        brush scrape width rand(8..38)
        load foam rand(0.5..1)
        angle rand(-40..40)
        pressure rand(0.3..0.9)
        dab 0 0
    }

Limits include 1..10000 repeats per block, 12 levels of nesting including groups, 500000
expanded tokens and a work budget based on bristle travel, dot size,
clip area, softening, clipped fills and stamps, and full-canvas drying passes at design resolution.
Layers together may cover up to 32 megapixels at both design and render
size. Count one canvas per layer, including hidden layers.
Reduce repeats, bristle counts or full-canvas drying passes if check rejects
the estimated cost. Numeric stroke parameters must be finite and within
±100000, apart from the seed.
