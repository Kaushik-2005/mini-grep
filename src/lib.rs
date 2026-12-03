mod app;
mod cli;
mod config;
mod discovery;
mod error;
mod execution;
mod input;
mod output;

#[cfg(feature = "tui")]
mod tui;

pub mod search;

pub use app::{SearchOutcome, run};
pub use error::AppError;
