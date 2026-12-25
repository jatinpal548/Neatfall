//! Sorting engine for Neatfall.
//!
//! Promises: folders are never touched, files are never deleted or
//! overwritten, and every move is written to a journal so it can be undone.

pub mod config;
pub mod engine;
pub mod journal;
pub mod mover;
pub mod notify;
pub mod tracker;

pub use config::Config;
pub use engine::Engine;
