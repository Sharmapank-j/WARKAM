//! Security architecture independent of model-generated instructions.

pub mod audit;
pub mod policy;

pub use audit::{AuditEntry, AuditLedger};
pub use policy::{
    EmergencyStop, PathGuard, PermissionDecision, PermissionEngine, PromptBoundaryGuard,
    ProtectedPolicyKernel, RiskAssessment, RiskEngine, SanitizedData,
};
