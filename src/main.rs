mod brush;
mod clip;
mod config;
mod learn;
mod paint;
mod script;
mod swatches;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use config::Config;
use paint::Painting;
use script::Program;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(
    version,
    about = "Paint deterministic oil textures from .nh strokes and a TOML palette",
    after_help = learn::START
)]
struct Cli {
    /// Art direction for inspect, swatches, check, who and render [default: ./nighthawk.toml]
    #[arg(short, long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read the complete built-in manual or a single topic
    Guide {
        #[arg(value_enum)]
        topic: Option<learn::Topic>,
    },
    /// Create a matching nighthawk.toml and study.nh without overwriting files
    Init {
        /// Destination directory, created if missing
        #[arg(default_value = ".")]
        directory: PathBuf,
    },
    /// Print the embedded Codex SKILL.md or install it in this project
    Skill {
        /// Create .agents/skills/nighthawk/SKILL.md under the current directory without overwriting
        #[arg(long)]
        install: bool,
    },
    /// List canvas, medium, brush settings and usable pigment names
    #[command(
        after_help = "Use 'brush NAME' then 'load PIGMENT 1' in a .nh file. Run 'nighthawk swatches' to see mixtures."
    )]
    Inspect {
        /// Print only a ready-to-run .nh example using this config
        #[arg(long)]
        example: bool,
    },
    /// Validate a painting without rendering it
    #[command(
        after_help = "Checks strokes, names and work limits against the selected config. Exits nonzero on error.\nUse 'nighthawk guide strokes' for grammar and examples."
    )]
    Check {
        /// Path to a .nh script or - for stdin
        input: PathBuf,
    },
    /// Paint a .nh file (or - for stdin) to PNG
    #[command(after_help = learn::RENDER)]
    Render(Box<Render>),
    /// Trace which strokes touched X Y on the original canvas, before export masking
    Who {
        /// Inspect just one named section
        #[arg(long)]
        section: Option<String>,
        /// Path to a .nh script or - for stdin
        input: PathBuf,
        x: u32,
        y: u32,
    },
    /// Render the palette, pigment mixes and brush samples
    #[command(
        after_help = "Rows and columns show equal pigment mixes. Brush samples show rising pressure, low load and wet crossings."
    )]
    Swatches {
        /// Reference sheet PNG
        #[arg(short, long, default_value = "swatches.png")]
        output: PathBuf,
    },
}

#[derive(clap::Args)]
struct Render {
    /// Paint one named section on the configured ground
    #[arg(long)]
    section: Option<String>,
    /// Path to a .nh script or - for stdin
    input: PathBuf,
    /// Unlit material colour PNG
    #[arg(short, long, default_value = "painting.png")]
    output: PathBuf,
    /// Also export the accumulated paint relief as a grayscale PNG
    #[arg(long)]
    height: Option<PathBuf>,
    /// Preview the surface under light from the upper left
    #[arg(long)]
    lit: Option<PathBuf>,
    /// Full-canvas UV mask PNG. White keeps, black hides, gray scales alpha, height and maps
    #[arg(long)]
    mask: Option<PathBuf>,
    /// Downsample the finished painting to this maximum edge length
    #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
    size: Option<u32>,
    /// Write one 16-bit PNG per [material.NAME] table alongside the colour pass
    #[arg(long, value_name = "DIR")]
    material: Option<PathBuf>,
    /// Repaint at this resolution multiplier (0.25 to 4)
    #[arg(long, default_value_t = 1.)]
    scale: f32,
    /// Stop after this source line (inclusive, first traversal). Validates the whole file
    #[arg(long, value_parser=clap::value_parser!(usize))]
    until: Option<usize>,
    /// Repaint on .nh file changes, keeping a checkpoint in memory. Ctrl-C stops
    #[arg(long)]
    watch: bool,
    /// With --watch, reuse paint through this source line when unchanged
    #[arg(long, requires="watch", value_parser=clap::value_parser!(u32).range(1..))]
    checkpoint: Option<u32>,
    /// Export a rectangle in scaled pixels before --size
    #[arg(long, value_names=["X","Y","WIDTH","HEIGHT"], num_args=4)]
    crop: Vec<u32>,
}

impl Render {
    fn run(&self, c: Config) -> Result<()> {
        if self.material.is_some() {
            self.render::<{ config::CHANNELS }>(c)
        } else {
            self.render::<0>(c)
        }
    }

    fn prepare(&self, mut p: Program, c: &Config) -> Result<Program> {
        if let Some(name) = &self.section {
            p.select(name)?;
        }
        if let Some(limit) = self.until {
            ensure!(limit > 0, "line numbers start at 1");
            p.ops.truncate(p.through_line(limit));
        }

        if self.scale != 1. {
            p.check_layer_size(c.canvas.width, c.canvas.height)?;
            p.scale(self.scale);
        }
        Ok(p)
    }

    fn render<const N: usize>(&self, original: Config) -> Result<()> {
        ensure!(
            (0.25..=4.).contains(&self.scale),
            "scale must be in 0.25..4"
        );
        ensure!(
            !self.watch || self.input != Path::new("-"),
            "--watch needs a .nh file"
        );
        let mut c = original.clone();
        let mut mask = self
            .mask
            .as_deref()
            .map(|path| read_mask(&c, path))
            .transpose()?;
        if self.scale != 1. {
            let scaled = |n: u32| (n as f32 * self.scale).round().max(1.) as u32;
            c.canvas.width = scaled(c.canvas.width);
            c.canvas.height = scaled(c.canvas.height);
            config::dimensions(c.canvas.width, c.canvas.height)?;
            c.medium.drying_distance *= self.scale;
            mask = mask.map(|m| {
                image::imageops::resize(
                    &m,
                    c.canvas.width,
                    c.canvas.height,
                    image::imageops::FilterType::Triangle,
                )
            });
        }
        if let &[x, y, w, h] = self.crop.as_slice() {
            ensure!(
                w > 0
                    && h > 0
                    && x.saturating_add(w) <= c.canvas.width
                    && y.saturating_add(h) <= c.canvas.height,
                "crop must fit the scaled canvas"
            );
        }
        let mut maps = vec![];
        if let Some(dir) = &self.material {
            ensure!(
                !c.material.is_empty(),
                "add [material.NAME] tables to the config (see nighthawk guide config)"
            );
            fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
            for name in c.material.keys() {
                maps.push(dir.join(format!("{name}.png")));
            }
        }
        let mut paths = std::collections::HashSet::new();
        if self.watch {
            paths.insert(self.input.canonicalize()?.to_string_lossy().to_lowercase());
        }
        for path in self
            .mask
            .iter()
            .chain([&self.output])
            .chain(&self.height)
            .chain(&self.lit)
            .chain(&maps)
        {
            let absolute = std::path::absolute(path)?;
            let canonical = match absolute.canonicalize() {
                Ok(resolved) => resolved,
                Err(_) => absolute
                    .parent()
                    .context("invalid output path")?
                    .canonicalize()
                    .with_context(|| path.display().to_string())?
                    .join(absolute.file_name().context("missing filename")?),
            };
            ensure!(
                paths.insert(canonical.to_string_lossy().to_lowercase()),
                "choose distinct paths for mask and outputs, collision at {}",
                path.display()
            );
        }
        if !self.watch {
            let p = self.prepare(read(&original, &self.input)?, &c)?;
            let canvas = Painting::<N>::render(&c, &p, self.scale, None);
            return self.export(canvas, mask.as_ref(), &maps);
        }
        let mut cache = paint::Checkpoint::<N>::default();
        let mut previous = None;
        ensure!(self.input.is_file(), "--watch needs a regular .nh file");
        let mut read_error = false;
        eprintln!(
            "Watching {} (restart for TOML or mask changes)",
            self.input.display()
        );
        loop {
            match fs::read_to_string(&self.input) {
                Ok(source) => {
                    read_error = false;
                    if previous.as_ref() != Some(&source) {
                        let start = std::time::Instant::now();
                        match Program::parse(&original, &source).and_then(|p| self.prepare(p, &c)) {
                            Ok(p) => {
                                let (canvas, reused) =
                                    cache.render(&c, &p, self.scale, self.checkpoint);
                                self.export(canvas, mask.as_ref(), &maps)?;
                                eprintln!(
                                    "Reused {reused} marks in {:.3}s",
                                    start.elapsed().as_secs_f32()
                                );
                            }
                            Err(err) => eprintln!("{err:#}"),
                        }
                        previous = Some(source);
                    }
                }
                Err(error) => {
                    if !read_error {
                        eprintln!("{}: {error}", self.input.display());
                    }
                    read_error = true;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(180));
        }
    }

    fn export<const N: usize>(
        &self,
        canvas: Painting<N>,
        mask: Option<&image::GrayImage>,
        maps: &[PathBuf],
    ) -> Result<()> {
        save(canvas.albedo(), &self.output, self.size, mask, &self.crop)?;
        if let Some(path) = &self.height {
            save(canvas.relief(), path, self.size, mask, &self.crop)?;
        }
        if let Some(path) = &self.lit {
            save(canvas.lit(), path, self.size, mask, &self.crop)?;
        }
        for (i, path) in maps.iter().enumerate() {
            save(canvas.channel(i), path, self.size, mask, &self.crop)?;
        }
        Ok(())
    }
}

fn read(c: &Config, path: &Path) -> Result<Program> {
    let source = if path == Path::new("-") {
        io::read_to_string(io::stdin())?
    } else {
        fs::read_to_string(path).with_context(|| path.display().to_string())?
    };
    Program::parse(c, &source).with_context(|| {
        format!(
            "{} (see 'nighthawk guide strokes' and 'nighthawk inspect')",
            path.display()
        )
    })
}

fn read_mask(c: &Config, path: &Path) -> Result<image::GrayImage> {
    let mask = image::open(path)
        .with_context(|| path.display().to_string())?
        .into_luma_alpha8();
    ensure!(
        mask.dimensions() == (c.canvas.width, c.canvas.height),
        "mask must match the {} × {} canvas",
        c.canvas.width,
        c.canvas.height
    );
    Ok(image::GrayImage::from_fn(
        mask.width(),
        mask.height(),
        |x, y| {
            let [v, a] = mask.get_pixel(x, y).0;
            image::Luma([((u16::from(v) * u16::from(a) + 127) / 255) as u8])
        },
    ))
}

fn save(
    image: impl Into<image::DynamicImage>,
    path: &Path,
    size: Option<u32>,
    mask: Option<&image::GrayImage>,
    crop: &[u32],
) -> Result<()> {
    let mut image = image.into();
    if let Some(mask) = mask {
        if let Some(values) = image.as_mut_luma16() {
            for (v, m) in values.iter_mut().zip(mask.iter()) {
                *v = ((u32::from(*v) * u32::from(*m) + 127) / 255) as u16;
            }
        } else if let Some(height) = image.as_mut_luma8() {
            for (h, m) in height.iter_mut().zip(mask.iter()) {
                *h = ((u16::from(*h) * u16::from(*m) + 127) / 255) as u8;
            }
        } else {
            let mut rgba = image.into_rgba8();
            for (pixel, alpha) in rgba.pixels_mut().zip(mask.iter()) {
                pixel[3] = *alpha;
            }
            image = rgba.into();
        }
    }

    if let &[x, y, width, height] = crop {
        image = image.crop_imm(x, y, width, height);
    }
    if let Some(edge) = size
        && edge < image.width().max(image.height())
    {
        image = image.resize(edge, edge, image::imageops::FilterType::Lanczos3);
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .with_context(|| path.display().to_string())?;
    println!(
        "{} ({} × {})",
        path.display(),
        image.width(),
        image.height()
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = || -> Result<Config> {
        let path = cli.config.as_deref().unwrap_or(Path::new("nighthawk.toml"));
        let input = fs::read_to_string(path).with_context(|| {
            format!(
                "cannot read {}. Pass -c PATH or use 'nighthawk init' in an empty directory",
                path.display()
            )
        })?;
        Config::parse(&input)
            .with_context(|| format!("{} (see 'nighthawk guide config')", path.display()))
    };
    match cli.command {
        Command::Guide { topic } => learn::guide(topic),
        Command::Init { directory } => {
            ensure!(
                cli.config.is_none(),
                "init takes a directory. Use -c for existing projects"
            );
            learn::init(&directory)?;
        }
        Command::Skill { install } => learn::skill(install)?,
        Command::Inspect { example } => {
            let c = config()?;
            if example {
                print!("{}", learn::example(&c));
            } else {
                learn::inspect(&c);
            }
        }
        Command::Check { input } => {
            let p = read(&config()?, &input)?;
            for (_, op) in &p.ops {
                if let script::Op::Layer(name, _) = op {
                    println!("layer {name}");
                }
            }
            for name in p.sections.keys() {
                println!("section {name}");
            }
            println!(
                "OK · {} strokes · seed {}",
                p.ops.iter().filter(|(_, o)| o.mark()).count(),
                p.seed
            );
        }
        Command::Render(args) => args.run(config()?)?,
        Command::Who {
            input,
            x,
            y,
            section,
        } => {
            let c = config()?;
            ensure!(
                x < c.canvas.width && y < c.canvas.height,
                "point outside canvas"
            );
            let mut p = read(&c, &input)?;
            if let Some(name) = section {
                p.select(&name)?;
            }
            let index = (y * c.canvas.width + x) as usize;
            let painting = Painting::<0>::render(&c, &p, 1., Some(index));
            if painting.history.is_empty() {
                println!("ground");
            }
            for (loc, ordinal) in painting.history {
                print!("line {} · stroke {ordinal}", loc.line);
                if let Some(call) = loc.call {
                    print!(" · called on line {call}");
                }
                println!();
            }
        }
        Command::Swatches { output } => {
            save(swatches::sheet(config()?)?, &output, None, None, &[])?
        }
    }
    Ok(())
}
