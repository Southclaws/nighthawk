use crate::brush::patch;
use glam::{IVec2, Vec2};

// Rasterise only the polygon's bounding box. When the canvas wraps, fold
// overlapping copies into the same mask by taking their union.
#[derive(Clone)]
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

// Intersect clip bounds on each axis separately. A wrapped interval can
// split across the seam, but each destination pixel must be visited once.
pub struct Region {
    pub columns: Vec<std::ops::Range<i32>>,
    pub rows: Vec<std::ops::Range<i32>>,
}

impl Region {
    pub fn new(size: IVec2, wrap: bool, masks: impl Iterator<Item = (IVec2, IVec2)>) -> Self {
        let mut columns = std::iter::once(0..size.x).collect::<Vec<_>>();
        let mut rows = std::iter::once(0..size.y).collect::<Vec<_>>();
        for (low, high) in masks {
            for (ranges, start, end, period) in [
                (&mut columns, low.x, high.x, size.x),
                (&mut rows, low.y, high.y, size.y),
            ] {
                if wrap && end - start >= period {
                    continue;
                }
                let mut left = start;
                if wrap {
                    left = start.rem_euclid(period);
                }
                let right = left + (end - start);
                let spans = [left..right, 0..(right - period).max(0)];
                let count = if wrap && right > period { 2 } else { 1 };
                let mut next = Vec::new();
                for old in ranges.iter() {
                    for candidate in &spans[..count] {
                        let overlap = old.start.max(candidate.start)..old.end.min(candidate.end);
                        if !overlap.is_empty() {
                            next.push(overlap);
                        }
                    }
                }
                *ranges = next;
            }
        }
        Self { columns, rows }
    }

    pub fn area(&self) -> u64 {
        let width: usize = self.columns.iter().map(|r| r.len()).sum();
        let height: usize = self.rows.iter().map(|r| r.len()).sum();
        (width * height) as u64
    }
}

impl Clip {
    pub fn extent(&self) -> (IVec2, IVec2) {
        (self.start, self.start + self.size)
    }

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
