//! The OS's random bytes, and a seed's in their place. A proxy crate: `getrandom`, the one source of
//! the workspace's OS random bytes, is called here alone, as `clippy.toml` denies it every other
//! crate (02-engine-core.md, One source of OS random bytes).

#![expect(
    clippy::disallowed_methods,
    reason = "the one crate that reads the OS's random bytes, which clippy.toml denies the others"
)]

mod random;

pub use crate::random::Random;
