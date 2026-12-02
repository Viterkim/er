pub mod boxed;
pub mod branch;
pub mod construct;
pub mod error;
#[cfg(feature = "macros")]
#[doc(hidden)]
pub mod format;
pub mod iterator;
pub mod lines;
pub mod main;
pub mod panic;
// With er-unsync, both the boxed error and the guard conversion match. The ambiguity
// also rejects a static guard, which would otherwise stay locked inside the tree.
#[cfg(feature = "std")]
pub mod poison;
pub mod presentation;
pub mod render;
pub mod result;
pub mod saved;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
pub mod shared;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
pub mod shared_tree;
pub mod snapshot;
#[cfg(feature = "macros")]
#[doc(hidden)]
pub mod source;
pub mod testing;
pub mod tree;
pub mod walk;
