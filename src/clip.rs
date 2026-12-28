use crate::brush::patch;
use glam::{IVec2, Vec2};

// Rasterise only the polygon's bounding box. When the canvas wraps, fold
// overlapping copies into the same mask by taking their union.
pub struct Clip {
    start: IVec2,
    size: IVec2,
    coverage: Vec<f32>,
    period: Option<IVec2>,
}

pub fn bounds(shape: &[Vec2], ragged: f32) -> (Vec2, Vec2) {
    let pad = Vec2::splat(ragged + 1.);
    let low = shape.iter().copied().reduce(Vec2::min).unwrap();
    let high = shape.iter().copied().reduce(Vec2::max).unwrap();
    ((low - pad).floor(), (high + pad).ceil())
}

impl Clip {
    pub fn new(
        shape: &[Vec2],
        ragged: f32,
        period: IVec2,
        wrap: bool,
        seed: u32,
        scale: f32,
    ) -> Option<Self> {
        if shape.is_empty() {
            return None;
        }
        let (low, high) = bounds(shape, ragged);
        let mut start = low.as_ivec2();
        let mut end = high.as_ivec2();
        if !wrap {
            start = start.max(IVec2::ZERO);
            end = end.min(period);
        }
        let size = (end - start).clamp(IVec2::ZERO, period);
        let mut mask = Self {
            start,
            size,
            coverage: vec![0.; size.element_product() as usize],
            period: wrap.then_some(period),
        };
        for y in start.y..end.y {
            for x in start.x..end.x {
                let p = Vec2::new(x as f32, y as f32);
                let mut inside = false;
                let mut nearest = f32::MAX;
                let mut a = shape[shape.len() - 1];
                for &b in shape {
                    let edge = b - a;
                    let t = ((p - a).dot(edge) / edge.length_squared().max(1e-8)).clamp(0., 1.);
                    nearest = nearest.min(p.distance_squared(a + edge * t));
                    if (a.y > p.y) != (b.y > p.y) && p.x < edge.x * (p.y - a.y) / edge.y + a.x {
                        inside = !inside;
                    }
                    a = b;
                }
                let mut distance = nearest.sqrt();
                if !inside {
                    distance = -distance;
                }
                if ragged > 0. {
                    distance += ragged
                        * (0.65 * patch(seed, p / (9. * scale))
                            + 0.35 * patch(!seed, p / (3. * scale)));
                }
                let i = mask.index(x, y).unwrap();
                mask.coverage[i] = mask.coverage[i].max((distance + 0.5).clamp(0., 1.));
            }
        }
        Some(mask)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let mut pos = IVec2::new(x, y) - self.start;
        if let Some(period) = self.period {
            pos = pos.rem_euclid(period);
        }
        if pos.min_element() < 0 || pos.cmpge(self.size).any() {
            return None;
        }
        Some((pos.y * self.size.x + pos.x) as usize)
    }

    pub fn weight(&self, x: i32, y: i32) -> f32 {
        self.index(x, y).map_or(0., |i| self.coverage[i])
    }
}
