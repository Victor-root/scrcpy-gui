//! What the engine knows about the devices around: who is connected, how to
//! call them, and what is advertising itself on the network.

mod model;
mod naming;
mod outcome;
mod registry;

pub use model::{Device, DeviceSnapshot};
pub(crate) use naming::{friendly_name_command, parse_friendly_name};
pub(crate) use outcome::is_connection_failure;
pub use outcome::{ConnectResult, PairResult, ScanReport};
pub(crate) use registry::DeviceRegistry;
