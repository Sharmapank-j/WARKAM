//! Universal Observer Engine (2), Verification Engine (37), and Proof-of-Completion Engine (38).

pub mod plan;
pub mod verifier;

pub use plan::ReviewPlan;

pub use verifier::{
    MetaObserverAssessment, ObserverIntervention, TaskObserver, UniversalVerificationEngine,
};
