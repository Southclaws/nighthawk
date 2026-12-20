use crate::{
    brush::{Hair, Tool},
    config::{Config, Medium, rgb},
    script::{Op, Program},
};
use glam::{Vec2, Vec3};
use image::{GrayImage, Luma, Rgb, RgbImage};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

pub type Pigment = [f32; mixbox::LATENT_SIZE];

pub fn mix(a: &mut Pigment, b: &Pigment, t: f32) {
    for (x, y) in a.iter_mut().zip(b) {
        *x += (*y - *x) * t;
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Pixel {
    base: Vec3,
    film: Pigment,
    coverage: f32,
    wet: f32,
    height: f32,
    bound_height: f32,
    tooth: f32,
}

impl Pixel {
    fn color(&self) -> Vec3 {
        self.base.lerp(
            Vec3::from_array(mixbox::latent_to_float_rgb(&self.film)),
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
            self.base = self.base.lerp(
                Vec3::from_array(mixbox::latent_to_float_rgb(&self.film)),
                (self.coverage - remaining) / (1. - remaining),
            );
        }
        self.coverage = remaining;
        self.wet *= 1. - fraction;
        self.bound_height += fraction * (self.height - self.bound_height);
    }

    // Exchange mobile paint with a clean tip. Use a saturating coverage curve
    // so lifting a little paint from a thick pool doesn't expose white paper.
    pub fn smudge(&mut self, hair: &mut Hair, m: &Medium, contact: f32, weight: f32, release: f32) {
        let flow = (contact - self.tooth).clamp(0., 1.) * weight;
        if flow == 0. || (hair.load == 0. && self.wet == 0.) {
            return;
        }
        const FULL: f32 = 5.;
        const SATURATION: f32 = 1. - 1. / FULL;
        let mass = self.coverage / (1. - SATURATION * self.coverage);
        let lift = flow * self.wet * m.pickup * (0.55 - 0.35 * m.viscosity);
        let taken = mass * lift;
        let left = mass - taken;
        let given = (hair.load * flow * release).min((FULL - left).max(0.));
        if taken + given == 0. {
            return;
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
    }

    pub fn touch(&mut self, hair: &mut Hair, m: &Medium, contact: f32, weight: f32, mobility: f32) {
        // A drying brush catches on earlier ridges and skips the hollows.
        let fullness = hair.load * mobility;
        let ridge = self.height / (1. + self.height);
        let bite = 0.46 * (1. - fullness) * ridge;
        let body = fullness * m.thickness;
        let flow = (contact * (1. + 0.55 * body) + bite - self.tooth * (1.65 - 1.33 * fullness))
            .clamp(0., 1.)
            * weight;
        if flow <= 0. {
            return;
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
            return;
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
    }
}

pub struct Painting {
    width: u32,
    height: u32,
    pixels: Vec<Pixel>,
    wrap: bool,
}

impl Painting {
    pub fn render(c: &Config, program: &Program) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(program.seed);
        let width = c.canvas.width;
        let height = c.canvas.height;
        let base = Vec3::from_array(rgb(&c.canvas.ground).unwrap().map(|v| v as f32 / 255.));
        let pixels = (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                let weave = if (x % 4 < 2) ^ (y % 4 < 2) { 0.26 } else { 0. };
                let tooth = c.canvas.grain * (weave + rng.random::<f32>() * 0.88);
                Pixel {
                    base,
                    film: [0.; mixbox::LATENT_SIZE],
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
        };
        let mut tool: Option<Tool> = None;
        for op in &program.ops {
            match op {
                Op::Brush(b) => tool = Some(Tool::new(*b, &mut rng)),
                Op::Load(color, amount) => tool.as_mut().unwrap().load(color, *amount),
                Op::Mix(color, amount) => tool.as_mut().unwrap().mix(color, *amount),
                Op::Fade(color, distance) => tool.as_mut().unwrap().fade(color, *distance),
                Op::Smudge => tool.as_mut().unwrap().smudge(),
                Op::Rewet(amount) => tool.as_mut().unwrap().rewet(*amount),
                Op::Stroke(path) => tool.as_mut().unwrap().stroke(&mut canvas, &c.medium, path),
                Op::Dry(n) => canvas.pixels.iter_mut().for_each(|px| px.dry(*n)),
            }
        }
        canvas
    }

    pub fn contact(&mut self, pos: Vec2, mut apply: impl FnMut(&mut Pixel, f32)) -> bool {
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
                touched = true;
                apply(
                    &mut self.pixels[(j as u32 * self.width + i as u32) as usize],
                    wx * wy,
                );
            }
        }
        touched
    }

    fn pixel(&self, x: u32, y: u32) -> &Pixel {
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
            let glint = (n.dot(half).max(0.).powi(28) - half.z.powi(28)).max(0.);
            let color = px.color() * diffuse + Vec3::splat(glint * (0.08 + 0.23 * px.wet));
            Rgb(color.to_array().map(|v| (v * 255.).round() as u8))
        })
    }

    pub fn relief(&self) -> GrayImage {
        GrayImage::from_fn(self.width, self.height, |x, y| {
            let h = self.pixel(x, y).height;
            Luma([(255. * h / (2. + h)).round() as u8])
        })
    }
}
