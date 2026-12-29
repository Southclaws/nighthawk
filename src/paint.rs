mod composite;
pub mod soften;
#[cfg(target_arch = "wasm32")]
mod web;

use crate::{
    brush::{Hair, Tool, patch},
    clip::Clip,
    config::{Config, Medium, rgb},
    script::{Ink, Location, Op, Program},
};
use glam::{Affine2, Vec2, Vec3};
use image::{GrayImage, Luma, Rgb, RgbImage};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::{collections::HashMap, sync::Arc};

// Compile away the extra channels for colour-only renders.
#[derive(Clone, Copy)]
pub struct Pigment<const N: usize> {
    latent: [f32; mixbox::LATENT_SIZE],
    channels: [f32; N],
}

impl<const N: usize> Pigment<N> {
    pub fn empty() -> Self {
        Self {
            latent: [0.; mixbox::LATENT_SIZE],
            channels: [0.; N],
        }
    }
    pub fn from_ink(ink: &Ink) -> Self {
        Self {
            latent: mixbox::rgb_to_latent(&ink.rgb),
            channels: std::array::from_fn(|i| ink.channels[i]),
        }
    }
}

fn blend<const N: usize>(a: &mut [f32; N], b: &[f32; N], t: f32) {
    for (x, y) in a.iter_mut().zip(b) {
        *x += (*y - *x) * t;
    }
}

pub fn mix<const N: usize>(a: &mut Pigment<N>, b: &Pigment<N>, t: f32) {
    blend(&mut a.latent, &b.latent, t);
    blend(&mut a.channels, &b.channels, t);
}

#[derive(Clone, Copy)]
pub struct Deposition {
    pub glaze: Option<f32>,
    pub opacity: f32,
    pub opacity_end: f32,
    pub area: f32,
    pub contact: f32,
    pub contact_end: f32,
    pub across: Vec2,
    pub volume: f32,
    pub pickup: Option<f32>,
    contrast: f32,
}

impl Default for Deposition {
    fn default() -> Self {
        Self {
            glaze: None,
            opacity: 1.,
            opacity_end: 1.,
            area: 1.,
            contact: 1.,
            contact_end: 1.,
            across: Vec2::ONE,
            volume: 1.,
            pickup: None,
            contrast: 0.,
        }
    }
}

impl Deposition {
    fn set_contact(&mut self, contact: f32, end: f32, grain: f32) {
        self.contact = contact;
        self.contact_end = end;
        self.contrast = 6. * grain;
    }

    pub fn needs_coverage(self) -> bool {
        self.glaze.is_some()
            || self.opacity < 1.
            || self.opacity_end < 1.
            || self.contact < 1.
            || self.contact_end < 1.
            || self.across != Vec2::ONE
    }

    // In canvas coordinates, the positive perpendicular points to the
    // painter's right. The centre of the strip gets the mean of both edges.
    pub fn at_width(mut self, offset: f32, radius: f32) -> Self {
        let t = (0.5 + 0.5 * offset / radius).clamp(0., 1.);
        self.contact *= self.across.x + (self.across.y - self.across.x) * t;
        self
    }

    // A light touch catches only high fibres. Firmer tufts reach farther
    // into the valleys, but even a dense brush can leave the paper showing.
    fn catch(self, surface: f32, pressure: f32) -> f32 {
        let c = self.contact;
        if c == 1. {
            return 1.;
        }
        let push = 0.28 * (pressure.clamp(0., 1.) - 0.75);
        let depth = (0.5 - surface - push).clamp(0., 1.);
        (c + self.contrast * (c - depth)).clamp(0., 1.)
    }
}

// Fine fibres, small knots and broad patches in design pixels. On a tile,
// crossfade neighbouring copies of the field near the right and bottom edges.
fn surface(seed: u32, p: Vec2, size: Vec2, wrap: bool) -> f32 {
    let sample = |q: Vec2| {
        0.60 * patch(seed, q / 1.12)
            + 0.36 * patch(seed ^ 0xb01d, q / 3.1)
            + 0.30 * patch(seed ^ 0x529f, q / 9.7)
            + 0.20 * patch(seed ^ 0xda41, q / 32.)
    };
    if !wrap {
        return sample(p);
    }

    let t = ((p - size) / size.min(Vec2::splat(64.)) + 1.).max(Vec2::ZERO);
    let t = t * t * (3. - 2. * t);
    let row = |q: Vec2| {
        let a = sample(q);
        if t.x == 0. {
            return a;
        }
        a + t.x * (sample(q - Vec2::X * size.x) - a)
    };
    let a = row(p);
    if t.y == 0. {
        return a;
    }
    a + t.y * (row(p - Vec2::Y * size.y) - a)
}

#[derive(Clone, Copy)]
pub struct DrySample<const N: usize> {
    color: Vec3,
    alpha: f32,
    channels: [f32; N],
}

impl<const N: usize> DrySample<N> {
    pub fn gather(&mut self, other: Self, amount: f32) {
        self.color = self.color.lerp(other.color, amount);
        self.alpha += (other.alpha - self.alpha) * amount;
        blend(&mut self.channels, &other.channels, amount);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pixel<const N: usize> {
    base_channels: [f32; N],
    stamp: u32,
    laid: f32,
    dried: u32,
    base: Vec3,
    base_alpha: f32,
    film: Pigment<N>,
    coverage: f32,
    wet: f32,
    height: f32,
    bound_height: f32,
    tooth: f32,
    surface: f32,
}

impl<const N: usize> Pixel<N> {
    // Defer drying until the next contact. Preserve the exact order of partial
    // dry passes, but skip all remaining passes once the film has bound.
    fn catch_up(&mut self, drying: &[f32]) {
        if self.dried as usize == drying.len() {
            return;
        }
        for &n in &drying[self.dried as usize..] {
            if self.coverage == 0. {
                break;
            }
            self.dry(n);
        }
        self.dried = drying.len() as u32;
    }

    fn alpha(&self) -> f32 {
        self.base_alpha + (1. - self.base_alpha) * self.coverage
    }

    pub fn mark_feather(&mut self, amount: f32) -> bool {
        if amount <= self.laid {
            return false;
        }
        self.laid = amount;
        true
    }

    fn color(&self) -> Vec3 {
        self.base.lerp(
            Vec3::from_array(mixbox::latent_to_float_rgb(&self.film.latent)),
            self.coverage,
        )
    }

    // Bind part of the film into the base without changing the visible colour.
    fn dry(&mut self, fraction: f32) {
        if self.coverage == 0. || fraction == 0. {
            return;
        }

        let remaining = self.coverage * (1. - fraction);
        if remaining < 1. {
            let amount = (self.coverage - remaining) / (1. - remaining);
            self.base_alpha += (1. - self.base_alpha) * amount;
            blend(&mut self.base_channels, &self.film.channels, amount);
            self.base = self.base.lerp(
                Vec3::from_array(mixbox::latent_to_float_rgb(&self.film.latent)),
                amount,
            );
        }
        self.coverage = remaining;
        self.wet *= 1. - fraction;
        self.bound_height += fraction * (self.height - self.bound_height);
    }

    fn channel(&self, i: usize) -> f32 {
        self.base_channels[i] + (self.film.channels[i] - self.base_channels[i]) * self.coverage
    }

    // A stroke may contact the same pixel thousands of times. Track the
    // cumulative coverage, independently of its random seed or pigment.
    fn cover(&mut self, target: f32, weight: f32) -> f32 {
        let add = (target - self.laid).max(0.) * weight;
        self.laid += add;
        add
    }

    // A cap belongs to the whole stroke. Convert its coverage increment to
    // the opacity needed over the paint already left by earlier bristles.
    fn capped_opacity(&mut self, target: f32, weight: f32) -> f32 {
        let previous = self.laid;
        if previous >= target {
            return 0.;
        }
        self.cover(target, weight) / (1. - previous)
    }

    pub fn mark_soft(&mut self, contact: f32, weight: f32) -> bool {
        self.cover((contact * 1.5).clamp(0., 1.), weight) > 0.
    }

    // Drag the visible dry colour without levelling the relief or creating a wet film.
    pub fn drag(
        &mut self,
        carried: Option<DrySample<N>>,
        pickup: f32,
        grain: f32,
        weight: f32,
    ) -> (DrySample<N>, bool) {
        self.dry(1.);
        let sample = DrySample {
            color: self.base,
            alpha: self.base_alpha,
            channels: self.base_channels,
        };
        let Some(source) = carried else {
            return (sample, false);
        };
        let preserve = grain * (0.5 - self.surface).clamp(0., 1.);
        let amount = self.capped_opacity(pickup * (1. - preserve), weight);
        if amount <= 0. {
            return (sample, false);
        }
        self.base = self.base.lerp(source.color, amount);
        self.base_alpha += (source.alpha - self.base_alpha) * amount;
        blend(&mut self.base_channels, &source.channels, amount);
        (sample, true)
    }

    pub fn deposit(
        &mut self,
        hair: &mut Hair<N>,
        m: &Medium,
        contact: f32,
        weight: f32,
        mobility: f32,
        settings: Deposition,
    ) -> bool {
        let Some(strength) = settings.glaze else {
            return self.touch(hair, m, contact, weight, mobility, settings);
        };
        if hair.load <= 0. {
            return false;
        }
        let limit = settings.opacity * settings.catch(self.surface, contact);
        let opacity = self.capped_opacity(limit * strength * (contact * 1.4).clamp(0., 1.), weight);
        if opacity <= 0. {
            return false;
        }
        if self.wet == 0. && self.coverage > 0. {
            self.dry(1.);
        }
        let retained = self.coverage * (1. - opacity);
        mix(&mut self.film, &hair.color, opacity / (opacity + retained));
        self.coverage += (1. - self.coverage) * opacity;
        self.wet += (m.wetness * 0.5 - self.wet) * opacity;
        true
    }

    // Exchange mobile paint with a clean tip. Use a saturating coverage curve
    // so lifting a little paint from a thick pool doesn't expose white paper.
    pub fn smudge(
        &mut self,
        hair: &mut Hair<N>,
        m: &Medium,
        contact: f32,
        weight: f32,
        release: f32,
    ) -> bool {
        let flow = (contact - self.tooth).clamp(0., 1.) * weight;
        if flow == 0. || (hair.load == 0. && self.wet == 0.) {
            return false;
        }
        const FULL: f32 = 5.;
        const SATURATION: f32 = 1. - 1. / FULL;
        let mass = self.coverage / (1. - SATURATION * self.coverage);
        let lift = flow * self.wet * m.pickup * (0.55 - 0.35 * m.viscosity);
        let taken = mass * lift;
        let left = mass - taken;
        let given = (hair.load * flow * release).min((FULL - left).max(0.));
        if taken + given == 0. {
            return false;
        }

        let incoming = hair.color;
        let lifted_height = (self.height - self.bound_height) * lift;
        let deposited_height = if given > 0. {
            hair.carried_height * (given / hair.load)
        } else {
            0.
        };
        hair.carried_height += lifted_height - deposited_height;
        self.height += deposited_height - lifted_height;

        // A clean tip has no colour of its own. Pick up before changing the film.
        if hair.load == 0. {
            hair.color = self.film;
        } else if taken > 0. {
            mix(
                &mut hair.color,
                &self.film,
                taken / (hair.load - given + taken),
            );
        }
        hair.load = hair.load - given + taken;
        if given > 0. {
            let fraction = given / (left + given);
            mix(&mut self.film, &incoming, fraction);
            self.wet += (m.wetness - self.wet) * fraction;
        }
        let total = left + given;
        self.coverage = total / (1. + SATURATION * total);
        true
    }

    fn touch(
        &mut self,
        hair: &mut Hair<N>,
        m: &Medium,
        contact: f32,
        weight: f32,
        mobility: f32,
        settings: Deposition,
    ) -> bool {
        let catch = settings.catch(self.surface, contact);
        if catch == 0. {
            return false;
        }

        // A drying brush catches on earlier ridges and skips the hollows.
        let fullness = hair.load * mobility;
        let ridge = self.height / (1. + self.height);
        let bite = 0.46 * (1. - fullness) * ridge;
        let body = fullness * m.thickness;
        let flow = (contact * (1. + 0.55 * body) + bite - self.tooth * (1.65 - 1.33 * fullness))
            .clamp(0., 1.)
            * weight;
        if flow <= 0. {
            return false;
        }

        let deposit = (hair.load * 1.55).min(1.) * flow * mobility;
        let saturation = (deposit * (1. + 0.85 * body)).min(1.);
        let pickup = catch
            * self.wet
            * self.coverage
            * settings.pickup.unwrap_or(m.pickup)
            * flow
            * (1. - 0.7 * m.viscosity)
            * (0.42 - 0.36 * hair.load);
        let incoming = hair.color;
        // Exchange colour without refilling the brush from its own trail.
        if pickup > 0. && hair.load > 0. {
            mix(&mut hair.color, &self.film, pickup);
        }

        if deposit <= 0. {
            return false;
        }

        // Optical strength can change without thinning the relief or
        // altering how fast the brush runs out of paint.
        let mut opacity = saturation * (0.62 + 0.38 * m.thickness);
        if settings.needs_coverage() {
            opacity = self.capped_opacity(settings.opacity * catch, opacity);
        }

        // Dry paint stays underneath. Wet paint resists being covered and mixes.
        if self.wet == 0. && self.coverage > 0. {
            self.dry(1.);
        }
        if opacity > 0. {
            let retained = self.coverage * (1. - opacity * (1. - 0.85 * self.wet));
            mix(&mut self.film, &incoming, opacity / (opacity + retained));
            self.coverage += (1. - self.coverage) * opacity;
            self.wet += (m.wetness * mobility - self.wet) * opacity;
        }
        // Viscous paint piles up at the loaded tufts. Thin washes level out.
        let peak = (contact - 0.5).max(0.);
        self.height += settings.volume
            * settings.area
            * catch
            * deposit
            * m.thickness
            * (0.17 + 0.38 * m.viscosity * peak);
        true
    }
}

#[derive(Clone)]
pub struct Painting<const N: usize> {
    clips: Vec<Option<Clip>>,
    stamp: u32,
    track_coverage: bool,
    drying: Vec<f32>,
    soft: Option<Vec<usize>>,
    probe: Option<usize>,
    hit: bool,
    pub history: Vec<(Location, usize)>,
    width: u32,
    height: u32,
    pixels: Vec<Pixel<N>>,
    wrap: bool,
}

#[derive(Clone)]
struct Replay<const N: usize> {
    canvas: Painting<N>,
    rng: ChaCha8Rng,
    tool: Option<Tool<N>>,
    layers: HashMap<String, Arc<Vec<composite::Sample<N>>>>,
    parent: Option<(Painting<N>, String, f32)>,
}

impl<const N: usize> Replay<N> {
    fn new(c: &Config, program: &Program, scale: f32, probe: Option<usize>) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(program.seed);
        let width = c.canvas.width;
        let height = c.canvas.height;
        let base = Vec3::from_array(rgb(&c.canvas.ground).unwrap().map(|v| v as f32 / 255.));
        let ground = c.channels("ground");
        let textured = program.textured();
        let spacing = scale * c.canvas.tooth_scale;
        let size = Vec2::new(width as f32, height as f32) / spacing;
        let seed = (program.seed ^ (program.seed >> 32)) as u32;
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                let surface = if textured {
                    let p = Vec2::new(x as f32, y as f32) / spacing;
                    0.74 * surface(seed, p, size, c.canvas.wrap)
                } else {
                    0.
                };
                let (x, y) = ((x as f32 / scale) as u32, (y as f32 / scale) as u32);
                let weave = if (x % 4 < 2) ^ (y % 4 < 2) { 0.26 } else { 0. };
                let tooth = c.canvas.grain * (weave + rng.random::<f32>() * 0.88);
                Pixel {
                    base,
                    base_alpha: 1.,
                    film: Pigment::empty(),
                    base_channels: std::array::from_fn(|i| ground[i]),
                    stamp: 0,
                    laid: 0.,
                    dried: 0,
                    wet: 0.,
                    coverage: 0.,
                    height: 0.,
                    bound_height: 0.,
                    tooth,
                    surface,
                }
            })
            .collect();
        let canvas = Painting {
            width,
            height,
            pixels,
            wrap: c.canvas.wrap,
            clips: vec![None],
            stamp: 0,
            track_coverage: false,
            drying: vec![],
            soft: None,
            probe,
            hit: false,
            history: vec![],
        };
        Self {
            canvas,
            rng,
            tool: None,
            layers: HashMap::new(),
            parent: None,
        }
    }

    fn close_layer(&mut self) {
        let Some((mut canvas, name, opacity)) = self.parent.take() else {
            return;
        };
        canvas.stamp = self.canvas.stamp;
        if opacity > 0. {
            canvas.history.append(&mut self.canvas.history);
        }
        let layer = std::mem::replace(&mut self.canvas, canvas).flatten();
        self.canvas.hit = false;
        self.canvas.stamp_layer(&layer, Affine2::IDENTITY, opacity);

        self.layers.insert(name, Arc::new(layer));
    }

    fn play(&mut self, c: &Config, program: &Program, scale: f32, range: std::ops::Range<usize>) {
        let (width, height) = (c.canvas.width, c.canvas.height);
        for (line, op) in &program.ops[range] {
            let canvas = &mut self.canvas;
            let tool = &mut self.tool;
            if op.mark() {
                canvas.stamp += 1;
                canvas.hit = false;
            }
            match op {
                Op::Layer(name, opacity) => {
                    let clear = canvas.transparent();
                    self.parent = Some((std::mem::replace(canvas, clear), name.clone(), *opacity));
                }
                Op::EndLayer => {
                    self.close_layer();
                    continue;
                }
                Op::Stamp(name, inverse, opacity) => {
                    canvas.stamp_layer(&self.layers[name], *inverse, *opacity)
                }
                Op::Fill(ink, gradient, opacity) => canvas.fill(ink, gradient, *opacity),
                Op::Brush {
                    brush,
                    seed,
                    linear_weight,
                } => {
                    let mut local = seed.map(ChaCha8Rng::seed_from_u64);
                    *tool = Some(Tool::new(
                        *brush,
                        *linear_weight,
                        local.as_mut().unwrap_or(&mut self.rng),
                        scale,
                    ));
                }
                Op::Load(color, amount) => tool.as_mut().unwrap().load(color, *amount),
                Op::Mix(color, amount) => tool.as_mut().unwrap().mix(color, *amount),
                Op::Fade(color, distance) => tool.as_mut().unwrap().fade(color, *distance),
                Op::Smudge => tool.as_mut().unwrap().smudge(),
                Op::Glaze(n) => tool.as_mut().unwrap().deposition.glaze = Some(*n),
                Op::Opacity(start, end) => {
                    let layer = &mut tool.as_mut().unwrap().deposition;
                    layer.opacity = *start;
                    layer.opacity_end = *end;
                }
                Op::Volume(n) => tool.as_mut().unwrap().deposition.volume = *n,
                Op::Pickup(n) => tool.as_mut().unwrap().deposition.pickup = Some(*n),
                Op::Contact(n, end) => {
                    tool.as_mut()
                        .unwrap()
                        .deposition
                        .set_contact(*n, *end, c.canvas.grain)
                }
                Op::Across(edges) => {
                    let settings = &mut tool.as_mut().unwrap().deposition;
                    settings.across = *edges;
                    settings.contrast = 6. * c.canvas.grain;
                }
                Op::Soften(n, options) => tool.as_mut().unwrap().soften(*n, *options),
                Op::Blend {
                    pickup,
                    distance,
                    grain,
                } => tool.as_mut().unwrap().blend(*pickup, *distance, *grain),
                Op::Rewet(amount) => tool.as_mut().unwrap().rewet(*amount),
                Op::PushClip => canvas.clips.push(None),
                Op::PopClip => {
                    canvas.clips.pop();
                }
                Op::Clip(points, ragged) => {
                    *canvas.clips.last_mut().unwrap() = Clip::new(
                        points,
                        *ragged,
                        glam::IVec2::new(width as i32, height as i32),
                        canvas.wrap,
                        program.seed as u32,
                        scale,
                    );
                }
                Op::Stroke(stroke) => {
                    let brush = tool.as_mut().unwrap();
                    canvas.track_coverage = brush.needs_coverage();
                    brush.stroke(canvas, &c.medium, stroke);
                }
                Op::Dry(n) => canvas.drying.push(*n),
            }
            if op.mark() && canvas.hit {
                canvas.history.push((*line, canvas.stamp as usize));
            }
        }
    }

    fn finish(mut self) -> Painting<N> {
        self.close_layer();
        for px in &mut self.canvas.pixels {
            px.catch_up(&self.canvas.drying);
        }
        self.canvas
    }
}

impl<const N: usize> Painting<N> {
    pub fn render(c: &Config, program: &Program, scale: f32, probe: Option<usize>) -> Self {
        let mut replay = Replay::new(c, program, scale, probe);
        replay.play(c, program, scale, 0..program.ops.len());
        replay.finish()
    }

    pub fn begin_soften(&mut self) {
        self.soft = Some(Vec::new());
    }

    // Diffuse visible colour and material values locally. Read each pass
    // before writing any of it, so the direction of traversal cannot smear.
    pub fn finish_soften(&mut self, strength: f32, width: f32) {
        let touched = self.soft.take().unwrap();
        if strength == 0. {
            return;
        }
        let mut step = (width * 0.055).round().clamp(1., 128.) as i32;
        let original: Vec<_> = touched
            .iter()
            .map(|&i| {
                let px = &mut self.pixels[i];
                px.dry(1.);
                (px.base, px.base_channels, px.base_alpha)
            })
            .collect();
        let mut pass = Vec::with_capacity(touched.len());
        loop {
            for horizontal in [true, false] {
                for &i in &touched {
                    let x = (i as u32 % self.width) as i32;
                    let y = (i as u32 / self.width) as i32;
                    let center = &self.pixels[i];
                    let mut color = center.base * 2.;
                    let mut alpha = center.base_alpha * 2.;
                    let mut channels = center.base_channels.map(|v| v * 2.);
                    for offset in [-step, step] {
                        let (mut u, mut v) = if horizontal {
                            (x + offset, y)
                        } else {
                            (x, y + offset)
                        };
                        if self.wrap {
                            u = u.rem_euclid(self.width as i32);
                            v = v.rem_euclid(self.height as i32);
                        }
                        let mut sample = center;
                        if u >= 0 && u < self.width as i32 && v >= 0 && v < self.height as i32 {
                            let other = self.pixel(u as u32, v as u32);
                            if other.stamp == self.stamp && other.laid > 0. {
                                sample = other;
                            }
                        }
                        color += sample.base;
                        alpha += sample.base_alpha;
                        for (c, v) in channels.iter_mut().zip(sample.base_channels) {
                            *c += v;
                        }
                    }
                    pass.push((color * 0.25, channels.map(|v| v * 0.25), alpha * 0.25));
                }
                for (&i, (color, channels, alpha)) in touched.iter().zip(pass.drain(..)) {
                    self.pixels[i].base = color;
                    self.pixels[i].base_alpha = alpha;
                    self.pixels[i].base_channels = channels;
                }
            }
            if step == 1 {
                break;
            }
            step /= 2;
        }
        for (&i, (color, mut channels, alpha)) in touched.iter().zip(original) {
            let px = &mut self.pixels[i];
            let amount = px.laid * strength;
            px.base = color.lerp(px.base, amount);
            px.base_alpha = alpha + (px.base_alpha - alpha) * amount;
            blend(&mut channels, &px.base_channels, amount);
            px.base_channels = channels;
        }
    }

    fn mask(&self, x: i32, y: i32) -> f32 {
        self.clips
            .iter()
            .flatten()
            .map(|clip| clip.weight(x, y))
            .product()
    }

    pub fn contact(
        &mut self,
        pos: Vec2,
        mut apply: impl FnMut(&mut Pixel<N>, f32, Vec2) -> bool,
    ) -> bool {
        let mut touched = false;
        let x = pos.x.floor() as i32;
        let y = pos.y.floor() as i32;
        let f = pos - pos.floor();
        for (mut j, wy) in [(y, 1. - f.y), (y + 1, f.y)] {
            let sample_y = j as f32;
            if self.wrap {
                j = j.rem_euclid(self.height as i32);
            }
            if j < 0 || j >= self.height as i32 {
                continue;
            }
            for (mut i, wx) in [(x, 1. - f.x), (x + 1, f.x)] {
                let sample = Vec2::new(i as f32, sample_y);
                if self.wrap {
                    i = i.rem_euclid(self.width as i32);
                }
                if i < 0 || i >= self.width as i32 {
                    continue;
                }
                if wx * wy == 0. {
                    continue;
                }
                let mut weight = wx * wy;
                for mask in self.clips.iter().flatten() {
                    weight *= mask.weight(i, j);
                }
                if weight <= 0. {
                    continue;
                }
                let index = (j as u32 * self.width + i as u32) as usize;
                let px = &mut self.pixels[index];
                px.catch_up(&self.drying);
                if self.track_coverage && px.stamp != self.stamp {
                    px.stamp = self.stamp;
                    px.laid = 0.;
                }
                let fresh = px.laid == 0.;
                if apply(px, weight, sample) {
                    if self.probe == Some(index) {
                        self.hit = true;
                    }
                    if fresh && let Some(soft) = &mut self.soft {
                        soft.push(index);
                    }
                }
                touched = true;
            }
        }
        touched
    }

    fn pixel(&self, x: u32, y: u32) -> &Pixel<N> {
        &self.pixels[(y * self.width + x) as usize]
    }

    pub fn albedo(&self) -> RgbImage {
        RgbImage::from_fn(self.width, self.height, |x, y| {
            Rgb(self
                .pixel(x, y)
                .color()
                .to_array()
                .map(|v| (v * 255.).round() as u8))
        })
    }

    // Sobel slopes soften individual grain specks while retaining bristle ridges.
    pub fn lit(&self) -> RgbImage {
        let light = Vec3::new(-0.68, -0.74, 0.85).normalize();
        let half = (light + Vec3::Z).normalize();
        let edge = |v: i32, size: u32| {
            if self.wrap {
                v.rem_euclid(size as i32) as u32
            } else {
                v.clamp(0, size as i32 - 1) as u32
            }
        };
        RgbImage::from_fn(self.width, self.height, |x, y| {
            let h = |i, j| {
                let px = self.pixel(
                    edge(x as i32 + i, self.width),
                    edge(y as i32 + j, self.height),
                );
                px.height / (2. + px.height)
            };
            let mut slope = Vec2::ZERO;
            for (i, w) in [(-1, 1.), (0, 2.), (1, 1.)] {
                slope.x += w * (h(-1, i) - h(1, i));
                slope.y += w * (h(i, -1) - h(i, 1));
            }
            let n = slope.extend(1.6).normalize();
            let px = self.pixel(x, y);
            let diffuse = 1. + 0.64 * (n.dot(light) - light.z);
            let glint = (n.dot(half).max(0.).powi(28) - half.z.powf(28.)).max(0.);
            let color = px.color() * diffuse + Vec3::splat(glint * (0.08 + 0.23 * px.wet));
            Rgb(color.to_array().map(|v| (v * 255.).round() as u8))
        })
    }

    pub fn channel(&self, index: usize) -> image::ImageBuffer<Luma<u16>, Vec<u16>> {
        image::ImageBuffer::from_fn(self.width, self.height, |x, y| {
            Luma([(self.pixel(x, y).channel(index).clamp(0., 1.) * 65535.).round() as u16])
        })
    }

    pub fn relief(&self) -> GrayImage {
        GrayImage::from_fn(self.width, self.height, |x, y| {
            let h = self.pixel(x, y).height;
            Luma([(255. * h / (2. + h)).round() as u8])
        })
    }
}

// One in-memory snapshot per watch session. Configuration and scale stay
// fixed for the session. Compare expanded instructions, including random
// choices and transformed paths, before reusing any paint.
#[derive(Default)]
pub struct Checkpoint<const N: usize> {
    prefix: Vec<Op>,
    seed: u64,
    textured: bool,
    snapshot: Option<Replay<N>>,
    transparent: bool,
}

impl<const N: usize> Checkpoint<N> {
    pub fn render(
        &mut self,
        c: &Config,
        p: &Program,
        scale: f32,
        line: Option<u32>,
    ) -> (Painting<N>, usize) {
        let end = if let Some(limit) = line {
            p.through_line(limit as usize)
        } else {
            let count = p.ops.iter().filter(|(_, op)| op.mark()).count();
            let tail = count.div_ceil(4).min(500);
            p.ops
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, (_, op))| op.mark())
                .take(tail)
                .last()
                .map_or(0, |(i, _)| i)
        };
        let textured = p.textured();
        let same = self.seed == p.seed
            && self.textured == textured
            && (line.is_none() || self.prefix.len() <= end)
            && self
                .prefix
                .iter()
                .eq(p.ops.iter().take(self.prefix.len()).map(|(_, op)| op));
        let mut reused = 0;
        if !same || self.snapshot.is_none() {
            self.prefix.clear();
            self.snapshot = None;
            let mut initial = Replay::new(c, p, scale, None);
            if self.transparent {
                for pixel in &mut initial.canvas.pixels {
                    pixel.base = Vec3::ZERO;
                    pixel.base_alpha = 0.;
                }
            }

            self.snapshot = Some(initial);
            self.seed = p.seed;
            self.textured = textured;
        } else {
            reused = self.prefix.iter().filter(|op| op.mark()).count();
        }
        let state = self.snapshot.as_mut().unwrap();
        // Removing a few late marks can move the automatic boundary earlier
        // without changing a single operation in the existing snapshot.
        let end = end.max(self.prefix.len());
        let range = self.prefix.len()..end;
        state.play(c, p, scale, range.clone());
        self.prefix
            .extend(p.ops[range].iter().map(|(_, op)| op.clone()));
        let mut current = state.clone();
        current.play(c, p, scale, end..p.ops.len());
        (current.finish(), reused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_a_layer_mid_stroke_sequence_matches_a_fresh_painting() {
        let c = Config::parse(
            r##"
[canvas]
width = 100
height = 60
ground = "#eeeeee"
grain = 0.45
[medium]
wetness = 1
thickness = 1
pickup = 0.8
viscosity = 0.3
[palette]
blue = "#153283"
amber = "#ffaa00"
[material.height]
blue = 0.1
amber = 0.9
[brushes.tip]
width = 19
bristles = 47
capacity = 0.36
spread = 0.2
stiffness = 0.8
"##,
        )
        .unwrap();
        let mut cache = Checkpoint::<1>::default();
        // Change the tail, then the seed, the loaded colour and the need for
        // canvas tooth. A checkpoint falls inside the still-wet layer.
        for (seed, ink, end, contact) in [
            (9, "blue", 50, 1.),
            (9, "blue", 88, 1.),
            (21, "blue", 88, 1.),
            (21, "amber", 72, 1.),
            (21, "amber", 72, 0.3),
        ] {
            let p = Program::parse(
                &c,
                &format!(
                    "seed {seed}
layer ridge {{
clip 0 0 -> 91 0 -> 91 28 -> 0 28
brush tip
load {ink} 0.87
fade amber 64
line 1 12 -> 38 12
contact {contact}
line 38 12 -> {end} 8
}}
stamp ridge flip-y about 0 30 opacity 0.75"
                ),
            )
            .unwrap();
            let (actual, reused) = cache.render(&c, &p, 1., Some(7));
            if seed == 9 && end == 88 {
                assert!(reused > 0);
            }
            let fresh = Painting::<1>::render(&c, &p, 1., None);
            assert_eq!(actual.albedo(), fresh.albedo());
            assert_eq!(actual.relief(), fresh.relief());
            assert_eq!(actual.lit(), fresh.lit());
            assert_eq!(actual.channel(0), fresh.channel(0));
        }
    }
}
