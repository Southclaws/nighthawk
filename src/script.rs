use crate::config::{Brush, CHANNELS, Config, rgb, unit};
use anyhow::{Context, Result, bail, ensure};
use glam::Vec2;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Point {
    pub pos: Vec2,
    pub pressure: f32,
    pub angle: f32,
}

pub struct Ink {
    pub rgb: [u8; 3],
    pub channels: [f32; CHANNELS],
}

pub struct Stroke {
    pub points: Vec<Point>,
    pub seed: Option<u32>,
    pub straight: bool,
    pub closed: bool,
}

pub enum Op {
    Brush(Brush, Option<u64>),
    Load(Ink, f32),
    Mix(Ink, f32),
    Fade(Ink, f32),
    Smudge,
    Glaze(f32),
    Soften(f32),
    Clip(Vec<Vec2>, f32),
    Stroke(Stroke),
    Dry(f32),
    Rewet(f32),
}

#[derive(Clone, Copy)]
pub struct Location {
    pub line: usize,
    pub call: Option<usize>,
}

pub struct Program {
    pub seed: u64,
    pub ops: Vec<(Location, Op)>,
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

// Fixed byte order and token boundaries make these seeds portable. No source
// line numbers, palette values or global operation indices enter this hash.
fn key(parent: u64, words: &[&str]) -> u64 {
    let mut hash = parent ^ 0xcbf29ce484222325;
    for word in words {
        for byte in word.bytes().chain([0xff]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn random(rng: &mut ChaCha8Rng) -> Vec2 {
    Vec2::new(rng.random_range(-1.0..1.0), rng.random_range(-1.0..1.0))
}

#[derive(Default)]
struct Repeat {
    count: usize,
    offset: Vec2,
    scatter: Vec2,
    jitter: f32,
    turn: f32,
    pivot: Vec2,
}

impl Repeat {
    fn parse(args: &[&str]) -> Result<Self> {
        let [count, mut_rest @ .., "{"] = args else {
            bail!("expected repeat COUNT [options] {{")
        };
        let mut rest = mut_rest;
        let mut r = Repeat {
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
                ["turn", a, "about", x, y, tail @ ..] => {
                    r.turn = number(a)?.to_radians();
                    r.pivot = xy(x, y)?;
                    rest = tail;
                }
                _ => bail!("expected offset X Y, scatter X Y, jitter N or turn DEGREES about X Y"),
            }
        }
        Ok(r)
    }
}

#[derive(Clone, Copy)]
struct Frame {
    origin: Vec2,
    axis: Vec2,
    jitter: f32,
    scope: Option<u64>,
    call: Option<usize>,
}

struct Compiler<'a> {
    config: &'a Config,
    lines: Vec<(usize, Vec<&'a str>)>,
    rng: ChaCha8Rng,
    definitions: HashMap<&'a str, usize>,
    occurrences: HashMap<u64, u32>,
    pressure: f32,
    angle: f32,
    brush: Option<Brush>,
    work_left: u64,
    state: BrushState,
    ops: Vec<(Location, Op)>,
    budget: usize,
}

#[derive(PartialEq)]
enum BrushState {
    Empty,
    Loaded,
    Smudge,
    Soften,
}

fn version_numbers(version: &str) -> Result<[u64; 3]> {
    let parts: Vec<_> = version.splitn(4, '.').collect();
    ensure!(
        (2..=3).contains(&parts.len()),
        "expected MAJOR.MINOR[.PATCH]"
    );
    let mut numbers = [0; 3];
    for (number, part) in numbers.iter_mut().zip(parts) {
        ensure!(
            !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()),
            "expected MAJOR.MINOR[.PATCH]"
        );
        ensure!(
            part == "0" || !part.starts_with('0'),
            "unexpected leading zero"
        );
        *number = part.parse()?;
    }
    Ok(numbers)
}

fn stable_randomness(version: &str) -> Result<bool> {
    let required = version_numbers(version)?;
    // Preview builds implement the script features of their target patch.
    let build = env!("CARGO_PKG_VERSION");
    let current = [
        env!("CARGO_PKG_VERSION_MAJOR").parse()?,
        env!("CARGO_PKG_VERSION_MINOR").parse()?,
        env!("CARGO_PKG_VERSION_PATCH").parse()?,
    ];
    ensure!(
        required <= current,
        "this painting needs Nighthawk {version} or newer (running {build})"
    );
    match required {
        [1, 0, _] => Ok(false),
        [1, 1, _] => Ok(true),
        _ => bail!("unsupported script version {version}"),
    }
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

        let mut stable = false;
        if let Some((line, tokens)) = lines.peek()
            && let ["nighthawk", version] = tokens.as_slice()
        {
            stable = stable_randomness(version)
                .with_context(|| format!("line {line}: nighthawk {version}"))?;
            lines.next();
        }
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
            definitions: HashMap::new(),
            occurrences: HashMap::new(),
            pressure: 0.7,
            angle: 0.,
            brush: None,
            work_left: 1_000_000_000,
            state: BrushState::Empty,
            ops: vec![],
            budget: 500_000,
        };
        compiler.block(
            0,
            0,
            Frame {
                origin: Vec2::ZERO,
                axis: Vec2::X,
                jitter: 0.,
                scope: stable.then_some(seed),
                call: None,
            },
        )?;
        ensure!(
            compiler.ops.iter().any(|(_, o)| matches!(o, Op::Stroke(_))),
            "no strokes"
        );
        Ok(Self {
            seed,
            ops: compiler.ops,
        })
    }

    // Charge work in design pixels, before one uniform raster scale is applied.
    pub fn scale(&mut self, scale: f32) {
        for (_, op) in &mut self.ops {
            match op {
                Op::Brush(b, _) => {
                    b.width *= scale;
                    b.bristles = (b.bristles as f32 * scale).round().max(1.) as usize;
                }
                Op::Fade(_, distance) => *distance *= scale,
                Op::Clip(points, ragged) => {
                    *ragged *= scale;
                    for p in points {
                        *p *= scale;
                    }
                }
                Op::Stroke(stroke) => {
                    for p in &mut stroke.points {
                        p.pos *= scale;
                    }
                }
                _ => {}
            }
        }
    }
}

impl Compiler<'_> {
    fn charge(&mut self, work: u64) -> Result<()> {
        self.work_left = self
            .work_left
            .checked_sub(work)
            .context("painting too large, reduce repeats, bristles, clip area or drying passes")?;
        Ok(())
    }

    // Only identical siblings share a counter. Repeated copies still get
    // distinct marks, even at exactly the same coordinates.
    fn chance(&mut self, frame: Frame, tokens: &[&str]) -> Option<u64> {
        let hash = key(frame.scope?, tokens);
        let count = self.occurrences.entry(hash).or_default();
        *count += 1;
        Some(hash ^ u64::from(*count).wrapping_mul(0x9e3779b97f4a7c15))
    }

    fn block(&mut self, mut index: usize, depth: usize, frame: Frame) -> Result<usize> {
        ensure!(depth <= 12, "repeat or group nesting too deep");
        ensure!(
            frame.origin.abs().max_element() <= 100_000_000.,
            "transformed coordinates too large"
        );
        while index < self.lines.len() {
            let (line, tokens) = self.lines[index].clone();
            index += 1;
            self.budget = self
                .budget
                .checked_sub(tokens.len())
                .context("expanded program exceeds 500000 tokens")?;
            match tokens.as_slice() {
                ["}"] => {
                    ensure!(depth > 0, "line {line}: unmatched }}");
                    return Ok(index);
                }
                ["define", name, "{"] => {
                    ensure!(depth == 0, "line {line}: define groups at top level");
                    ensure!(
                        self.definitions.insert(name, index).is_none(),
                        "line {line}: duplicate group '{name}'"
                    );
                    // Save the body for expansion in the brush state of each caller.
                    let mut nesting = 1;
                    while nesting > 0 {
                        let (_, body) = self.lines.get(index).with_context(|| {
                            format!("line {line}: missing }} after define {name}")
                        })?;
                        match body.as_slice() {
                            ["repeat", .., "{"] => nesting += 1,
                            ["}"] => nesting -= 1,
                            ["define", ..] => bail!("line {line}: cannot nest definitions"),
                            _ => {}
                        }
                        index += 1;
                    }
                }
                [name, "at", x, y] if self.definitions.contains_key(name) => {
                    let start = self.definitions[name];
                    let offset = xy(x, y).with_context(|| format!("line {line}"))?;
                    let child = Frame {
                        origin: frame.origin + frame.axis.rotate(offset),
                        scope: self.chance(frame, &tokens),
                        call: frame.call.or(Some(line)),
                        ..frame
                    };
                    self.block(start, depth + 1, child)
                        .with_context(|| format!("line {line}: in group {name}"))?;
                }
                ["repeat", args @ ..] => {
                    let r = Repeat::parse(args).with_context(|| format!("line {line}"))?;
                    let start = index;
                    let group = self.chance(frame, &tokens);
                    for i in 0..r.count {
                        let scope = group.map(|s| s ^ (i as u64).wrapping_mul(0xd6e8feb86659fd93));
                        let delta = match scope {
                            Some(s) => random(&mut ChaCha8Rng::seed_from_u64(s)),
                            None => random(&mut self.rng),
                        };
                        let turn = Vec2::from_angle(r.turn * i as f32);
                        let mut origin = frame.origin
                            + frame.axis.rotate(r.offset * i as f32)
                            + frame.axis.rotate(r.scatter * delta);
                        if r.turn != 0. {
                            origin += frame.axis.rotate(r.pivot - turn.rotate(r.pivot));
                        }
                        let child = Frame {
                            scope,
                            call: frame.call,
                            origin,
                            axis: frame.axis.rotate(turn),
                            jitter: frame.jitter + r.jitter,
                        };
                        index = self.block(start, depth + 1, child)?;
                    }
                }
                _ => {
                    let op = self
                        .instruction(&tokens, frame)
                        .with_context(|| format!("line {line}"))?;
                    if let Some(op) = op {
                        self.ops.push((
                            Location {
                                line,
                                call: frame.call,
                            },
                            op,
                        ));
                    } else if matches!(tokens[0], "stroke" | "line") {
                        eprintln!("warning: line {line}: skipping zero-length stroke");
                    }
                }
            }
        }
        ensure!(
            depth == 0,
            "line {}: unclosed repeat",
            self.lines.last().unwrap().0
        );
        Ok(index)
    }

    fn ink(&self, name: &str) -> Result<Ink> {
        let color = self
            .config
            .palette
            .get(name)
            .with_context(|| format!("unknown pigment '{name}'"))?;
        Ok(Ink {
            rgb: rgb(color)?,
            channels: self.config.channels(name),
        })
    }

    // Choose once per expanded command, sharing pigment and material across bristles.
    fn pick(&mut self, frame: Frame, tokens: &[&str], names: &[&str]) -> Result<Ink> {
        let list = names.join(" ");
        let choices = list
            .strip_prefix("pick(")
            .and_then(|s| s.strip_suffix(')'))
            .context("expected pick(NAME NAME ...)")?;
        ensure!(
            !choices.contains(','),
            "separate pigment names with spaces instead of commas, e.g. pick(red green)"
        );
        let mut pigments = choices
            .split_whitespace()
            .map(|name| self.ink(name))
            .collect::<Result<Vec<_>>>()?;
        ensure!(!pigments.is_empty(), "pick needs pigment names");
        let index = match self.chance(frame, tokens) {
            Some(s) => ChaCha8Rng::seed_from_u64(s).random_range(0..pigments.len()),
            None => self.rng.random_range(0..pigments.len()),
        };
        Ok(pigments.swap_remove(index))
    }

    fn instruction(&mut self, tokens: &[&str], frame: Frame) -> Result<Option<Op>> {
        let op = match tokens {
            ["brush", name, args @ ..] => {
                let mut brush = *self
                    .config
                    .brushes
                    .get(*name)
                    .with_context(|| format!("unknown brush '{name}'"))?;
                match args {
                    [] => {}
                    ["width", width] => {
                        brush.width = number(width)?;
                        ensure!(
                            (1.0..=1024.).contains(&brush.width),
                            "width must be 1..1024"
                        );
                    }
                    _ => bail!("expected brush NAME [width PIXELS]"),
                }
                self.brush = Some(brush);
                self.state = BrushState::Empty;
                Op::Brush(brush, frame.scope.map(|s| key(s, tokens)))
            }
            ["smudge"] => {
                ensure!(self.brush.is_some(), "select a brush first");
                self.state = BrushState::Smudge;
                Op::Smudge
            }
            ["soften", amount] => {
                ensure!(self.brush.is_some(), "select a brush first");
                self.state = BrushState::Soften;
                Op::Soften(unit("soften", number(amount)?)?)
            }
            ["glaze", amount] => {
                ensure!(
                    self.state == BrushState::Loaded,
                    "load pigment before glazing"
                );
                Op::Glaze(unit("glaze", number(amount)?)?)
            }
            ["load" | "fade" | "mix", names @ .., n] => {
                ensure!(self.brush.is_some(), "select a brush first");
                if n.ends_with(')') && tokens[1].starts_with("pick(") {
                    match tokens[0] {
                        "load" => bail!("missing load amount after pick(...) (0..1)"),
                        "fade" => bail!("missing fade distance after pick(...) (positive pixels)"),
                        _ => bail!("missing mix fraction after pick(...) (0..1)"),
                    }
                }

                let ink = match names {
                    [first, ..] if first.starts_with("pick(") => self.pick(frame, tokens, names)?,
                    [name] => self.ink(name)?,
                    _ => bail!("expected {} PIGMENT NUMBER", tokens[0]),
                };
                let amount = number(n)?;
                match tokens[0] {
                    "load" => {
                        self.state = BrushState::Loaded;
                        Op::Load(ink, unit("load", amount)?)
                    }
                    "fade" => {
                        ensure!(
                            self.state == BrushState::Loaded,
                            "load pigment before fading"
                        );
                        ensure!(amount > 0., "fade distance must be positive");
                        Op::Fade(ink, amount)
                    }
                    _ => {
                        ensure!(
                            self.state == BrushState::Loaded,
                            "load pigment before mixing"
                        );
                        Op::Mix(ink, unit("mix", amount)?)
                    }
                }
            }
            ["pressure", n] => {
                self.pressure = unit("pressure", number(n)?)?;
                return Ok(None);
            }
            ["angle", n] => {
                self.angle = number(n)?.to_radians();
                return Ok(None);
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
            ["clip", "off"] => Op::Clip(vec![], 0.),
            ["clip", rest @ ..] => {
                let (ragged, path) = match rest {
                    ["ragged", n, path @ ..] => (number(n)?, path),
                    _ => (0., rest),
                };
                ensure!(ragged >= 0., "ragged must be nonnegative");
                let mut shape = vec![];
                for pair in path.split(|t| *t == "->") {
                    let [x, y] = pair else {
                        bail!("expected X Y at each clip corner")
                    };
                    shape.push(frame.origin + frame.axis.rotate(xy(x, y)?));
                }
                ensure!(shape.len() >= 3, "a clip needs at least three corners");
                let (low, high) = crate::clip::bounds(&shape, ragged);
                let area = (high - low + Vec2::splat(1.)).element_product();
                self.charge((area * shape.len() as f32) as u64)?;
                Op::Clip(shape, ragged)
            }
            ["stroke" | "line" | "dot", rest @ ..] => return self.stroke(frame, tokens, rest),
            ["seed", ..] => bail!("seed must come first or immediately after nighthawk VERSION"),
            ["nighthawk", ..] => bail!("put nighthawk VERSION first"),
            _ => bail!("invalid instruction '{}'", tokens.join(" ")),
        };
        Ok(Some(op))
    }

    fn stroke(&mut self, frame: Frame, tokens: &[&str], rest: &[&str]) -> Result<Option<Op>> {
        ensure!(
            self.state != BrushState::Empty,
            "select a brush and load pigment, smudge or soften before painting"
        );
        let brush = self.brush.context("select a brush first")?;
        let dot = tokens[0] == "dot";
        let closed = rest.first() == Some(&"closed");
        let path = if closed { &rest[1..] } else { rest };
        let mut local = self.chance(frame, tokens).map(ChaCha8Rng::seed_from_u64);
        let seed = local.as_mut().map(|rng| rng.random());
        let rng = local.as_mut().unwrap_or(&mut self.rng);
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
            let pos = frame.axis.rotate(xy(x, y)?) + frame.origin + random(rng) * frame.jitter;
            points.push(Point {
                pos,
                pressure,
                angle,
            });
        }
        if dot {
            ensure!(points.len() == 1 && !closed, "expected dot X Y [PRESSURE]");
            self.charge((brush.width.ceil() as u64 + 2).pow(2))?;
        } else {
            ensure!(points.len() >= 2, "a stroke needs at least two points");
            if closed {
                ensure!(
                    points.len() >= 3,
                    "a closed stroke needs at least three points"
                );
                points.push(points[0]);
            }
            let length: f32 = points.windows(2).map(|p| p[0].pos.distance(p[1].pos)).sum();
            if length == 0. {
                return Ok(None);
            }
            self.charge((length.ceil() as u64).saturating_mul(brush.bristles as u64))?;
        }
        Ok(Some(Op::Stroke(Stroke {
            points,
            seed,
            straight: tokens[0] == "line",
            closed,
        })))
    }
}
