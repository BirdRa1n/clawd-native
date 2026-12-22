//! Feishu and Lark: approvals and questions as interactive cards, answered over the app's long
//! connection, as the original's `feishu-approval-*.js`. Only the bound approver's tap decides.

pub mod api;
pub mod cards;
pub mod runner;
pub mod settings;
pub mod ws;
