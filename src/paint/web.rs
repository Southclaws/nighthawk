//! One instance per worker. The page sends a UTF-8 stroke program and
//! reads a straight-alpha RGBA overlay, or a UTF-8 parser diagnostic.
use super::{Checkpoint, Painting};
use crate::{config::Config, script::Program};
use anyhow::ensure;
use glam::Vec3;
use std::cell::RefCell;

const SCALE: f32 = 0.5;
const PIXELS: usize = 800 * 470;

#[derive(Default)]
pub(super) struct Ground(Vec<u8>);

impl Ground {
    pub(super) fn prepare<const N: usize>(&self, canvas: &mut Painting<N>) {
        if self.0.is_empty() {
            for pixel in &mut canvas.pixels {
                pixel.base = Vec3::ZERO;
                pixel.base_alpha = 0.;
            }
            return;
        }

        // Keep a fixed base under a mobile film of the same colour. A clean
        // brush can lift pigment without punching holes in the landscape.
        for (pixel, rgba) in canvas.pixels.iter_mut().zip(self.0.chunks_exact(4)) {
            let rgb = [rgba[0], rgba[1], rgba[2]];
            pixel.base = Vec3::from_array(rgb.map(|c| c as f32 / 255.));
            pixel.film.latent = mixbox::rgb_to_latent(&rgb);
            pixel.coverage = 0.82;
            pixel.wet = 1.;
        }
    }
}

struct Studio {
    palette: Config,
    input: Vec<u8>,
    output: Vec<u8>,
    checkpoint: Checkpoint<0>,
}

impl Studio {
    fn new() -> Self {
        let palette = Config::parse(include_str!("../../examples/studio/nighthawk.toml")).unwrap();
        Self {
            palette,
            input: Vec::new(),
            output: Vec::with_capacity(PIXELS * 4),
            checkpoint: Checkpoint::default(),
        }
    }

    fn paint(&mut self, through: u32) -> anyhow::Result<i32> {
        let mut program = Program::parse(&self.palette, str::from_utf8(&self.input)?)?;
        let marks = program.ops.iter().filter(|(_, op)| op.mark()).count();
        ensure!(
            marks <= 50,
            "The studio supports 50 marks including repeats. Use the CLI for larger paintings."
        );
        let mut config = self.palette.clone();
        config.canvas.width /= 2;
        config.canvas.height /= 2;
        program.scale(SCALE);
        let (painting, _) = self
            .checkpoint
            .render(&config, &program, SCALE, Some(through));
        let ground = &self.checkpoint.ground.0;
        self.output.clear();
        for (i, pixel) in painting.pixels.into_iter().enumerate() {
            let alpha = pixel.alpha();
            if alpha > 0. {
                let rgb = (pixel.color() * (255. / alpha))
                    .to_array()
                    .map(|c| c.round() as u8);
                // Leave untouched areas at the full resolution of the original.
                if !ground.is_empty() && ground[4 * i..4 * i + 3] == rgb {
                    self.output.extend([0; 4]);
                    continue;
                }
                self.output.extend(rgb);
                self.output.push((alpha * 255.).round() as u8);
            } else {
                self.output.extend([0; 4]);
            }
        }
        Ok(marks as i32)
    }
}

thread_local! {
    static STUDIO: RefCell<Studio> = RefCell::new(Studio::new());
}

// Both buffers stay owned by Studio. JS copies the output before the next call.
#[unsafe(no_mangle)]
pub extern "C" fn input(bytes: usize) -> *mut u8 {
    STUDIO.with_borrow_mut(|studio| {
        studio.input.resize(bytes, 0);
        studio.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn set_ground() {
    STUDIO.with_borrow_mut(|studio| {
        assert!(studio.input.is_empty() || studio.input.len() == PIXELS * 4);
        studio.checkpoint = Checkpoint {
            ground: Ground(std::mem::take(&mut studio.input)),
            ..Default::default()
        };
    })
}

// Return a mark count on success or the negated diagnostic length on error.
#[unsafe(no_mangle)]
pub extern "C" fn paint(through: u32) -> i32 {
    STUDIO.with_borrow_mut(|studio| match studio.paint(through) {
        Ok(marks) => marks,
        Err(error) => {
            studio.output = format!("{error:#}").into_bytes();
            -(studio.output.len() as i32)
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    STUDIO.with_borrow(|studio| studio.output.as_ptr())
}
