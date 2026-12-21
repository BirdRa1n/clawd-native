//! Connects the agents: installs and removes their hooks. Nothing here runs on its own; the user
//! asks for it.

pub mod claude;
pub mod node;
pub mod registry;
mod program;

pub use program::search_folders;
