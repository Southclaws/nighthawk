use super::{Painting, Pixel};
use crate::{
    clip::{Clip, Region},
    script::Ink,
};
use glam::{Affine2, IVec2, Vec2, Vec3};

// Layer colour and material values are premultiplied, so a transformed
// silhouette never interpolates the canvas ground into its edge.
#[derive(Clone, Copy)]
pub(super) struct Sample<const N: usize> {
    color: Vec3,
    alpha: f32,
    channels: [f32; N],
    relief: f32,
}

impl<const N: usize> Sample<N> {
    fn ink(ink: &Ink) -> Self {
        Self {
            color: Vec3::from_array(ink.rgb.map(|v| v as f32 / 255.)),
            alpha: 1.,
            channels: std::array::from_fn(|j| ink.channels[j]),
            relief: 0.,
        }
    }

    fn lerp(self, b: Self, t: f32) -> Self {
        Self {
            color: self.color.lerp(b.color, t),
            alpha: self.alpha + (b.alpha - self.alpha) * t,
            channels: std::array::from_fn(|i| {
                self.channels[i] + (b.channels[i] - self.channels[i]) * t
            }),
            relief: self.relief + (b.relief - self.relief) * t,
        }
    }
}

impl<const N: usize> Pixel<N> {
    fn sample(&self) -> Sample<N> {
        Sample {
            color: self.color(),
            alpha: self.alpha(),
            channels: std::array::from_fn(|i| self.channel(i)),
            relief: self.height,
        }
    }

    fn over(&mut self, s: Sample<N>, opacity: f32) {
        self.dry(1.);
        let keep = 1. - s.alpha * opacity;
        self.base = self.base * keep + s.color * opacity;
        self.base_alpha = self.base_alpha * keep + s.alpha * opacity;
        for (value, source) in self.base_channels.iter_mut().zip(s.channels) {
            *value = *value * keep + source * opacity;
        }
        self.height += s.relief * opacity;
        self.bound_height = self.height;
    }
}

impl<const N: usize> Painting<N> {
    pub(super) fn transparent(&self) -> Self {
        Self {
            pixels: self
                .pixels
                .iter()
                .map(|px| Pixel {
                    base: Vec3::ZERO,
                    base_alpha: 0.,
                    base_channels: [0.; N],
                    film: super::Pigment::empty(),
                    tooth: px.tooth,
                    surface: px.surface,
                    stamp: 0,
                    laid: 0.,
                    dried: 0,
                    wet: 0.,
                    coverage: 0.,
                    height: 0.,
                    bound_height: 0.,
                })
                .collect(),
            width: self.width,
            height: self.height,
            wrap: self.wrap,
            clips: vec![None],
            stamp: self.stamp,
            track_coverage: false,
            drying: vec![],
            soft: None,
            probe: self.probe,
            hit: false,
            history: vec![],
        }
    }

    pub(super) fn flatten(self) -> Vec<Sample<N>> {
        self.pixels.into_iter().map(|px| px.sample()).collect()
    }

    fn composite(&mut self, opacity: f32, sample: impl Fn(Vec2) -> Sample<N>) {
        if opacity == 0. {
            return;
        }
        let region = Region::new(
            IVec2::new(self.width as i32, self.height as i32),
            self.wrap,
            self.clips.iter().flatten().map(Clip::extent),
        );
        if region.columns.is_empty() {
            return;
        }
        for y in region.rows.into_iter().flatten() {
            for x in region.columns.iter().cloned().flatten() {
                let amount = opacity * self.mask(x, y);
                if amount <= 0. {
                    continue;
                }
                let source = sample(Vec2::new(x as f32, y as f32));
                if source.alpha <= 0. && source.relief <= 0. {
                    continue;
                }
                let i = (y as u32 * self.width + x as u32) as usize;
                let px = &mut self.pixels[i];
                px.catch_up(&self.drying);
                px.over(source, amount);
                self.hit |= self.probe == Some(i);
            }
        }
    }

    pub(super) fn fill(&mut self, ink: &Ink, gradient: &Option<(Ink, Vec2, Vec2)>, opacity: f32) {
        let first = Sample::ink(ink);
        if let Some((other, start, end)) = gradient {
            let last = Sample::ink(other);
            let axis = (end - start) / end.distance_squared(*start);
            self.composite(opacity, |p| {
                first.lerp(last, (p - start).dot(axis).clamp(0., 1.))
            });
        } else {
            self.composite(opacity, |_| first);
        }
    }

    pub(super) fn stamp_layer(&mut self, layer: &[Sample<N>], inverse: Affine2, opacity: f32) {
        let (w, h, wrap) = (self.width as i32, self.height as i32, self.wrap);
        let get = |mut x: i32, mut y: i32| {
            if wrap {
                x = x.rem_euclid(w);
                y = y.rem_euclid(h);
            } else if x < 0 || y < 0 || x >= w || y >= h {
                return Sample {
                    color: Vec3::ZERO,
                    alpha: 0.,
                    channels: [0.; N],
                    relief: 0.,
                };
            }
            layer[(y * w + x) as usize]
        };
        self.composite(opacity, |p| {
            let q = inverse.transform_point2(p);
            let [x, y] = q.floor().as_ivec2().to_array();
            let t = q - q.floor();
            let a = get(x, y);
            if t == Vec2::ZERO {
                return a;
            }
            let right = x.saturating_add(1);
            let bottom = y.saturating_add(1);
            a.lerp(get(right, y), t.x)
                .lerp(get(x, bottom).lerp(get(right, bottom), t.x), t.y)
        });
    }
}
