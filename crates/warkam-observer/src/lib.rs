//! Universal Observer Engine (2), Verification Engine (37), Proof-of-Completion Engine (38),
//! and live closed-loop stream monitoring.

pub mod code_check;
pub mod directive_engine;
pub mod plan;
pub mod stream_monitor;
pub mod syntax_check;
pub mod verifier;

pub use code_check::{inspect_generated_output, CodeCheckReport};
pub use directive_engine::{ClosedLoopObserver, DirectiveDeduplicator};
pub use plan::ReviewPlan;
pub use stream_monitor::DeterministicStreamMonitor;
pub use syntax_check::{check_python_ast, inspect_python_blocks_ast, PythonAstStatus};
pub use verifier::{
    MetaObserverAssessment, ObserverIntervention, TaskObserver, UniversalVerificationEngine,
};
