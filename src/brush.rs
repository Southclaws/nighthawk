use crate::{
    config::{Brush, Footprint, Medium},
    paint::{Deposition, DrySample, Painting, Pigment, mix},
    script::{Ink, Point, Stroke},
};
use glam::{Mat2, Vec2};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

const STEP: f32 = 0.82;

#[derive(Clone)]
pub struct Hair<const N: usize> {
    offset: f32,
    lag: f32,
    flexibility: f32,
    pub load: f32,
    pub color: Pigment<N>,
    pub carried_height: f32,
    fade_left: f32,
}

impl<const N: usize> Hair<N> {
    fn advance_fade(&mut self, target: &Pigment<N>, rate: f32) {
        if self.fade_left <= 0. {
            return;
        }

        let fraction = if self.fade_left <= STEP {
            1.
        } else {
            (rate * STEP / self.fade_left).min(1.)
        };
        mix(&mut self.color, target, fraction);
        self.fade_left -= STEP;
    }
}

// A small tuft shares a root, bends together and skips as a unit.
#[derive(Clone)]
struct Tuft<const N: usize> {
    root: f32,
    lag: f32,
    grip: f32,
    hairs: Vec<Hair<N>>,
}

#[derive(Clone)]
pub struct Tool<const N: usize> {
    brush: Brush,
    linear_weight: f32,
    tufts: Vec<Tuft<N>>,
    mobility: f32,
    mode: Mode<N>,
    pub deposition: Deposition,
    scale: f32,
    rng: ChaCha8Rng,
    tip_seed: u32,
}

#[derive(Clone)]
enum Mode<const N: usize> {
    Paint,
    Fade(Pigment<N>),
    Soften(f32, Option<(f32, f32)>),
    Blend {
        pickup: f32,
        refresh: f32,
        grain: f32,
        tips: Vec<Option<DrySample<N>>>,
    },
    Smudge,
}

// Smooth variation at a spatial scale, independent of the number of path points.
fn noise(seed: u32, x: f32) -> f32 {
    let sample = |i: u32| {
        let mut h = i.wrapping_add(seed).wrapping_mul(0x9e3779b9);
        h = (h ^ (h >> 16)).wrapping_mul(0x85ebca6b);
        (h ^ (h >> 13)) as f32 * (2. / u32::MAX as f32) - 1.
    };
    let i = x.floor() as i32 as u32;
    let t = x - x.floor();
    let a = sample(i);
    a + (sample(i.wrapping_add(1)) - a) * t * t * (3. - 2. * t)
}

pub fn patch(seed: u32, p: Vec2) -> f32 {
    let row = p.y.floor() as i32 as u32;
    let t = p.y - p.y.floor();
    let a = noise(seed ^ row.wrapping_mul(0x51e273bd), p.x);
    let b = noise(seed ^ row.wrapping_add(1).wrapping_mul(0x51e273bd), p.x);
    a + (b - a) * t * t * (3. - 2. * t)
}

// Cross-section of the head at lateral coordinate u in [-1, 1].
// Presses and travelling hairs use the same chipped edges and missing tufts.
fn profile(b: Brush, seed: u32, u: f32) -> Option<(f32, f32)> {
    if b.gaps > 0. && noise(seed, u * 16.) < 1.6 * b.gaps - 1. {
        return None;
    }
    let (back, front) = match b.footprint {
        Footprint::Classic => {
            let half = 0.23 + b.softness * ((1. - u * u).max(0.).sqrt() - 0.23);
            (-half, half)
        }
        Footprint::Flat => (-0.28, 0.28),
        Footprint::Square => (-1., 1.),
        Footprint::Angled => (0.42 * u - 0.32, 0.42 * u + 0.32),
        Footprint::Knife => (-0.38 + 0.42 * u, 0.14 - 0.1 * u),
    };
    let chip =
        |id| (0.5 + 0.32 * noise(id, u * 8.) + 0.18 * noise(!id, u * 37.)) * (front - back) * 0.58;
    let lo = back + b.trailing * chip(seed ^ 0x2547);
    let hi = front - b.leading * chip(seed ^ 0xa13f);
    (hi > lo).then_some((lo, hi))
}

impl<const N: usize> Tool<N> {
    pub fn new(brush: Brush, linear_weight: f32, rng: &mut ChaCha8Rng, scale: f32) -> Self {
        let mut rng = ChaCha8Rng::from_rng(rng);
        let tip_seed = rng.clone().random();
        let mut tufts = vec![];
        let count = brush.bristles;
        let tuft_size = (brush.width.sqrt() * 0.95).clamp(2., 11.) * count as f32 / brush.width;
        let mut start = 0;
        while start < count {
            let size = (tuft_size * rng.random_range(0.45..1.65)).round() as usize;
            let end = (start + size.max(1)).min(count);
            let root = (start + end) as f32 / count as f32 - 1.;
            let hairs = (start..end)
                .map(|i| {
                    let offset = 2. * (i as f32 + rng.random::<f32>()) / count as f32 - 1.;
                    Hair {
                        offset,
                        lag: rng.random_range(-0.5..0.5),
                        flexibility: rng.random_range(0.55..1.12),
                        load: 0.,
                        color: Pigment::empty(),
                        carried_height: 0.,
                        fade_left: 0.,
                    }
                })
                .collect();
            tufts.push(Tuft {
                root,
                hairs,
                lag: rng.random_range(-1.0..1.0),
                grip: rng.random_range(0.55..1.25),
            });
            start = end;
        }
        Self {
            tip_seed,
            brush,
            linear_weight,
            tufts,
            mobility: 1.,
            mode: Mode::Paint,
            deposition: Deposition::default(),
            scale,
            rng,
        }
    }

    pub fn load(&mut self, ink: &Ink, amount: f32) {
        let pigment = Pigment::from_ink(ink);
        self.deposition = Deposition::default();
        self.mode = Mode::Paint;
        self.mobility = 1.;
        for tuft in &mut self.tufts {
            for h in &mut tuft.hairs {
                h.load = amount;
                h.color = pigment;
            }
        }
    }

    pub fn fade(&mut self, ink: &Ink, distance: f32) {
        self.mode = Mode::Fade(Pigment::from_ink(ink));
        for tuft in &mut self.tufts {
            for h in &mut tuft.hairs {
                h.fade_left = distance;
            }
        }
    }

    pub fn soften(&mut self, amount: f32, options: Option<(f32, f32)>) {
        self.smudge();
        self.mode = Mode::Soften(amount, options);
    }

    pub fn blend(&mut self, pickup: f32, distance: f32, grain: f32) {
        self.smudge();
        self.mode = Mode::Blend {
            pickup,
            refresh: 1. - (-STEP / distance).exp2(),
            grain,
            tips: vec![None; self.brush.bristles],
        };
    }

    pub fn smudge(&mut self) {
        self.deposition = Deposition::default();
        self.mode = Mode::Smudge;
        self.mobility = 1.;
        for tuft in &mut self.tufts {
            for h in &mut tuft.hairs {
                h.load = 0.;
                h.carried_height = 0.;
            }
        }
    }

    pub fn mix(&mut self, ink: &Ink, amount: f32) {
        let pigment = Pigment::from_ink(ink);
        for tuft in &mut self.tufts {
            for h in &mut tuft.hairs {
                mix(&mut h.color, &pigment, amount);
            }
        }
    }

    pub fn rewet(&mut self, amount: f32) {
        self.mobility += (1. - self.mobility) * amount;
    }

    pub fn needs_coverage(&self) -> bool {
        self.linear_weight > 0.
            || self.deposition.needs_coverage()
            || matches!(self.mode, Mode::Soften(..) | Mode::Blend { .. })
    }

    pub fn stroke(&mut self, canvas: &mut Painting<N>, m: &Medium, stroke: &Stroke) {
        let path = &stroke.points;
        let seed = stroke.seed.unwrap_or_else(|| self.rng.random());
        if matches!(
            self.mode,
            Mode::Soften(0., _) | Mode::Blend { pickup: 0., .. }
        ) || (self.deposition.opacity == 0. && self.deposition.opacity_end == 0.)
            || self.deposition.across == Vec2::ZERO
            || (self.deposition.contact == 0.
                && (self.deposition.contact_end == 0. || path.len() == 1))
        {
            return;
        }
        if let Mode::Soften(..) = self.mode {
            canvas.begin_soften();
        }
        if path.len() == 1 {
            self.impression(canvas, m, path[0], stroke.dab, stroke.axes);
        } else {
            self.trace(canvas, m, stroke, seed);
        }
        if let Mode::Soften(strength, opts) = self.mode {
            if let Some((radius, _)) = opts {
                canvas.soften_area(strength, radius);
            } else {
                canvas.finish_soften(strength, self.brush.width);
            }
        }
    }

    fn impression(
        &mut self,
        canvas: &mut Painting<N>,
        m: &Medium,
        p: Point,
        dab: bool,
        axes: Mat2,
    ) {
        if p.pressure == 0. {
            return;
        }
        let radius = (self.brush.width * p.pressure * 0.5).max(0.5);
        let inverse = axes.inverse();
        let extent = (axes.x_axis.abs() + axes.y_axis.abs()).max_element();
        let reach = ((radius + 0.5) * extent).ceil() as i32;
        let release = STEP / (4. * self.scale + 0.5 * self.brush.width * self.brush.capacity);
        let mut hairs = self
            .tufts
            .iter_mut()
            .flat_map(|tuft| &mut tuft.hairs)
            .collect::<Vec<_>>();
        let count = hairs.len();
        let mut index = 0;
        for y in -reach..=reach {
            for x in -reach..=reach {
                let delta = Vec2::new(x as f32, y as f32);
                let local = inverse * delta;
                if let Mode::Soften(_, Some((_, falloff))) = self.mode {
                    let amount =
                        crate::paint::soften::feather(radius - local.length(), falloff * radius);
                    if amount > 0. {
                        canvas.contact(p.pos + delta, |px, w, _| px.mark_feather(amount * w));
                    }
                    continue;
                }
                let edge = if dab {
                    let across = local.x;
                    let u = (across / radius).clamp(-1., 1.);
                    let Some((lo, hi)) = profile(self.brush, self.tip_seed, u) else {
                        continue;
                    };
                    let depth = -local.y;
                    let inset = (radius - across.abs())
                        .min(depth - lo * radius)
                        .min(hi * radius - depth);
                    index = ((u + 1.) * 0.5 * count as f32) as usize;
                    index = index.min(count - 1);
                    let mut strength = (inset + 0.5).clamp(0., 1.);
                    if self.brush.footprint == Footprint::Knife {
                        let lip = (hi * radius - depth) / (1.5 * self.scale);
                        strength *= 0.72 + 1.7 * (1. - lip.abs()).max(0.);
                    } else {
                        let fibre = noise(self.tip_seed, u * 38.);
                        strength *= 0.88 + 0.28 * fibre;
                    }
                    strength
                } else {
                    (radius + 0.5 - local.length()).clamp(0., 1.)
                };
                if edge <= 0. {
                    continue;
                }
                let h = &mut hairs[index % count];
                index += 1;
                let contact = p.pressure.sqrt() * 1.35 * edge;
                canvas.contact(p.pos + delta, |px, w, _| match self.mode {
                    Mode::Smudge => px.smudge(h, m, contact, w, release),
                    Mode::Soften(..) => px.mark_soft(contact, w),
                    _ => {
                        let mut settings = self.deposition;
                        if settings.across != Vec2::ONE {
                            settings = settings.at_width(local.x, radius);
                        }
                        px.deposit(h, m, contact, w, self.mobility, settings)
                    }
                });
            }
        }
    }

    fn trace(&mut self, canvas: &mut Painting<N>, m: &Medium, stroke: &Stroke, seed: u32) {
        let path = &stroke.points;
        // Sample a Catmull-Rom path at roughly one pixel intervals. Carry distance
        // across segment boundaries so adding a waypoint doesn't leave a blob.
        let decay = if m.drying_distance > 0.
            && !matches!(self.mode, Mode::Smudge | Mode::Soften(..))
            && self.deposition.glaze.is_none()
        {
            (-STEP / m.drying_distance).exp2()
        } else {
            1.
        };
        let mut next = 0.;
        let mut distance = 0.;
        let initial = self.deposition;
        let ramp = initial.opacity != initial.opacity_end || initial.contact != initial.contact_end;
        let total: f32 = path.windows(2).map(|p| p[0].pos.distance(p[1].pos)).sum();
        let mut along = 0.;
        let mut previous = path[0].pos;
        let mut heading = Vec2::ZERO;
        let mut from_radius = path[0].pressure * self.brush.width * 0.5;
        let response = STEP / (STEP + self.brush.width * 0.43 * self.brush.softness.powi(3));
        for i in 0..path.len() - 1 {
            let a = if i == 0 && stroke.closed {
                path[path.len() - 2].pos
            } else {
                path[i.saturating_sub(1)].pos
            };
            let b = path[i];
            let c = path[i + 1];
            let span = b.pos.distance(c.pos);
            let d = if i + 2 == path.len() && stroke.closed {
                path[1].pos
            } else {
                path[(i + 2).min(path.len() - 1)].pos
            };
            let tangent_a = if stroke.straight {
                c.pos - b.pos
            } else {
                (c.pos - a) * 0.5
            };
            let tangent_b = if stroke.straight {
                c.pos - b.pos
            } else {
                (d - b.pos) * 0.5
            };
            let steps = ((b.pos.distance(c.pos) + tangent_a.length() + tangent_b.length()) / 3.)
                .ceil()
                .max(1.) as usize;
            for j in 1..=steps {
                let t = j as f32 / steps as f32;
                let pos = b.pos
                    + (c.pos - b.pos) * (t * t * (3. - 2. * t))
                    + tangent_a * (t * (1. - t) * (1. - t))
                    - tangent_b * (t * t * (1. - t));
                if let Mode::Soften(_, Some((_, falloff))) = self.mode {
                    let radius =
                        (b.pressure + (c.pressure - b.pressure) * t) * self.brush.width * 0.5;
                    if j == steps || previous.distance(pos) >= radius.max(4.) * 0.5 {
                        canvas.sweep(previous, pos, from_radius, radius, falloff);
                        previous = pos;
                        from_radius = radius;
                    }
                    continue;
                }
                let delta = pos - previous;
                let len = delta.length();
                let dir = delta.normalize_or_zero();
                while next < len {
                    let u = (j as f32 - 1. + next / len) / steps as f32;
                    let p = b.pressure + (c.pressure - b.pressure) * u;
                    if ramp {
                        let t = ((along + span * u) / total).clamp(0., 1.);
                        self.deposition.opacity =
                            initial.opacity + (initial.opacity_end - initial.opacity) * t;
                        self.deposition.contact =
                            initial.contact + (initial.contact_end - initial.contact) * t;
                    }
                    if p > 0. {
                        let point = Point {
                            pos: previous + dir * next,
                            pressure: p,
                            angle: b.angle + (c.angle - b.angle) * u,
                        };
                        // Soft tips trail a turn instead of spinning around the handle.
                        if heading == Vec2::ZERO || response == 1. {
                            heading = dir;
                        } else {
                            let turn = heading.angle_to(dir) * response;
                            heading = heading.rotate(Vec2::from_angle(turn)).normalize();
                        }
                        if self.dab(canvas, m, point, heading, seed, distance) {
                            self.mobility *= decay;
                        }
                    }
                    distance += STEP;
                    next += STEP;
                }
                next -= len;
                previous = pos;
            }
            along += span;
        }
        self.deposition = initial;
    }

    fn dab(
        &mut self,
        canvas: &mut Painting<N>,
        m: &Medium,
        point: Point,
        dir: Vec2,
        seed: u32,
        distance: f32,
    ) -> bool {
        let b = self.brush;
        let travel = distance / (18. * self.scale + b.width * 0.65);
        let sway = noise(seed, travel);
        let rock = noise(seed ^ 0x51e2, travel * 0.69);
        let pressure = (point.pressure
            * (1.
                + b.wobble
                    * (0.21 * noise(seed ^ 0x3b27, travel * 1.4)
                        + 0.075 * noise(seed ^ 0xac98, travel * 4.3))))
        .clamp(0., 1.);
        let fine_radius = b.width * 0.5 * point.pressure;
        let classic_radius = b.width * 0.5 * (0.07 + 1.09 * pressure) * (1. + b.spread * pressure);
        let radius = fine_radius * self.linear_weight + classic_radius * (1. - self.linear_weight);
        let center = point.pos + dir.perp() * b.wobble * sway * radius * 0.26;
        let axis = dir.rotate(Vec2::from_angle(
            point.angle + b.wobble * (0.76 * rock + 0.22 * sway),
        ));
        let bend = (1. - b.stiffness) * pressure;
        let mobility = self.mobility;
        let smudge = matches!(
            self.mode,
            Mode::Smudge | Mode::Soften(..) | Mode::Blend { .. }
        );
        // Large, absorbent tips carry wet pigment farther before releasing it.
        let release = STEP / (4. * self.scale + 0.5 * b.width * b.capacity);
        let depletion = (0.12 + 0.88 * pressure) * (1.15 - 0.5 * m.viscosity)
            / (1350. * b.capacity * self.scale);
        let mut touched = false;
        let mut tip_index = 0;
        for (index, tuft) in self.tufts.iter_mut().enumerate() {
            let id = seed ^ ((index as u32).wrapping_mul(0x9e3779b9));
            let drift = noise(id ^ 0x272b, travel * 2.6);
            let drag = noise(id ^ 0xfe23, travel * 6.8);
            let squeeze = b.clumping * (0.84 - 0.32 * pressure + 0.16 * drift);
            let pull = b.spread * b.clumping * (0.23 * drift + 0.07 * drag);
            let grip = 1. + b.clumping * (tuft.grip - 1. + 0.29 * drag);
            // Tightly gripped tufts hold their original colour for longer.
            let fade_rate = 1. + b.clumping * (0.9 - tuft.grip) * 2.;
            let lag = b.clumping * tuft.lag * 0.15 - bend * 0.15;
            for h in &mut tuft.hairs {
                // Loose tips on a loaded brush feather the gaps between tufts.
                let tip = tip_index;
                tip_index += 1;
                let slip = noise(id ^ h.flexibility.to_bits(), travel * 3.8);
                // In smudge mode load is collected film mass, not brush fullness.
                let fill = if smudge { 0.5 } else { h.load };
                let fullness = mobility * fill;
                let free = 1. - b.clumping * (1. - 0.6 * mobility * fill);
                let stray = b.spread * free * slip * 0.28;
                let body = fullness * m.thickness;
                let gather = ((tuft.root - h.offset) * squeeze + pull) * (1. - 0.78 * body);
                let lateral = radius * (h.offset + gather + stray);
                let rake = h.lag - h.offset * h.offset * 0.65;
                let depth = b.width * (lag + rake * (0.12 + b.spread * 0.45));
                let pos = center + axis.perp() * lateral + axis * depth;
                let crust = m.coagulation * (1. - fullness);
                let contact =
                    pressure.sqrt() * 1.19 * h.flexibility * grip - crust * (0.38 - 0.53 * drag);
                let (pos, contact) =
                    if b.footprint != Footprint::Classic || b.gaps + b.leading + b.trailing > 0. {
                        let Some((back, front)) = profile(b, self.tip_seed, h.offset) else {
                            continue;
                        };
                        let depth = back + (front - back) * (h.lag + 0.5);
                        (
                            center + axis.perp() * lateral + axis * radius * depth,
                            contact,
                        )
                    } else if b.softness > 0. {
                        // Spread the tips over a rounded footprint, unloading the rim.
                        let chord = 1. - h.offset * h.offset;
                        let z = 2. * h.lag * chord.sqrt();
                        let tip = center + axis.perp() * lateral + axis * radius * (z + lag);
                        let pos = pos.lerp(tip, b.softness);
                        let feather = ((chord - z * z) * 1.35).clamp(0., 1.);
                        // Adjacent tips catch and release together over patches of paper.
                        let rough = 0.64 * patch(seed, pos / (13. * self.scale))
                            + 0.38 * patch(seed ^ 0xb176, pos / (3.7 * self.scale));
                        let strength =
                            feather * (0.84 + 0.24 * drift) + rough * 0.42 * (0.32 + feather);
                        (pos, contact * (1. + b.softness * (strength - 1.)))
                    } else {
                        (pos, contact)
                    };
                if let Mode::Blend {
                    pickup,
                    refresh,
                    grain,
                    tips,
                } = &mut self.mode
                {
                    if contact <= 0. {
                        continue;
                    }
                    let carried = &mut tips[tip];
                    let mut sample: Option<DrySample<N>> = None;
                    let mut total = 0.;
                    canvas.contact(pos, |px, w, _| {
                        let (source, hit) = px.drag(*carried, *pickup * contact.min(1.), *grain, w);
                        total += w;
                        if let Some(avg) = &mut sample {
                            avg.gather(source, w / total);
                        } else {
                            sample = Some(source);
                        }
                        hit
                    });
                    if let Some(source) = sample {
                        if let Some(paint) = carried {
                            paint.gather(source, *refresh);
                        } else {
                            *carried = Some(source);
                        }
                    }
                } else if matches!(self.mode, Mode::Soften(..)) {
                    canvas.contact(pos, |px, w, _| px.mark_soft(contact, w));
                } else if smudge {
                    canvas.contact(pos, |px, weight, _| {
                        px.smudge(h, m, contact, weight, release)
                    });
                } else if canvas.contact(pos, |px, weight, sample| {
                    let mut layer = self.deposition;
                    if layer.across != Vec2::ONE {
                        layer = layer.at_width((sample - center).dot(dir.perp()), radius);
                    }
                    if self.linear_weight > 0. {
                        // Fraction of a pixel crossed by the strip. Cap the whole
                        // stroke so adding bristles cannot thicken a fine line.
                        let offset = (sample - center).dot(dir.perp()).abs();
                        let strip = (radius + 0.5 - offset).clamp(0., 1.).min(2. * radius);
                        let coverage = strip * self.linear_weight + (1. - self.linear_weight);
                        if coverage <= 0. {
                            return false;
                        }
                        layer.opacity *= coverage;
                        layer.area = coverage;
                    }
                    px.deposit(h, m, contact, weight, mobility, layer)
                }) {
                    touched = true;
                    if self.deposition.glaze.is_none() {
                        h.load =
                            (h.load - depletion * (1.9 - h.flexibility) * mobility * grip).max(0.);
                    }
                    if let Mode::Fade(target) = &self.mode {
                        h.advance_fade(target, fade_rate);
                    }
                }
            }
        }
        touched
    }
}
