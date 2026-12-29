use crate::config::{Config, rgb};
use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use std::{fs, io::Write, path::Path};

pub const START: &str = "\
First painting in an empty directory
  nighthawk init
  nighthawk inspect
  nighthawk swatches -o swatches.png
  nighthawk check study.nh
  nighthawk render study.nh -o colour.png --height height.png --lit preview.png

With an existing project, skip init. Use -c PATH for the artist's TOML.
  nighthawk inspect -c palette.toml --example > first.nh
  nighthawk render -c palette.toml first.nh -o first.png
Edit .nh strokes to change the painting. Keep the config fixed unless asked.

Start new scripts with 'nighthawk 1.2' before seed. Preserve older headers.
After 'load PIGMENT 1', try 'contact 0.82 -> 0.28' along a stroke
and 'contact across 1 0.25' for a solid rim and a broken opposite edge.
Use fill for a clipped gradient, layer and stamp to reflect a silhouette,
and 'soften 0.8 radius 35 falloff 0.9' for haze. See guide strokes.
Use check to list layers and sections, render --section NAME to isolate a
section and render --watch to repaint when you save your .nh file.
Trace a mark with 'nighthawk who study.nh 512 300'.
Offline manual (works without files)
  nighthawk guide             Full workflow and reference
  nighthawk guide examples    Recipes, matching palettes and editable studies
  nighthawk guide strokes     Brushwork, masks, sections, groups and scatter
  nighthawk guide config      Palette, brushes and optional material channels
  nighthawk guide materials   Tiling, UV masks, map outputs and troubleshooting
  nighthawk skill --install   Optional Codex skill in the current project";

pub const RENDER: &str = "\
After 'nighthawk init', try a single stroke from stdin
  printf 'nighthawk 1.2\\nbrush broad\\nload foam 1\\nstroke 20 50 -> 900 900\\n' | nighthawk render - -o mark.png

Export a material
  nighthawk render study.nh -o colour.png --height height.png --lit preview.png

With [material.NAME] tables add --material maps for 16-bit channels.
Use --scale 0.5 for a draft or --scale 2 to repaint larger.
Use --watch to keep the last successful painting while editing the script.
Add --checkpoint LINE to snapshot through that line. Restart on config changes.
Use check to list sections. With --section NAME only that section paints
on the configured ground. The full script is still checked.
Use distinct, writable paths. PNG files are replaced. Masking happens after
painting, before resizing. For syntax run 'nighthawk guide strokes'. For
tiling and UVs run 'nighthawk guide materials'.";

#[derive(Clone, Copy, ValueEnum)]
pub enum Topic {
    /// Recipes and example paintings by style and technique
    Examples,
    /// Brush state, stroke grammar, repeat blocks and limits
    Strokes,
    /// Complete TOML example, brush and medium parameters
    Config,
    /// How to paint, diagnose marks and export textures
    Materials,
}

pub fn guide(topic: Option<Topic>) {
    const EXAMPLES: &str = include_str!("../docs/examples.md");
    const MATERIALS: &str = include_str!("../docs/materials.md");
    const STROKES: &str = include_str!("../docs/strokes.md");
    const CONFIG: &str = include_str!("../docs/config.md");
    match topic {
        Some(Topic::Examples) => print!("{EXAMPLES}"),
        Some(Topic::Materials) => print!("{MATERIALS}"),
        Some(Topic::Strokes) => print!("{STROKES}"),
        Some(Topic::Config) => print!("{CONFIG}"),
        None => print!("{MATERIALS}\n{EXAMPLES}\n{STROKES}\n{CONFIG}"),
    }
}

fn create(path: &Path, contents: &str) -> Result<()> {
    let mut file = fs::File::create_new(path)
        .with_context(|| format!("cannot create {} without overwriting", path.display()))?;
    file.write_all(contents.as_bytes())
        .with_context(|| path.display().to_string())?;
    println!("Created {}", path.display());
    Ok(())
}

pub fn init(dir: &Path) -> Result<()> {
    let config = dir.join("nighthawk.toml");
    let script = dir.join("study.nh");
    for path in [&config, &script] {
        ensure!(
            !path.try_exists()?,
            "{} already exists. Use 'nighthawk init' in a fresh directory.",
            path.display()
        );
    }

    fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    create(&config, include_str!("../examples/fields/oils.toml"))?;
    create(&script, include_str!("../examples/fields/sea-mist.nh"))?;
    println!(
        "From {} run\n  nighthawk check study.nh\n  nighthawk render study.nh -o colour.png --lit preview.png",
        dir.display()
    );
    Ok(())
}

pub fn skill(install: bool) -> Result<()> {
    const SKILL: &str = include_str!("../.agents/skills/nighthawk/SKILL.md");
    if !install {
        print!("{SKILL}");
        return Ok(());
    }

    let dir = Path::new(".agents/skills/nighthawk");
    fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    create(&dir.join("SKILL.md"), SKILL)?;
    println!("Use $nighthawk in this project. Keep the executable accessible to the agent.");
    Ok(())
}

pub fn inspect(c: &Config) {
    let canvas = &c.canvas;
    println!(
        "Canvas {} × {}   ground {}   grain {}   tooth_scale {}   wrap {}",
        canvas.width, canvas.height, canvas.ground, canvas.grain, canvas.tooth_scale, canvas.wrap
    );
    let m = &c.medium;
    println!(
        "Medium   thickness {}   wetness {}   viscosity {}   pickup {}   drying_distance {}   coagulation {}",
        m.thickness, m.wetness, m.viscosity, m.pickup, m.drying_distance, m.coagulation
    );
    for (name, b) in &c.brushes {
        println!(
            "brush {name}   {}px, {} bristles   spread {}   stiffness {}   capacity {}   clumping {}   wobble {}   softness {}",
            b.width,
            b.bristles,
            b.spread,
            b.stiffness,
            b.capacity,
            b.clumping,
            b.wobble,
            b.softness
        );
        let tip = format!("{:?}", b.footprint).to_lowercase();
        println!(
            "  footprint {tip}   leading {}   trailing {}   gaps {}   linear {}",
            b.leading, b.trailing, b.gaps, b.linear
        );
    }
    println!(
        "In 1.2 scripts, linear coverage is automatic through 1px and eases into brush spread by 3px."
    );
    for (channel, values) in &c.material {
        println!("material {channel}   {values:?}");
    }
    for (name, value) in &c.palette {
        println!("pigment {name}   {value}");
    }
}

// Pick a brush that fits and a pigment distinct from the ground, even in a
// project whose names and dimensions differ from the bundled starter.
pub fn example(c: &Config) -> String {
    let canvas = &c.canvas;
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let (brush, _) = c
        .brushes
        .iter()
        .min_by(|(_, a), (_, b)| {
            let target = w.min(h) * 0.22;
            (a.width - target)
                .abs()
                .total_cmp(&(b.width - target).abs())
        })
        .unwrap();
    let ground = rgb(&canvas.ground).unwrap();
    let (pigment, _) = c
        .palette
        .iter()
        .max_by_key(|(_, hex)| {
            rgb(hex)
                .unwrap()
                .into_iter()
                .zip(ground)
                .map(|(a, b)| i32::from(a.abs_diff(b)).pow(2))
                .sum::<i32>()
        })
        .unwrap();
    let x = (w * 0.5).min(99000.);
    let y = (h * 0.5).min(99000.);
    let span = (w * 0.4).min(360.);
    let bend = (h * 0.14).min(90.);
    format!(
        "nighthawk 1.2\nseed 42\nbrush {brush}\nload {pigment} 1\nstroke {:.2} {:.2} 0.3 -> {x:.2} {:.2} 1 20 -> {:.2} {:.2} 0.2\n",
        x - span,
        y + bend,
        y - bend,
        x + span,
        y + bend
    )
}
