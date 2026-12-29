use super::Painting;
use glam::{IVec2, Vec2};

// Three box passes approximate a Gaussian. The running sum makes a wide
// diffusion cost the same per pixel as a narrow one. Keep a single scanline
// of scratch space and accumulate in f64 to avoid drift across a long row.
fn diffuse(field: &mut [f32], width: usize, radius: isize, wrap: bool) {
    let height = field.len() / width;
    let mut line = vec![0.; width.max(height)];
    for (length, count, stride, step) in [(width, height, 1, width), (height, width, width, 1)] {
        let r = radius.min(length as isize);
        for row in 0..count {
            let start = row * step;
            for i in 0..length {
                line[i] = field[start + stride * i] as f64;
            }
            let at = |i: isize| {
                if wrap {
                    line[i.rem_euclid(length as isize) as usize]
                } else if (0..length as isize).contains(&i) {
                    line[i as usize]
                } else {
                    0.
                }
            };
            let mut sum = (-r..=r).map(at).sum::<f64>();
            for i in 0..length {
                field[start + stride * i] = (sum / (2 * r + 1) as f64) as f32;
                sum += at(i as isize + r + 1) - at(i as isize - r);
            }
        }
    }
}

pub fn feather(inset: f32, width: f32) -> f32 {
    if width == 0. {
        return (inset + 0.5).clamp(0., 1.);
    }
    let t = (inset / width).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl<const N: usize> Painting<N> {
    // A continuous swept disc gives even coverage even with a sparse brush.
    // Take the strongest touch so retracing a curve cannot build up rings.
    pub fn sweep(&mut self, a: Vec2, b: Vec2, ra: f32, rb: f32, falloff: f32) {
        let pad = Vec2::splat(ra.max(rb) + 0.5);
        let low = (a.min(b) - pad).ceil().as_ivec2();
        let high = (a.max(b) + pad).floor().as_ivec2();
        let axis = b - a;
        let projection = axis / axis.length_squared().max(1e-8);
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let p = Vec2::new(x as f32, y as f32);
                let t = (p - a).dot(projection).clamp(0., 1.);
                let r = ra + t * (rb - ra);
                if r <= 0. {
                    continue;
                }
                let w = feather(r - p.distance(a + axis * t), r * falloff);
                if w > 0. {
                    self.contact(p, |px, mask, _| px.mark_feather(w * mask));
                }
            }
        }
    }

    // Sample a halo beyond the brush to avoid an artificial boundary at the
    // rim. Normalize by blurred mask weight so clips never import outside colour.
    pub fn soften_area(&mut self, strength: f32, radius: f32) {
        let touched = self.soft.take().unwrap();
        if touched.is_empty() {
            return;
        }
        let size = IVec2::new(self.width as i32, self.height as i32);
        let pos = |i: usize| IVec2::new(i as i32 % size.x, i as i32 / size.x);
        let radius = radius.round().max(1.) as i32;
        let (mut lo, mut hi) = (IVec2::ZERO, size);
        if !self.wrap {
            let pad = IVec2::splat(3 * radius);
            lo = (touched.iter().copied().map(pos).reduce(IVec2::min).unwrap() - pad).max(lo);
            hi = (touched.iter().copied().map(pos).reduce(IVec2::max).unwrap() + pad + 1).min(hi);
        }
        let width = (hi.x - lo.x) as usize;
        let index = |i| {
            let p = pos(i) - lo;
            p.y as usize * width + p.x as usize
        };
        let blur = |field: &mut [f32]| {
            for _ in 0..3 {
                diffuse(field, width, radius as isize, self.wrap);
            }
        };
        let mut weights = Vec::with_capacity(width * (hi.y - lo.y) as usize);
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                weights.push(self.mask(x, y));
            }
        }
        let mut norm = weights.clone();
        blur(&mut norm);
        for &i in &touched {
            self.pixels[i].dry(1.);
        }
        // Resolve wet samples once. Outside the stroke they remain wet.
        let mut field = Vec::with_capacity(weights.len());
        let mut samples = Vec::with_capacity(weights.len());
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let px = self.pixel(x as u32, y as u32);
                samples.push((
                    px.color(),
                    px.alpha(),
                    std::array::from_fn::<_, N, _>(|j| px.channel(j)),
                ));
            }
        }
        for j in 0..4 + N {
            field.clear();
            for (&(color, alpha, channels), w) in samples.iter().zip(&weights) {
                let v = match j {
                    0..=2 => color[j],
                    3 => alpha,
                    _ => channels[j - 4],
                };
                field.push(v * w);
            }
            blur(&mut field);
            for &i in &touched {
                let k = index(i);
                if norm[k] <= 0. {
                    continue;
                }
                let px = &mut self.pixels[i];
                let v = match j {
                    0..=2 => &mut px.base[j],
                    3 => &mut px.base_alpha,
                    _ => &mut px.base_channels[j - 4],
                };
                *v += (field[k] / norm[k] - *v) * px.laid * strength;
            }
        }
    }
}
