//! Sahtein core: turns cooking videos shared from social media into written recipes.
//!
//! Everything runs on the device. No API keys, no servers, no cost.

pub mod audio;
pub mod error;
pub mod fetch;
pub mod model;
pub mod parse;
pub mod pipeline;
pub mod transcribe;

pub use error::{Error, Result};
pub use model::{Recipe, SourceKind};
pub use pipeline::{Options, Outcome, Progress};
