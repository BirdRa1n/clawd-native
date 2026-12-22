//! Connects the agents: installs and removes their hooks. Nothing here runs on its own; the user
//! asks for it.

pub mod antigravity;
pub mod claude;
pub mod cli_plugins;
pub mod codex;
pub mod codex_log;
pub mod codex_queue;
pub mod custom;
mod file;
pub mod install;
pub mod kiro_log;
mod kirocrew;
pub mod node;
pub mod plugins;
mod program;
pub mod registry;
mod system;
mod toml_hooks;
mod windows_command;

pub use program::search_folders;
pub use system::without_window;
