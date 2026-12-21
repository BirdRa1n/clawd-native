//! The phone companion: a read-only page on the local network, paired per device.

mod pwa;
pub mod qr;
pub mod server;
pub mod store;

pub use server::{Info, Phone, Preview, Shown};
