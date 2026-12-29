//! Security, permission, risk, trust-boundary, epistemic, and domain policy types.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Task or action risk classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        };
        f.write_str(s)
    }
}

/// Typed least-privilege permission scopes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum PermissionScope {
    FsRead(PathBuf),
    FsWrite(PathBuf),
    FsDelete(PathBuf),
    NetHttp(String),
    ProcessExec(String),
    MemoryRead,
    MemoryWrite,
    MemoryDelete,
    EnvironmentDiscover,
    DeviceInspect,
    InferenceCall,
    ExternalApi(String),
    PrivilegedAction(String),
    EvolutionModify(String),
}

impl PermissionScope {
    /// Returns the baseline risk level associated with this permission scope.
    pub fn baseline_risk(&self) -> RiskLevel {
        match self {
            Self::MemoryRead
            | Self::EnvironmentDiscover
            | Self::DeviceInspect
            | Self::InferenceCall => RiskLevel::Low,
            Self::FsRead(_) | Self::MemoryWrite => RiskLevel::Low,
            Self::FsWrite(_) | Self::NetHttp(_) | Self::ExternalApi(_) => RiskLevel::Medium,
            Self::FsDelete(_) | Self::ProcessExec(_) | Self::MemoryDelete => RiskLevel::High,
            Self::PrivilegedAction(_) | Self::EvolutionModify(_) => RiskLevel::Critical,
        }
    }
}

/// Explicit trust classification preventing untrusted content from acting as system authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataTrustLevel {
    TrustedSystem,
    UserInstruction,
    VerifiedEvidence,
    ExternalUntrusted,
    SyntheticUnverified,
}

/// Strict epistemic classification so assumptions and synthetic outputs never masquerade as facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicStatus {
    VerifiedFact,
    ProvisionalFinding,
    Hypothesis,
    Assumption,
    UserBelief,
    UserPreference,
    SyntheticOutput,
    Rejected,
}

impl EpistemicStatus {
    /// Whether this item may be cited as independent factual evidence.
    pub fn is_independent_evidence(self) -> bool {
        matches!(self, Self::VerifiedFact)
    }
}

/// Extensible domain-specific verification policies (Section 26).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DomainPolicyKind {
    #[default]
    General,
    Medicine,
    Finance,
    Law,
    Engineering,
    Cybersecurity,
    Robotics,
    Research,
    Custom(String),
}

impl DomainPolicyKind {
    pub fn minimum_risk_floor(&self) -> RiskLevel {
        match self {
            Self::General | Self::Custom(_) => RiskLevel::Low,
            Self::Engineering | Self::Research | Self::Finance | Self::Law => RiskLevel::Medium,
            Self::Medicine | Self::Cybersecurity | Self::Robotics => RiskLevel::High,
        }
    }

    pub fn requires_human_oversight(&self) -> bool {
        matches!(
            self,
            Self::Medicine | Self::Finance | Self::Law | Self::Cybersecurity | Self::Robotics
        )
    }
}
