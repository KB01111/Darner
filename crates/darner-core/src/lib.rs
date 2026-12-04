//! Shared plumbing for every Darner crate and tool.
//!
//! * [`config`]: where the user's files live (never inside the repository).
//! * [`policy`]: the runtime half of rule #1, refusing to write
//!   game-derived data into the source tree.
//! * [`logging`]: one tracing setup for all binaries.
//! * [`pad`]: the keys of the keyboard's stand-in gamepad.

pub mod config;
pub mod folders;
pub mod i18n;
pub mod logging;
pub mod pad;
pub mod policy;
pub mod profile;
pub mod renamed;

#[doc(hidden)]
#[cfg(feature = "profile-tracy")]
pub use tracy_client as __tracy_client;

pub use config::Config;
pub use policy::{PolicyError, ensure_outside_repo};
