use crate::config::{Brush, Config, rgb, unit};
use anyhow::{Context, Result, bail, ensure};
use glam::Vec2;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Clone, Copy)]
pub struct Point {
    pub pos: Vec2,
    pub pressure: f32,
    pub angle: f32,
}

pub enum Op {
    Brush(Brush),
    Load([u8; 3], f32),
    Mix([u8; 3], f32),
    Fade([u8; 3], f32),
    Smudge,
    Stroke(Vec<Point>),
    Dry(f32),
    Rewet(f32),
}

pub struct Program {
    pub seed: u64,
    pub ops: Vec<Op>,
}

fn number(x: &str) -> Result<f32> {
    let n: f32 = x
        .parse()
        .with_context(|| format!("expected a number, got '{x}'"))?;
    ensure!(
        n.abs() <= 100_000.,
        "number must be finite and within ±100000"
    );
    Ok(n)
}

fn xy(x: &str, y: &str) -> Result<Vec2> {
    Ok(Vec2::new(number(x)?, number(y)?))
}

#[derive(Default)]
struct Repeat {
    count: usize,
    offset: Vec2,
    scatter: Vec2,
    jitter: f32,
}

impl Repeat {
    fn parse(args: &[&str]) -> Result<Self> {
        let [count, rest @ .., "{"] = args else {
            bail!("expected repeat COUNT [options] {{")
        };
        let mut rest = rest;
        let mut r = Self {
            count: count.parse()?,
            ..Self::default()
        };
        ensure!(
            (1..=10000).contains(&r.count),
            "repeat count must be 1..10000"
        );
        while !rest.is_empty() {
            match rest {
                ["offset", x, y, tail @ ..] => {
                    r.offset = xy(x, y)?;
                    rest = tail;
                }
                ["scatter", x, y, tail @ ..] => {
                    r.scatter = xy(x, y)?;
                    rest = tail;
                }
                ["jitter", n, tail @ ..] => {
                    r.jitter = number(n)?;
                    rest = tail;
                }
                _ => bail!("expected offset X Y, scatter X Y or jitter N"),
            }
        }
        Ok(r)
    }
}

struct Compiler<'a> {
    config: &'a Config,
    lines: Vec<(usize, Vec<&'a str>)>,
    rng: ChaCha8Rng,
    pressure: f32,
    angle: f32,
    bristles: Option<usize>,
    work_left: u64,
    state: BrushState,
    ops: Vec<Op>,
    budget: usize,
}

#[derive(PartialEq)]
enum BrushState {
    Empty,
    Loaded,
    Smudge,
}

impl Program {
    pub fn parse(config: &Config, source: &str) -> Result<Self> {
        let mut lines = source
            .lines()
            .enumerate()
            .filter_map(|(i, line)| {
                let tokens: Vec<_> = line.split('#').next()?.split_whitespace().collect();
                (!tokens.is_empty()).then_some((i + 1, tokens))
            })
            .peekable();
        let mut seed = 0;
        if let Some((line, tokens)) = lines.peek()
            && let ["seed", n] = tokens.as_slice()
        {
            seed = n
                .parse()
                .with_context(|| format!("line {line}: invalid seed"))?;
            lines.next();
        }

        let mut compiler = Compiler {
            config,
            lines: lines.collect(),
            rng: ChaCha8Rng::seed_from_u64(seed),
            pressure: 0.7,
            angle: 0.,
            bristles: None,
            work_left: 1_000_000_000,
            state: BrushState::Empty,
            ops: vec![],
            budget: 250_000,
        };
        compiler.block(0, 0, Vec2::ZERO, 0.)?;
        ensure!(
            compiler.ops.iter().any(|o| matches!(o, Op::Stroke(_))),
            "no strokes"
        );
        Ok(Self {
            seed,
            ops: compiler.ops,
        })
    }
}

impl Compiler<'_> {
    // Bound accidental nested repeats by estimated bristle travel and drying passes.
    fn charge(&mut self, work: u64) -> Result<()> {
        self.work_left = self
            .work_left
            .checked_sub(work)
            .context("painting too large, reduce repeats, bristles or drying passes")?;
        Ok(())
    }

    fn random(&mut self) -> Vec2 {
        Vec2::new(
            self.rng.random_range(-1.0..1.0),
            self.rng.random_range(-1.0..1.0),
        )
    }

    fn block(
        &mut self,
        mut index: usize,
        depth: usize,
        origin: Vec2,
        jitter: f32,
    ) -> Result<usize> {
        ensure!(depth <= 12, "repeat nesting too deep");
        while index < self.lines.len() {
            let (line, tokens) = self.lines[index].clone();
            index += 1;
            self.budget = self
                .budget
                .checked_sub(tokens.len())
                .context("expanded program exceeds 250000 tokens")?;
            match tokens.as_slice() {
                ["}"] => {
                    ensure!(depth > 0, "line {line}: unmatched }}");
                    return Ok(index);
                }
                ["repeat", args @ ..] => {
                    let r = Repeat::parse(args).with_context(|| format!("line {line}"))?;
                    let start = index;
                    for i in 0..r.count {
                        let shift = origin + r.offset * i as f32 + r.scatter * self.random();
                        index = self.block(start, depth + 1, shift, jitter + r.jitter)?;
                    }
                }
                _ => self
                    .instruction(&tokens, origin, jitter)
                    .with_context(|| format!("line {line}"))?,
            }
        }
        ensure!(
            depth == 0,
            "line {}: unclosed repeat",
            self.lines.last().unwrap().0
        );
        Ok(index)
    }

    fn instruction(&mut self, tokens: &[&str], origin: Vec2, jitter: f32) -> Result<()> {
        let op = match tokens {
            ["brush", name] => {
                let brush = self
                    .config
                    .brushes
                    .get(*name)
                    .with_context(|| format!("unknown brush '{name}'"))?;
                self.bristles = Some(brush.bristles);
                self.state = BrushState::Empty;
                Op::Brush(*brush)
            }
            ["smudge"] => {
                ensure!(self.bristles.is_some(), "select a brush first");
                self.state = BrushState::Smudge;
                Op::Smudge
            }
            ["load" | "mix" | "fade", name, n] => {
                ensure!(self.bristles.is_some(), "select a brush first");
                let pigment = rgb(self
                    .config
                    .palette
                    .get(*name)
                    .with_context(|| format!("unknown pigment '{name}'"))?)?;
                let amount = number(n)?;
                match tokens[0] {
                    "load" => {
                        self.state = BrushState::Loaded;
                        Op::Load(pigment, unit("load", amount)?)
                    }
                    "fade" => {
                        ensure!(
                            self.state == BrushState::Loaded,
                            "load pigment before fading"
                        );
                        ensure!(amount > 0., "fade distance must be positive");
                        Op::Fade(pigment, amount)
                    }
                    _ => {
                        ensure!(
                            self.state == BrushState::Loaded,
                            "load pigment before mixing"
                        );
                        Op::Mix(pigment, unit("mix", amount)?)
                    }
                }
            }
            ["pressure", n] => {
                self.pressure = unit("pressure", number(n)?)?;
                return Ok(());
            }
            ["angle", degrees] => {
                self.angle = number(degrees)?.to_radians();
                return Ok(());
            }
            ["rewet", n] => {
                ensure!(
                    self.state == BrushState::Loaded,
                    "load pigment before rewetting"
                );
                Op::Rewet(unit("rewet", number(n)?)?)
            }
            ["dry", n] => {
                let c = &self.config.canvas;
                self.charge(u64::from(c.width) * u64::from(c.height))?;
                Op::Dry(unit("dry", number(n)?)?)
            }
            ["stroke", path @ ..] => {
                ensure!(
                    self.state != BrushState::Empty,
                    "select a brush and load pigment or use smudge before painting"
                );
                let mut points = vec![];
                for p in path.split(|t| *t == "->") {
                    let [x, y, rest @ ..] = p else {
                        bail!("expected X Y [PRESSURE [ANGLE]] at each point")
                    };
                    let (pressure, angle) = match rest {
                        [] => (self.pressure, self.angle),
                        [n] => (unit("pressure", number(n)?)?, self.angle),
                        [n, a] => (unit("pressure", number(n)?)?, number(a)?.to_radians()),
                        _ => bail!("separate points with ->"),
                    };
                    let pos = xy(x, y)? + origin + self.random() * jitter;
                    points.push(Point {
                        pos,
                        pressure,
                        angle,
                    });
                }
                ensure!(points.len() >= 2, "a stroke needs at least two points");
                let length: f32 = points.windows(2).map(|p| p[0].pos.distance(p[1].pos)).sum();
                ensure!(length > 0., "stroke has zero length");
                let bristles = self.bristles.context("select a brush first")?;
                self.charge(length.ceil() as u64 * bristles as u64)?;
                Op::Stroke(points)
            }
            ["seed", ..] => bail!("seed must be the first instruction"),
            _ => bail!("invalid instruction '{}'", tokens.join(" ")),
        };
        self.ops.push(op);
        Ok(())
    }
}
