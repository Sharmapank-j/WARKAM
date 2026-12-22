//! Typed error taxonomy shared across all WARKAM crates.

use thiserror::Error;

pub type Result<T> = std::result::Result<T, WarkamError>;

#[derive(Debug, Error)]
pub enum WarkamError {
    #[error("security policy violation: {0}")]
    PolicyViolation(String),

    #[error("unauthorized operation: {0}")]
    Unauthorized(String),

    #[error("awaiting human authorization: {0}")]
    AwaitingAuthorization(String),

    #[error("emergency stop is active: {0}")]
    EmergencyStop(String),

    #[error("protected governance boundary: {0}")]
    ProtectedBoundary(String),

    #[error("budget exhausted: {0}")]
    BudgetExhausted(String),

    #[error("resource exhausted: {0}")]
    ResourceExhausted(String),

    #[error("observer halted execution: {0}")]
    ObserverHalt(String),

    #[error("stagnation or infinite loop detected: {0}")]
    LoopDetected(String),

    #[error("verification failed: {0}")]
    VerificationFailed(String),

    #[error("capability missing: {0}")]
    CapabilityMissing(String),

    #[error("capability execution failed: {0}")]
    CapabilityFailed(String),

    #[error("inference error ({provider}): {message}")]
    InferenceError { provider: String, message: String },

    #[error("knowledge integrity violation: {0}")]
    KnowledgeIntegrity(String),

    #[error("storage error: {0}")]
    StorageError(String),

    #[error("invalid state transition from {from} to {to}")]
    InvalidTransition { from: String, to: String },

    #[error("task cancelled: {0}")]
    Cancelled(String),

    #[error("operation timed out: {0}")]
    Timeout(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not implemented ({capability}): {reason}")]
    NotImplemented { capability: String, reason: String },
}
