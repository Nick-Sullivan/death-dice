//! The Death Dice game backend, with no AWS in it.
//!
//! `Router` takes a `Request` (from a Lambda event, a local websocket or a test) and runs the matching
//! service against the `Store`, `ClientNotifier` and `EventPublisher` it was built with.

pub mod account;
pub mod attr;
pub mod error;
pub mod memory;
pub mod models;
pub mod progress;
pub mod router;
pub mod rules;
pub mod services;
pub mod store;
pub mod timing;
pub mod wire_json;

pub use error::{GameError, Result};
pub use router::{Request, Router, Status};
pub use services::{Config, Services};
