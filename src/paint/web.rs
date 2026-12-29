//! One instance per worker. The page sends a bounded UTF-8 stroke program,
//! then reads the transparent layer as straight-alpha RGBA for ImageData.
use super::Checkpoint;
use crate::{config::Config, script::Program};
use std::cell::RefCell;

const SCALE: f32 = 0.5;

struct Studio {
    palette: Config,
    input: Vec<u8>,
    rgba: Vec<u8>,
    checkpoint: Checkpoint<0>,
}

impl Studio {
    fn new() -> Self {
        let palette = Config::parse(include_str!("../../examples/eyrie/nighthawk.toml")).unwrap();
        Self {
            palette,
            input: Vec::new(),
            rgba: Vec::new(),
            checkpoint: Checkpoint {
                transparent: true,
                ..Default::default()
            },
        }
    }

    fn paint(&mut self, through: u32) -> anyhow::Result<*const u8> {
        let mut program = Program::parse(&self.palette, str::from_utf8(&self.input)?)?;
        let mut config = self.palette.clone();
        config.canvas.width /= 2;
        config.canvas.height /= 2;
        program.scale(SCALE);
        let (painting, _) = self
            .checkpoint
            .render(&config, &program, SCALE, Some(through));
        self.rgba.clear();
        for pixel in painting.pixels {
            let alpha = pixel.alpha();
            if alpha > 0. {
                let rgb = pixel.color() * (255. / alpha);
                self.rgba.extend(rgb.to_array().map(|c| c.round() as u8));
                self.rgba.push((alpha * 255.).round() as u8);
            } else {
                self.rgba.extend([0; 4]);
            }
        }
        Ok(self.rgba.as_ptr())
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
pub extern "C" fn paint(through: u32) -> *const u8 {
    STUDIO.with_borrow_mut(|studio| studio.paint(through).unwrap_or(std::ptr::null()))
}
