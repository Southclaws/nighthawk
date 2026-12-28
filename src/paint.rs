use crate::{
    brush::{Hair, Tool},
    clip::Clip,
    config::{Config, Medium, rgb},
    script::{Ink, Location, Op, Program},
};
use glam::{Vec2, Vec3};
use image::{GrayImage, Luma, Rgb, RgbImage};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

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
pub(crate) struct Pixel<const N: usize> {
    base_channels: [f32; N],
    stamp: u32,
    laid: f32,
    dried: u32,
    base: Vec3,
    film: Pigment<N>,
    coverage: f32,
    wet: f32,
    height: f32,
    bound_height: f32,
    tooth: f32,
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

    pub fn mark_soft(&mut self, contact: f32, weight: f32) -> bool {
        self.cover((contact * 1.5).clamp(0., 1.), weight) > 0.
    }

    pub fn deposit(
        &mut self,
        hair: &mut Hair<N>,
        m: &Medium,
        contact: f32,
        weight: f32,
        mobility: f32,
        glaze: Option<f32>,
    ) -> bool {
        let Some(strength) = glaze else {
            return self.touch(hair, m, contact, weight, mobility);
        };
        if hair.load <= 0. {
            return false;
        }
        let previous = self.laid;
        let add = self.cover(strength * (contact * 1.4).clamp(0., 1.), weight);
        if add <= 0. {
            return false;
        }
        if self.wet == 0. && self.coverage > 0. {
            self.dry(1.);
        }
        let opacity = add / (1. - previous);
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
    ) -> bool {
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
        let pickup = self.wet
            * self.coverage
            * m.pickup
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

        // Dry paint stays underneath. Wet paint resists being covered and mixes.
        if self.wet == 0. && self.coverage > 0. {
            self.dry(1.);
        }
        let opacity = saturation * (0.62 + 0.38 * m.thickness);
        let retained = self.coverage * (1. - opacity * (1. - 0.85 * self.wet));
        mix(&mut self.film, &incoming, opacity / (opacity + retained));
        self.coverage += (1. - self.coverage) * opacity;
        self.wet += (m.wetness * mobility - self.wet) * opacity;
        // Viscous paint piles up at the loaded tufts. Thin washes level out.
        let peak = (contact - 0.5).max(0.);
        self.height += deposit * m.thickness * (0.17 + 0.38 * m.viscosity * peak);
        true
    }
}

pub struct Painting<const N: usize> {
    clip: Option<Clip>,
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

impl<const N: usize> Painting<N> {
    pub fn render(c: &Config, program: &Program, scale: f32, probe: Option<usize>) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(program.seed);
        let width = c.canvas.width;
        let height = c.canvas.height;
        let base = Vec3::from_array(rgb(&c.canvas.ground).unwrap().map(|v| v as f32 / 255.));
        let ground = c.channels("ground");
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                let (x, y) = ((x as f32 / scale) as u32, (y as f32 / scale) as u32);
                let weave = if (x % 4 < 2) ^ (y % 4 < 2) { 0.26 } else { 0. };
                let tooth = c.canvas.grain * (weave + rng.random::<f32>() * 0.88);
                Pixel {
                    base,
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
                }
            })
            .collect();
        let mut canvas = Self {
            width,
            height,
            pixels,
            wrap: c.canvas.wrap,
            clip: None,
            stamp: 0,
            track_coverage: false,
            drying: vec![],
            soft: None,
            probe,
            hit: false,
            history: vec![],
        };
        let mut tool: Option<Tool<N>> = None;
        for (line, op) in &program.ops {
            match op {
                Op::Brush(b, seed) => {
                    let mut local = seed.map(ChaCha8Rng::seed_from_u64);
                    tool = Some(Tool::new(*b, local.as_mut().unwrap_or(&mut rng), scale));
                }
                Op::Load(color, amount) => tool.as_mut().unwrap().load(color, *amount),
                Op::Mix(color, amount) => tool.as_mut().unwrap().mix(color, *amount),
                Op::Fade(color, distance) => tool.as_mut().unwrap().fade(color, *distance),
                Op::Smudge => tool.as_mut().unwrap().smudge(),
                Op::Glaze(n) => tool.as_mut().unwrap().glaze(*n),
                Op::Soften(n) => tool.as_mut().unwrap().soften(*n),
                Op::Rewet(amount) => tool.as_mut().unwrap().rewet(*amount),
                Op::Clip(points, ragged) => {
                    canvas.clip = Clip::new(
                        points,
                        *ragged,
                        glam::IVec2::new(width as i32, height as i32),
                        canvas.wrap,
                        program.seed as u32,
                        scale,
                    );
                }
                Op::Stroke(stroke) => {
                    canvas.stamp += 1;
                    canvas.hit = false;
                    let brush = tool.as_mut().unwrap();
                    canvas.track_coverage = brush.needs_coverage();
                    brush.stroke(&mut canvas, &c.medium, stroke);
                    if canvas.hit {
                        canvas.history.push((*line, canvas.stamp as usize));
                    }
                }
                Op::Dry(n) => canvas.drying.push(*n),
            }
        }
        for px in &mut canvas.pixels {
            px.catch_up(&canvas.drying);
        }
        canvas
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
                (px.base, px.base_channels)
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
                        for (c, v) in channels.iter_mut().zip(sample.base_channels) {
                            *c += v;
                        }
                    }
                    pass.push((color * 0.25, channels.map(|v| v * 0.25)));
                }
                for (&i, (color, channels)) in touched.iter().zip(pass.drain(..)) {
                    self.pixels[i].base = color;
                    self.pixels[i].base_channels = channels;
                }
            }
            if step == 1 {
                break;
            }
            step /= 2;
        }
        for (&i, (color, mut channels)) in touched.iter().zip(original) {
            let px = &mut self.pixels[i];
            let amount = px.laid * strength;
            px.base = color.lerp(px.base, amount);
            blend(&mut channels, &px.base_channels, amount);
            px.base_channels = channels;
        }
    }

    pub fn contact(
        &mut self,
        pos: Vec2,
        mut apply: impl FnMut(&mut Pixel<N>, f32) -> bool,
    ) -> bool {
        let mut touched = false;
        let x = pos.x.floor() as i32;
        let y = pos.y.floor() as i32;
        let f = pos - pos.floor();
        for (mut j, wy) in [(y, 1. - f.y), (y + 1, f.y)] {
            if self.wrap {
                j = j.rem_euclid(self.height as i32);
            }
            if j < 0 || j >= self.height as i32 {
                continue;
            }
            for (mut i, wx) in [(x, 1. - f.x), (x + 1, f.x)] {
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
                if let Some(mask) = &self.clip {
                    weight *= mask.weight(i, j);
                    if weight <= 0. {
                        continue;
                    }
                }
                let index = (j as u32 * self.width + i as u32) as usize;
                let px = &mut self.pixels[index];
                px.catch_up(&self.drying);
                if self.track_coverage && px.stamp != self.stamp {
                    px.stamp = self.stamp;
                    px.laid = 0.;
                }
                let fresh = px.laid == 0.;
                if apply(px, weight) {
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
