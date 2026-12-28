use crate::{
    config::{Brush, Medium},
    paint::{Painting, Pigment, mix},
    script::{Ink, Point, Stroke},
};
use glam::Vec2;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

const STEP: f32 = 0.82;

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
struct Tuft<const N: usize> {
    root: f32,
    lag: f32,
    grip: f32,
    hairs: Vec<Hair<N>>,
}

pub struct Tool<const N: usize> {
    brush: Brush,
    tufts: Vec<Tuft<N>>,
    mobility: f32,
    mode: Mode<N>,
    glaze: Option<f32>,
    scale: f32,
    rng: ChaCha8Rng,
}

enum Mode<const N: usize> {
    Paint,
    Fade(Pigment<N>),
    Soften(f32),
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

impl<const N: usize> Tool<N> {
    pub fn new(brush: Brush, rng: &mut ChaCha8Rng, scale: f32) -> Self {
        let mut rng = ChaCha8Rng::from_rng(rng);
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
            brush,
            tufts,
            mobility: 1.,
            mode: Mode::Paint,
            glaze: None,
            scale,
            rng,
        }
    }

    pub fn load(&mut self, ink: &Ink, amount: f32) {
        let pigment = Pigment::from_ink(ink);
        self.glaze = None;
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

    pub fn glaze(&mut self, amount: f32) {
        self.glaze = Some(amount);
    }

    pub fn soften(&mut self, amount: f32) {
        self.smudge();
        self.mode = Mode::Soften(amount);
    }

    pub fn smudge(&mut self) {
        self.glaze = None;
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
        self.glaze.is_some() || matches!(self.mode, Mode::Soften(_))
    }

    pub fn stroke(&mut self, canvas: &mut Painting<N>, m: &Medium, stroke: &Stroke) {
        let path = &stroke.points;
        let seed = stroke.seed.unwrap_or_else(|| self.rng.random());
        if matches!(self.mode, Mode::Soften(0.)) {
            return;
        }
        if let Mode::Soften(_) = self.mode {
            canvas.begin_soften();
        }
        if path.len() == 1 {
            self.dot(canvas, m, path[0]);
        } else {
            self.trace(canvas, m, stroke, seed);
        }
        if let Mode::Soften(strength) = self.mode {
            canvas.finish_soften(strength, self.brush.width);
        }
    }

    // A single round impression. Visit the disk once rather than approximating
    // a dot with a tiny path that depends on sampling direction.
    fn dot(&mut self, canvas: &mut Painting<N>, m: &Medium, p: Point) {
        if p.pressure == 0. {
            return;
        }
        let radius = (self.brush.width * p.pressure * 0.5).max(0.5);
        let reach = radius.ceil() as i32;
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
                let edge = (radius + 0.5 - delta.length()).clamp(0., 1.);
                if edge <= 0. {
                    continue;
                }
                let h = &mut hairs[index % count];
                index += 1;
                let contact = p.pressure.sqrt() * 1.35 * edge;
                canvas.contact(p.pos + delta, |px, w| match self.mode {
                    Mode::Smudge => px.smudge(h, m, contact, w, release),
                    Mode::Soften(_) => px.mark_soft(contact, w),
                    _ => px.deposit(h, m, contact, w, self.mobility, self.glaze),
                });
            }
        }
    }

    fn trace(&mut self, canvas: &mut Painting<N>, m: &Medium, stroke: &Stroke, seed: u32) {
        let path = &stroke.points;
        // Sample a Catmull-Rom path at roughly one pixel intervals. Carry distance
        // across segment boundaries so adding a waypoint doesn't leave a blob.
        let decay = if m.drying_distance > 0.
            && !matches!(self.mode, Mode::Smudge | Mode::Soften(_))
            && self.glaze.is_none()
        {
            (-STEP / m.drying_distance).exp2()
        } else {
            1.
        };
        let mut next = 0.;
        let mut distance = 0.;
        let mut previous = path[0].pos;
        let mut heading = Vec2::ZERO;
        let response = STEP / (STEP + self.brush.width * 0.43 * self.brush.softness.powi(3));
        for i in 0..path.len() - 1 {
            let a = if i == 0 && stroke.closed {
                path[path.len() - 2].pos
            } else {
                path[i.saturating_sub(1)].pos
            };
            let b = path[i];
            let c = path[i + 1];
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
                let delta = pos - previous;
                let len = delta.length();
                let dir = delta.normalize_or_zero();
                while next < len {
                    let u = (j as f32 - 1. + next / len) / steps as f32;
                    let p = b.pressure + (c.pressure - b.pressure) * u;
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
        }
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
        let radius = b.width * 0.5 * (0.07 + 1.09 * pressure) * (1. + b.spread * pressure);
        let center = point.pos + dir.perp() * b.wobble * sway * radius * 0.26;
        let axis = dir.rotate(Vec2::from_angle(
            point.angle + b.wobble * (0.76 * rock + 0.22 * sway),
        ));
        let bend = (1. - b.stiffness) * pressure;
        let mobility = self.mobility;
        let smudge = matches!(self.mode, Mode::Smudge | Mode::Soften(_));
        // Large, absorbent tips carry wet pigment farther before releasing it.
        let release = STEP / (4. * self.scale + 0.5 * b.width * b.capacity);
        let depletion = (0.12 + 0.88 * pressure) * (1.15 - 0.5 * m.viscosity)
            / (1350. * b.capacity * self.scale);
        let mut touched = false;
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
                let (pos, contact) = if b.softness > 0. {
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
                if matches!(self.mode, Mode::Soften(_)) {
                    canvas.contact(pos, |px, w| px.mark_soft(contact, w));
                } else if smudge {
                    canvas.contact(pos, |px, weight| px.smudge(h, m, contact, weight, release));
                } else if canvas.contact(pos, |px, weight| {
                    px.deposit(h, m, contact, weight, mobility, self.glaze)
                }) {
                    touched = true;
                    if self.glaze.is_none() {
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
