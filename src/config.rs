use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub canvas: Canvas,
    pub medium: Medium,
    pub palette: BTreeMap<String, String>,
    pub brushes: BTreeMap<String, Brush>,
    #[serde(default)]
    pub material: BTreeMap<String, BTreeMap<String, f32>>,
}

pub const CHANNELS: usize = 6;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub ground: String,
    pub grain: f32,
    #[serde(default = "default_tooth_scale")]
    pub tooth_scale: f32,
    #[serde(default)]
    pub wrap: bool,
}

fn default_tooth_scale() -> f32 {
    1.
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Medium {
    pub wetness: f32,
    pub thickness: f32,
    pub pickup: f32,
    pub viscosity: f32,
    #[serde(default)]
    pub drying_distance: f32,
    #[serde(default)]
    pub coagulation: f32,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Footprint {
    #[default]
    Classic,
    Flat,
    Square,
    Angled,
    Knife,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Brush {
    pub width: f32,
    pub bristles: usize,
    pub spread: f32,
    pub stiffness: f32,
    pub capacity: f32,
    #[serde(default)]
    pub clumping: f32,
    #[serde(default)]
    pub wobble: f32,
    #[serde(default)]
    pub softness: f32,
    #[serde(default)]
    pub footprint: Footprint,
    #[serde(default)]
    pub gaps: f32,
    #[serde(default)]
    pub leading: f32,
    #[serde(default)]
    pub trailing: f32,
    #[serde(default)]
    pub linear: bool,
}

pub fn rgb(hex: &str) -> Result<[u8; 3]> {
    ensure!(
        hex.len() == 7 && hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()),
        "expected #RRGGBB, got {hex}"
    );
    let n = u32::from_str_radix(&hex[1..], 16)?;
    Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

pub fn unit(name: &str, n: f32) -> Result<f32> {
    ensure!((0.0..=1.0).contains(&n), "{name} must be in 0..1");
    Ok(n)
}

pub fn dimensions(w: u32, h: u32) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && w as u64 * h as u64 <= 4096 * 4096,
        "expected a nonempty canvas up to 16 megapixels"
    );
    Ok(())
}

impl Config {
    pub fn channels(&self, pigment: &str) -> [f32; CHANNELS] {
        let mut out = [0.; CHANNELS];
        for (o, channel) in out.iter_mut().zip(self.material.values()) {
            *o = channel.get(pigment).copied().unwrap_or(0.);
        }
        out
    }

    pub fn parse(input: &str) -> Result<Self> {
        let c: Self = toml::from_str(input)?;
        dimensions(c.canvas.width, c.canvas.height)?;
        rgb(&c.canvas.ground).context("canvas.ground")?;
        unit("grain", c.canvas.grain)?;
        ensure!(
            (0.25..=8.).contains(&c.canvas.tooth_scale),
            "tooth_scale must be in 0.25..8"
        );
        unit("wetness", c.medium.wetness)?;
        unit("thickness", c.medium.thickness)?;
        unit("pickup", c.medium.pickup)?;
        unit("viscosity", c.medium.viscosity)?;
        unit("coagulation", c.medium.coagulation)?;
        let distance = c.medium.drying_distance;
        ensure!(
            distance.is_finite() && distance >= 0.,
            "drying_distance must be nonnegative and finite"
        );
        ensure!(
            !c.palette.is_empty() && !c.brushes.is_empty(),
            "provide pigments and brushes"
        );
        for name in c
            .palette
            .keys()
            .chain(c.brushes.keys())
            .chain(c.material.keys())
        {
            ensure!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '-'),
                "invalid name: {name}"
            );
        }

        ensure!(
            c.material.len() <= CHANNELS,
            "at most {CHANNELS} material channels"
        );
        let mut filenames = std::collections::BTreeSet::new();
        for (channel, values) in &c.material {
            let key = channel.to_ascii_lowercase();
            ensure!(
                filenames.insert(key) && channel.len() <= 128,
                "invalid or duplicate channel filename: {channel}"
            );
            for (name, v) in values {
                ensure!(
                    name == "ground" || c.palette.contains_key(name),
                    "material.{channel}: unknown pigment '{name}'"
                );
                unit(name, *v).with_context(|| format!("material.{channel}"))?;
            }
        }

        for (name, hex) in &c.palette {
            rgb(hex).with_context(|| format!("palette.{name}"))?;
        }

        for (name, b) in &c.brushes {
            ensure!(
                (0.01..=1024.0).contains(&b.width) && (1..=4096).contains(&b.bristles),
                "{name}: width must be 0.01..1024 and bristles 1..4096"
            );
            unit("spread", b.spread)?;
            unit("stiffness", b.stiffness)?;
            unit("clumping", b.clumping)?;
            unit("wobble", b.wobble)?;
            unit("softness", b.softness)?;
            unit("gaps", b.gaps)?;
            unit("leading", b.leading)?;
            unit("trailing", b.trailing)?;
            ensure!(
                b.capacity > 0.0 && b.capacity <= 1.0,
                "{name}: capacity must be in (0, 1]"
            );
        }
        Ok(c)
    }
}
