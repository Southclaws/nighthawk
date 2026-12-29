//! WebAssembly entry point for the painting surface. Keep it out of native builds.
#![cfg(target_arch = "wasm32")]
#![allow(dead_code)]

mod brush;
mod clip;
mod config;
mod paint;
mod script;
