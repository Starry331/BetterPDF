//! Shared lifecycle primitives: no GUI, subprocess, networking or filesystem access.
pub mod cache;
pub mod operations;
pub mod scheduler;
pub mod search;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
pub type Cancel = Arc<AtomicBool>;
pub fn fresh_cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }
pub fn cancelled(cancel: &Cancel) -> Result<(), String> {
 if cancel.load(Ordering::Acquire) { Err("CANCELLED".into()) } else { Ok(()) }
}
