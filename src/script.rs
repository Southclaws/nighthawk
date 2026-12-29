mod expr;

use crate::config::{Brush, CHANNELS, Config, rgb, unit};
use anyhow::{Context, Result, bail, ensure};
use expr::Bindings;
use glam::{Affine2, IVec2, Mat2, Vec2};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
};

#[derive(Clone, Copy, PartialEq)]
pub struct Point {
    pub pos: Vec2,
    pub pressure: f32,
    pub angle: f32,
}

#[derive(Clone, PartialEq)]
pub struct Ink {
    pub rgb: [u8; 3],
    pub channels: [f32; CHANNELS],
}

#[derive(Clone, PartialEq)]
pub struct Stroke {
    pub dab: bool,
    pub axes: Mat2,
    pub points: Vec<Point>,
    pub seed: Option<u32>,
    pub straight: bool,
    pub closed: bool,
}

#[derive(Clone, PartialEq)]
pub enum Op {
    Layer(String, f32),
    EndLayer,
    Stamp(String, Affine2, f32),
    Fill(Ink, Option<(Ink, Vec2, Vec2)>, f32),
    Brush {
        brush: Brush,
        seed: Option<u64>,
        linear_weight: f32,
    },
    Load(Ink, f32),
    Mix(Ink, f32),
    Fade(Ink, f32),
    Smudge,
    Glaze(f32),
    Opacity(f32, f32),
    Contact(f32, f32),
    Across(Vec2),
    Soften(f32, Option<(f32, f32)>),
    Volume(f32),
    Pickup(f32),
    Blend {
        pickup: f32,
        distance: f32,
        grain: f32,
    },
    Clip(Vec<Vec2>, f32),
    PushClip,
    PopClip,
    Stroke(Stroke),
    Dry(f32),
    Rewet(f32),
}

#[derive(Clone, Copy, PartialEq)]
pub struct Location {
    pub line: usize,
    pub call: Option<usize>,
}

impl Op {
    pub fn mark(&self) -> bool {
        matches!(self, Self::Stroke(_) | Self::Fill(..) | Self::Stamp(..))
    }
}

pub struct Program {
    pub seed: u64,
    pub ops: Vec<(Location, Op)>,
    pub sections: BTreeMap<String, Range<usize>>,
}

fn opacity(options: &[&str]) -> Result<f32> {
    match options {
        [] => Ok(1.),
        ["opacity", n] => unit("opacity", number(n)?),
        _ => bail!("expected optional opacity FRACTION"),
    }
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
    ellipse: bool,
    path: Vec<(f32, Vec2)>,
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
                ["scatter" | "ellipse", x, y, tail @ ..] => {
                    r.ellipse = rest[0] == "ellipse";
                    r.scatter = xy(x, y)?;
                    rest = tail;
                }
                ["along", path @ ..] => {
                    let mut length = 0.;
                    for pair in path.split(|t| *t == "->") {
                        let [x, y] = pair else {
                            bail!("expected along X Y -> X Y")
                        };
                        let p = xy(x, y)?;
                        if let Some(&(_, last)) = r.path.last() {
                            length += p.distance(last);
                        }
                        r.path.push((length, p));
                    }
                    ensure!(length > 0., "along needs a path with length");
                    break;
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
                _ => bail!("expected offset, scatter, ellipse, jitter, turn or along"),
            }
        }
        Ok(r)
    }

    fn placement(&self, rng: &mut ChaCha8Rng) -> Vec2 {
        let mut delta = random(rng);
        if self.ellipse {
            let radius = (0.5 + 0.5 * delta.x).sqrt();
            delta = Vec2::from_angle(delta.y * std::f32::consts::PI) * radius;
        }
        let scatter = self.scatter * delta;
        let Some(&(length, _)) = self.path.last() else {
            return scatter;
        };
        let at = rng.random_range(0.0..length);
        let i = self.path.partition_point(|(s, _)| *s <= at);
        let (a, start) = self.path[i - 1];
        let (b, end) = self.path[i];
        start.lerp(end, (at - a) / (b - a)) + scatter
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Frame {
    origin: Vec2,
    axes: Mat2,
    jitter: f32,
    scope: Option<u64>,
    call: Option<usize>,
}

struct Compiler<'a> {
    config: &'a Config,
    smooth_widths: bool,
    lines: Vec<(usize, Vec<&'a str>)>,
    rng: ChaCha8Rng,
    definitions: HashMap<String, usize>,
    sections: BTreeMap<String, Range<usize>>,
    layers: std::collections::HashSet<String>,
    clips: Vec<Option<(IVec2, IVec2)>>,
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
    Soften(Option<f32>),
    Blend,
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

fn script_minor(version: &str) -> Result<u64> {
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
        [1, minor @ 0..=2, _] => Ok(minor),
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

        let mut minor = 0;
        if let Some((line, tokens)) = lines.peek()
            && let ["nighthawk", version] = tokens.as_slice()
        {
            minor = script_minor(version)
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
            smooth_widths: minor >= 2,
            rng: ChaCha8Rng::seed_from_u64(seed),
            definitions: HashMap::new(),
            sections: BTreeMap::new(),
            layers: Default::default(),
            clips: vec![None],
            occurrences: HashMap::new(),
            pressure: 0.7,
            angle: 0.,
            brush: None,
            work_left: 1_000_000_000,
            state: BrushState::Empty,
            ops: vec![],
            budget: if cfg!(target_arch = "wasm32") {
                8_000
            } else {
                500_000
            },
        };
        compiler.block(
            0,
            0,
            Frame {
                origin: Vec2::ZERO,
                axes: Mat2::IDENTITY,
                jitter: 0.,
                scope: (minor >= 1).then_some(seed),
                call: None,
            },
            Bindings::new(),
        )?;
        ensure!(compiler.clips.len() == 1, "missing clip pop");
        ensure!(compiler.ops.iter().any(|(_, o)| o.mark()), "no strokes");
        let program = Self {
            seed,
            ops: compiler.ops,
            sections: compiler.sections,
        };
        program.check_layer_size(config.canvas.width, config.canvas.height)?;
        Ok(program)
    }

    pub fn check_layer_size(&self, width: u32, height: u32) -> Result<()> {
        let count = self
            .ops
            .iter()
            .filter(|(_, op)| matches!(op, Op::Layer(..)))
            .count();
        ensure!(
            u64::from(width) * u64::from(height) * count as u64 <= 32 * 1024 * 1024,
            "scaled layers exceed 32 megapixels combined"
        );
        Ok(())
    }

    pub fn textured(&self) -> bool {
        self.ops.iter().any(|(_, op)| {
            matches!(op, Op::Contact(start,end) if *start < 1. || *end < 1.)
                || matches!(op, Op::Across(edges) if *edges != Vec2::ONE)
                || matches!(op, Op::Blend{grain, ..} if *grain > 0.)
        })
    }

    pub fn through_line(&self, limit: usize) -> usize {
        self.ops
            .iter()
            .position(|(loc, _)| loc.call.unwrap_or(loc.line) > limit)
            .unwrap_or(self.ops.len())
    }

    pub fn select(&mut self, name: &str) -> Result<()> {
        let range = self
            .sections
            .get(name)
            .with_context(|| format!("unknown section '{name}'"))?;
        // Preserve earlier layer resources for stamps without displaying them.
        let mut inside = false;
        let mut i = 0;
        self.ops.retain_mut(|(_, op)| {
            let selected = range.contains(&i);
            let earlier = i < range.start;
            i += 1;
            if earlier && let Op::Layer(_, opacity) = op {
                inside = true;
                *opacity = 0.;
            }
            let keep = selected || inside;
            if matches!(op, Op::EndLayer) {
                inside = false;
            }
            keep
        });
        self.sections.clear();
        Ok(())
    }

    // Charge work in design pixels, before one uniform raster scale is applied.
    pub fn scale(&mut self, scale: f32) {
        for (_, op) in &mut self.ops {
            match op {
                Op::Fill(_, Some((_, start, end)), _) => {
                    *start *= scale;
                    *end *= scale;
                }
                Op::Stamp(_, inverse, _) => inverse.translation *= scale,
                Op::Brush { brush: b, .. } => {
                    b.width *= scale;
                    b.bristles = (b.bristles as f32 * scale).round().max(1.) as usize;
                }
                Op::Fade(_, distance) | Op::Blend { distance, .. } => *distance *= scale,
                Op::Soften(_, Some((radius, _))) => *radius *= scale,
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

    fn reset_section(&mut self, line: usize) -> Result<()> {
        ensure!(
            self.clips.len() == 1,
            "line {line}: close nested clips before leaving a section"
        );
        self.clips[0] = None;
        self.brush = None;
        self.state = BrushState::Empty;
        self.angle = 0.;
        self.pressure = 0.7;
        self.ops
            .push((Location { line, call: None }, Op::Clip(vec![], 0.)));
        Ok(())
    }

    fn block(
        &mut self,
        mut index: usize,
        depth: usize,
        frame: Frame,
        mut bindings: Bindings,
    ) -> Result<usize> {
        ensure!(depth <= 12, "repeat or group nesting too deep");
        ensure!(
            frame.origin.abs().max_element() <= 100_000_000.
                && frame.axes.to_cols_array().iter().all(|v| v.abs() <= 1000.)
                && frame.axes.determinant().abs() > 1e-10,
            "transformed coordinates too large"
        );
        while index < self.lines.len() {
            let (line, mut tokens) = self.lines[index].clone();
            index += 1;
            self.budget = self
                .budget
                .checked_sub(tokens.len())
                .context("expanded program exceeds 500000 tokens")?;
            for token in &mut tokens {
                if let Some(name) = token.strip_prefix('$') {
                    *token = bindings
                        .get(name)
                        .with_context(|| format!("line {line}: unknown parameter ${name}"))?;
                }
            }
            let expanded;
            if tokens
                .iter()
                .any(|s| s.starts_with('(') || s.starts_with("rand(") || s.starts_with("round("))
            {
                // Layer names are references, including on a randomized stamp.
                let mut random_key;
                let key_tokens = if matches!(tokens.as_slice(), ["layer" | "stamp", _, ..]) {
                    random_key = tokens.clone();
                    random_key[1] = "";
                    &random_key
                } else {
                    &tokens
                };
                let mut local = self
                    .chance(frame, key_tokens)
                    .map(ChaCha8Rng::seed_from_u64);
                let rng = local.as_mut().unwrap_or(&mut self.rng);
                expanded = tokens
                    .iter()
                    .map(|token| expr::evaluate(token, &bindings, rng))
                    .collect::<Result<Vec<_>>>()
                    .with_context(|| format!("line {line}"))?;
                tokens = expanded.iter().map(String::as_str).collect();
            }
            match tokens.as_slice() {
                ["let", name, value] | ["let", name, "=", value] => {
                    ensure!(
                        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                        "line {line}: expected variable name"
                    );
                    number(value).with_context(|| format!("line {line}"))?;
                    let (key, value) = (name.to_string(), value.to_string());
                    bindings.insert(key, value);
                }
                ["}"] => {
                    ensure!(depth > 0, "line {line}: unmatched }}");
                    return Ok(index);
                }
                ["layer", name, options @ .., "{"] => {
                    ensure!(depth == 0, "line {line}: layers must be top level");
                    ensure!(
                        !self.layers.contains(*name),
                        "line {line}: duplicate layer {name}"
                    );
                    // Extracting existing strokes into a transparent layer preserves
                    // their random choices. Only a deliberate scope starts a new stream.
                    let (scope, options) = match options {
                        ["scope", id, rest @ ..] => {
                            let parent = frame.scope.with_context(|| {
                                format!("line {line}: layer scope requires nighthawk 1.1 or newer")
                            })?;
                            (Some(key(parent, &["layer", id])), rest)
                        }
                        _ => (frame.scope, options),
                    };
                    let opacity = opacity(options).with_context(|| format!("line {line}"))?;
                    self.charge(self.area())?;
                    self.reset_section(line)?;
                    let loc = Location { line, call: None };
                    self.ops.push((loc, Op::Layer(name.to_string(), opacity)));
                    let start = self.ops.len();
                    let child = Frame { scope, ..frame };
                    index = self.block(index, depth + 1, child, bindings.clone())?;
                    ensure!(
                        self.ops[start..].iter().any(|(_, op)| op.mark()),
                        "line {line}: empty layer {name}"
                    );
                    self.reset_section(self.lines[index - 1].0)?;
                    self.ops.push((loc, Op::EndLayer));
                    self.layers.insert(name.to_string());
                }
                ["section", name, "{"] => {
                    ensure!(depth == 0, "line {line}: sections must be top level");
                    ensure!(
                        !self.sections.contains_key(*name),
                        "line {line}: duplicate section {name}"
                    );
                    let start = self.ops.len();
                    self.reset_section(line)?;
                    let child = Frame {
                        scope: frame.scope.map(|s| key(s, &tokens)),
                        ..frame
                    };
                    index = self.block(index, depth + 1, child, bindings.clone())?;
                    ensure!(
                        self.ops[start..].iter().any(|(_, op)| op.mark()),
                        "line {line}: empty section {name}"
                    );
                    self.reset_section(self.lines[index - 1].0)?;
                    self.sections
                        .insert(name.to_string(), start..self.ops.len());
                }
                ["define", name, params @ .., "{"] => {
                    ensure!(depth == 0, "line {line}: define groups at top level");
                    for (i, param) in params.iter().enumerate() {
                        ensure!(
                            !params[..i].contains(param),
                            "line {line}: duplicate parameter {param}"
                        );
                    }
                    ensure!(
                        self.definitions.insert(name.to_string(), index).is_none(),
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
                            ["define" | "section" | "layer", ..] => {
                                bail!("line {line}: cannot nest definitions or sections")
                            }
                            _ => {}
                        }
                        index += 1;
                    }
                }
                [name, "at", x, y, args @ ..] if self.definitions.contains_key(*name) => {
                    let start = self.definitions[*name];
                    let offset = xy(x, y).with_context(|| format!("line {line}"))?;
                    let header = &self.lines[start - 1].1;
                    let params = &header[2..header.len() - 1];
                    ensure!(
                        args.len() >= params.len(),
                        "line {line}: {name} expects {} arguments",
                        params.len()
                    );
                    let (values, options) = args.split_at(params.len());
                    let mut args = bindings.clone();
                    for (key, value) in params.iter().zip(values) {
                        args.insert(key.to_string(), value.to_string());
                    }
                    let axes = match options {
                        [] => frame.axes,
                        ["scale", x, y] => {
                            let scale = xy(x, y).with_context(|| format!("line {line}"))?;
                            ensure!(
                                scale.min_element() > 0.,
                                "line {line}: scale must be positive"
                            );
                            frame.axes * Mat2::from_diagonal(scale)
                        }
                        _ => bail!(
                            "line {line}: expected {name} at X Y {} [scale X Y]",
                            params.join(" ")
                        ),
                    };
                    let child = Frame {
                        origin: frame.origin + frame.axes * offset,
                        axes,
                        scope: self.chance(frame, &tokens),
                        call: frame.call.or(Some(line)),
                        ..frame
                    };
                    self.block(start, depth + 1, child, args)
                        .with_context(|| format!("line {line}: in group {name}"))?;
                }
                ["repeat", args @ ..] => {
                    let r = Repeat::parse(args).with_context(|| format!("line {line}"))?;
                    let start = index;
                    let group = self.chance(frame, &tokens);
                    for i in 0..r.count {
                        let scope = group.map(|s| s ^ (i as u64).wrapping_mul(0xd6e8feb86659fd93));
                        let delta = match scope {
                            Some(s) => r.placement(&mut ChaCha8Rng::seed_from_u64(s)),
                            None => r.placement(&mut self.rng),
                        };
                        let turn = Vec2::from_angle(r.turn * i as f32);
                        let mut origin =
                            frame.origin + frame.axes * (r.offset * i as f32) + frame.axes * delta;
                        if r.turn != 0. {
                            origin += frame.axes * (r.pivot - turn.rotate(r.pivot));
                        }
                        let child = Frame {
                            scope,
                            call: frame.call,
                            origin,
                            axes: frame.axes * Mat2::from_cols(turn, turn.perp()),
                            jitter: frame.jitter + r.jitter,
                        };
                        let mut vars = bindings.clone();
                        vars.insert("index".into(), i.to_string());
                        vars.insert(
                            "progress".into(),
                            (i as f32 / (r.count - 1).max(1) as f32).to_string(),
                        );
                        index = self.block(start, depth + 1, child, vars)?;
                    }
                }
                _ => {
                    if matches!(tokens.as_slice(), ["clip", "push", ..]) {
                        ensure!(
                            self.clips.len() <= 8,
                            "line {line}: at most eight nested clips"
                        );
                        self.clips.push(None);
                        self.ops.push((
                            Location {
                                line,
                                call: frame.call,
                            },
                            Op::PushClip,
                        ));
                        tokens.remove(1);
                        ensure!(
                            !matches!(tokens.get(1), Some(&"pop" | &"off")),
                            "line {line}: expected a clip polygon"
                        );
                    }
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
            "line {}: unclosed block",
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

    fn area(&self) -> u64 {
        let c = &self.config.canvas;
        u64::from(c.width) * u64::from(c.height)
    }

    fn composite_area(&self) -> u64 {
        let c = &self.config.canvas;
        let size = IVec2::new(c.width as i32, c.height as i32);
        crate::clip::Region::new(size, c.wrap, self.clips.iter().flatten().copied()).area()
    }

    fn stamp_layer(&mut self, name: &str, mut args: &[&str], frame: Frame) -> Result<Op> {
        ensure!(
            self.layers.contains(name),
            "unknown layer '{name}' (define it first)"
        );
        let mut axes = Mat2::IDENTITY;
        let mut pivot = Vec2::ZERO;
        let mut shift = Vec2::ZERO;
        let mut strength = 1.;
        let mut options = std::collections::HashSet::new();
        while !args.is_empty() {
            ensure!(
                options.insert(args[0]),
                "duplicate stamp option '{}', use each option once",
                args[0]
            );
            match args {
                ["flip-x" | "flip-y", rest @ ..] => {
                    if args[0] == "flip-x" {
                        axes.x_axis *= -1.;
                    } else {
                        axes.y_axis *= -1.;
                    }
                    args = rest;
                }
                ["about", x, y, rest @ ..] => {
                    pivot = xy(x, y)?;
                    args = rest;
                }
                ["offset", x, y, rest @ ..] => {
                    shift = xy(x, y)?;
                    args = rest;
                }
                ["scale", x, y, rest @ ..] => {
                    let factors = xy(x, y)?;
                    ensure!(factors.min_element() > 0., "scale must be positive");
                    axes *= Mat2::from_diagonal(factors);
                    args = rest;
                }
                ["rotate", angle, rest @ ..] => {
                    axes = Mat2::from_angle(number(angle)?.to_radians()) * axes;
                    args = rest;
                }
                ["opacity", n, rest @ ..] => {
                    strength = unit("opacity", number(n)?)?;
                    args = rest;
                }
                _ => bail!("expected flip-x, flip-y, scale, rotate, about, offset or opacity"),
            }
        }
        let transform = Affine2::from_mat2_translation(
            frame.axes * axes,
            frame.origin + frame.axes * (shift + pivot - axes * pivot),
        );
        ensure!(
            transform.is_finite()
                && transform.matrix2.determinant().abs() > 1e-8
                && transform.matrix2.determinant().is_finite(),
            "invalid stamp transformation"
        );
        self.charge(self.composite_area())?;
        Ok(Op::Stamp(name.to_string(), transform.inverse(), strength))
    }

    fn instruction(&mut self, tokens: &[&str], frame: Frame) -> Result<Option<Op>> {
        let op = match tokens {
            ["stamp", name, args @ ..] => self.stamp_layer(name, args, frame)?,
            ["fill", name, args @ ..] => {
                let (gradient, options) = match args {
                    [x, y, "->", other, u, v, options @ ..] => {
                        let start = frame.origin + frame.axes * xy(x, y)?;
                        let end = frame.origin + frame.axes * xy(u, v)?;
                        ensure!(
                            start.distance_squared(end) > 0.,
                            "gradient needs two distinct positions"
                        );
                        (Some((self.ink(other)?, start, end)), options)
                    }
                    _ => (None, args),
                };
                self.charge(self.composite_area())?;
                Op::Fill(self.ink(name)?, gradient, opacity(options)?)
            }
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
                            (0.01..=1024.).contains(&brush.width),
                            "width must be 0.01..1024"
                        );
                    }
                    _ => bail!("expected brush NAME [width PIXELS]"),
                }
                // Decide in design pixels so --scale never changes the brush model.
                let linear_weight = if brush.linear || brush.width < 1. {
                    1.
                } else if self.smooth_widths {
                    let t = ((3. - brush.width) * 0.5).clamp(0., 1.);
                    t * t * (3. - 2. * t)
                } else {
                    0.
                };
                self.brush = Some(brush);
                self.state = BrushState::Empty;
                Op::Brush {
                    brush,
                    seed: frame.scope.map(|s| key(s, tokens)),
                    linear_weight,
                }
            }
            ["smudge"] => {
                ensure!(self.brush.is_some(), "select a brush first");
                self.state = BrushState::Smudge;
                Op::Smudge
            }
            ["soften", amount, args @ ..] => {
                ensure!(self.brush.is_some(), "select a brush first");

                let opts = if args.is_empty() {
                    None
                } else {
                    let mut radius = (self.brush.unwrap().width * 0.055).max(1.);
                    let mut falloff = 0.;
                    for pair in args.chunks(2) {
                        match pair {
                            ["radius", n] => radius = number(n)?,
                            ["falloff", n] => falloff = unit("falloff", number(n)?)?,
                            _ => {
                                bail!("expected soften STRENGTH [radius PIXELS] [falloff FRACTION]")
                            }
                        }
                    }
                    ensure!(
                        (0.01..=1024.).contains(&radius),
                        "soften radius must be 0.01..1024"
                    );
                    Some((radius, falloff))
                };
                self.state = BrushState::Soften(opts.map(|(radius, _)| radius));
                Op::Soften(unit("soften", number(amount)?)?, opts)
            }
            ["blend", pickup, "distance", distance, "grain", grain] => {
                ensure!(self.brush.is_some(), "select a brush first");
                let distance = number(distance)?;
                ensure!(distance > 0., "blend distance must be positive");
                self.state = BrushState::Blend;
                Op::Blend {
                    pickup: unit("pickup", number(pickup)?)?,
                    distance,
                    grain: unit("grain", number(grain)?)?,
                }
            }
            ["blend", ..] => bail!("expected blend PICKUP distance PIXELS grain PRESERVATION"),
            ["contact", "across", left, right] => {
                ensure!(
                    self.state == BrushState::Loaded,
                    "load pigment before contact"
                );
                Op::Across(Vec2::new(
                    unit("left contact", number(left)?)?,
                    unit("right contact", number(right)?)?,
                ))
            }
            ["contact", "across", ..] => bail!("expected contact across LEFT RIGHT (each 0..1)"),
            [name @ ("opacity" | "contact"), start, "->", end] => {
                ensure!(
                    self.state == BrushState::Loaded,
                    "load pigment before {name}"
                );
                let start = unit(name, number(start)?)?;
                let end = unit(name, number(end)?)?;
                if *name == "contact" {
                    Op::Contact(start, end)
                } else {
                    Op::Opacity(start, end)
                }
            }
            [
                "glaze" | "opacity" | "contact" | "pickup" | "volume",
                amount,
            ] => {
                let name = tokens[0];
                ensure!(
                    self.state == BrushState::Loaded,
                    "load pigment before {name}"
                );
                if name == "volume" {
                    let value = number(amount)?;
                    ensure!((0.0..=4.).contains(&value), "volume must be in 0..4");
                    return Ok(Some(Op::Volume(value)));
                }
                let value = unit(name, number(amount)?)?;
                match name {
                    "pickup" => Op::Pickup(value),
                    "opacity" => Op::Opacity(value, value),
                    "contact" => Op::Contact(value, value),
                    _ => Op::Glaze(value),
                }
            }
            ["contact", ..] => {
                bail!("expected contact VALUE, contact START -> END or contact across LEFT RIGHT")
            }
            ["opacity", ..] => bail!("expected opacity VALUE or opacity START -> END"),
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
            ["clip", "off"] => {
                *self.clips.last_mut().unwrap() = None;
                Op::Clip(vec![], 0.)
            }
            ["clip", "pop"] => {
                ensure!(self.clips.len() > 1, "clip pop needs clip push");
                self.clips.pop();
                Op::PopClip
            }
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
                    shape.push(frame.origin + frame.axes * xy(x, y)?);
                }
                ensure!(shape.len() >= 3, "a clip needs at least three corners");
                let (low, high) = crate::clip::bounds(&shape, ragged);
                let area = (high - low + Vec2::splat(1.)).element_product();
                self.charge((area * shape.len() as f32) as u64)?;
                *self.clips.last_mut().unwrap() = Some((low.as_ivec2(), high.as_ivec2()));
                Op::Clip(shape, ragged)
            }
            ["stroke" | "line" | "dot" | "dab", rest @ ..] => {
                return self.stroke(frame, tokens, rest);
            }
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
        let dab = tokens[0] == "dab";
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
            let pos = frame.axes * xy(x, y)? + frame.origin + random(rng) * frame.jitter;
            points.push(Point {
                pos,
                pressure,
                angle,
            });
        }
        if let BrushState::Soften(Some(radius)) = self.state {
            // Even a small footprint may read a large halo. Wrap requires
            // the entire period, and close waypoints each incur a sweep.
            let positions: Vec<_> = points.iter().map(|point| point.pos).collect();
            let extent = brush.width
                * (frame.axes.x_axis.abs() + frame.axes.y_axis.abs())
                    .max_element()
                    .max(1.);
            let (lo, hi) = crate::clip::bounds(&positions, extent + 3. * radius);
            let mut area = self.area();
            if !self.config.canvas.wrap {
                area = area.min((hi - lo).element_product() as u64);
            }
            self.charge(area + (points.len() as f32 * brush.width.powi(2)) as u64)?;
        }
        let mut axes = frame.axes;
        if dot || dab {
            ensure!(
                self.state != BrushState::Blend,
                "blend needs a stroke or line to drag along"
            );
            ensure!(
                points.len() == 1 && !closed,
                "expected {} X Y [PRESSURE [ANGLE]]",
                tokens[0]
            );
            if dab {
                axes *= Mat2::from_angle(points[0].angle);
            } else if (axes.transpose() * axes).abs_diff_eq(Mat2::IDENTITY, 1e-5) {
                // Rotation alone leaves the original round dot unchanged.
                axes = Mat2::IDENTITY;
            }
            let extent =
                brush.width.max(1.) * (axes.x_axis.abs() + axes.y_axis.abs()).max_element();
            ensure!(extent <= 8192., "scaled impression too large");
            self.charge((extent.ceil() as u64 + 2).pow(2))?;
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
            let mut cost = brush.bristles as u64;
            if matches!(self.state, BrushState::Soften(Some(_))) {
                cost = cost.max(brush.width.ceil() as u64);
            }
            self.charge((length.ceil() as u64).saturating_mul(cost))?;
        }
        Ok(Some(Op::Stroke(Stroke {
            dab,
            axes,
            points,
            seed,
            straight: tokens[0] == "line",
            closed,
        })))
    }
}
