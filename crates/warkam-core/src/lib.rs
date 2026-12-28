//! WARKAM core contracts, types, task model, events, and extensible interfaces.

pub mod config;
pub mod error;
pub mod events;
pub mod ids;
pub mod math;
pub mod orchestration;
pub mod profiles;
pub mod security_types;
pub mod storage;
pub mod task;
pub mod traits;
pub mod version;

pub use config::*;
pub use error::{Result, WarkamError};
pub use events::{EventKind, EventSeverity, ExecutionEvent};
pub use ids::*;
pub use math::eval_math_expression;
pub use orchestration::*;
pub use profiles::*;
pub use security_types::*;
pub use storage::{atomic_write_json, run_command_with_timeout};
pub use task::*;
pub use traits::*;
pub use version::*;
