//! Checked guest32 data and AOT execution support. No instruction decoder or native
//! executable mapping exists in this crate. Host services are explicit requests.
#![forbid(unsafe_code)]
pub mod audio;
pub mod com32;
pub mod compatibility;
pub mod files;
pub mod graphics;
pub mod image;
pub mod machine;
pub mod memory;
pub mod resources;
pub mod services;
pub mod shared;
pub mod threads;
pub mod x87;

pub use image::{load_image, ImageManifest};
pub use machine::{Flow, Machine, RunReport};
pub use memory::{Memory, Permission};
pub use services::{DeterministicHost, Host, Request};
pub type Result<T> = std::result::Result<T, String>;
pub mod character_saves;

mod profiling;
pub use profiling::FrameWork;

pub mod replay_saves;
pub mod gallery_saves;

pub mod presentation;

pub mod movie;

#[cfg(feature = "online-experiment")]
pub mod online;
