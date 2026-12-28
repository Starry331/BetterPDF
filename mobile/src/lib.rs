//! Local library boundary for the Apple mobile workspace.
pub use bpdf_core::{operations, scheduler, Cancel};
#[cfg(all(feature = "lan", feature = "pdf"))]
mod bridge;
#[cfg(all(feature = "lan", feature = "pdf"))]
mod scanner;
#[cfg(all(feature = "lan", feature = "pdf"))]
#[path = "../../src-tauri/src/typing.rs"]
mod typing;
#[cfg(feature = "pdf")]
#[path = "../../src-tauri/src/caj.rs"]
mod caj;
#[cfg(feature = "pdf")]
mod engine;
#[path = "../../src-tauri/src/export.rs"]
pub mod export;
#[cfg(feature = "lan")]
#[path = "../../src-tauri/src/lan_wire.rs"]
pub mod lan;
#[cfg(feature = "lan")]
#[path = "../../src-tauri/src/lan_outbox.rs"]
mod lan_outbox;
#[cfg(feature = "lan")]
#[path = "../../src-tauri/src/lan_control.rs"]
mod lan_control;
#[cfg(all(feature = "lan", feature = "pdf"))]
mod new_office;
#[path = "../../src-tauri/src/office.rs"]
pub mod office;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "pdf")]
mod sheets;

#[cfg(any(feature="pdf",feature="lan"))]
#[path="../../src-tauri/src/recovery.rs"]
mod recovery;
