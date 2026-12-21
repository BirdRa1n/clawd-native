//! Connects the agents: installs and removes their hooks. Nothing here runs on its own; the user
//! asks for it.

pub mod claude;
pub mod codex;
mod file;
pub mod install;
pub mod node;
pub mod plugins;
mod program;
pub mod registry;
mod toml_hooks;

pub use program::search_folders;
