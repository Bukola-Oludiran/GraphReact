//! A lab for running experiments with real models, on top of the kernel.
//!
//! Nothing here is part of the kernel, and nothing here changes it. See
//! `docs/lab/README.md` for the design, the rulings on it and the limits.
//!
//! - `stub`: a stub model server, for tests only, behind the `stub`
//!   feature.

pub mod http;
#[cfg(feature = "stub")]
pub mod stub;

pub use http::{Endpoint, EndpointError};
