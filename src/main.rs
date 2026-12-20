mod brush;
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
    /// Art direction for inspect, swatches, check and render [default: ./nighthawk.toml]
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
    Render {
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
        /// Full-canvas UV mask PNG. White keeps, black hides, gray scales alpha and height
        #[arg(long)]
        mask: Option<PathBuf>,
        /// Downsample the finished painting to this maximum edge length
        #[arg(long,value_parser=clap::value_parser!(u32).range(1..))]
        size: Option<u32>,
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
) -> Result<()> {
    let mut image = image.into();
    if let Some(mask) = mask {
        if let Some(height) = image.as_mut_luma8() {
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
            println!(
                "OK · {} strokes · seed {}",
                p.ops
                    .iter()
                    .filter(|o| matches!(o, script::Op::Stroke(_)))
                    .count(),
                p.seed
            );
        }
        Command::Render {
            input,
            output,
            height,
            lit,
            mask,
            size,
        } => {
            ensure!(
                height.as_ref() != Some(&output)
                    && lit.as_ref() != Some(&output)
                    && (lit.is_none() || lit != height),
                "choose distinct paths for colour, height and lit preview"
            );

            if let Some(path) = &mask {
                ensure!(
                    path != &output && Some(path) != height.as_ref() && Some(path) != lit.as_ref(),
                    "mask must be separate from output paths"
                );
            }

            let c = config()?;
            let mask = mask
                .as_deref()
                .map(|path| read_mask(&c, path))
                .transpose()?;
            let p = read(&c, &input)?;
            let canvas = Painting::render(&c, &p);
            save(canvas.albedo(), &output, size, mask.as_ref())?;

            if let Some(path) = height {
                save(canvas.relief(), &path, size, mask.as_ref())?;
            }

            if let Some(path) = lit {
                save(canvas.lit(), &path, size, mask.as_ref())?;
            }
        }
        Command::Swatches { output } => save(swatches::sheet(config()?)?, &output, None, None)?,
    }
    Ok(())
}
