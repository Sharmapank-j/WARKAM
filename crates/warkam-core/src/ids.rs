//! Strongly typed entity identifiers with JSON serialization.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! define_id {
    ($name:ident, $prefix:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new() -> Self {
                Self(format!("{}_{}", $prefix, Uuid::new_v4()))
            }

            pub fn from_raw(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id!(TaskId, "tsk");
define_id!(SessionId, "ses");
define_id!(ObserverId, "obs");
define_id!(AgentId, "agt");
define_id!(CapabilityId, "cap");
define_id!(SkillId, "skl");
define_id!(CheckpointId, "chk");
define_id!(MemoryId, "mem");
define_id!(KnowledgeNodeId, "knw");
define_id!(EventId, "evt");
define_id!(ProposalId, "prp");
define_id!(DeviceId, "dev");
define_id!(EvidenceId, "evd");
define_id!(ExperienceId, "exp");
define_id!(SquadId, "sqd");
define_id!(WorkUnitId, "wku");
define_id!(ArtifactId, "art");
define_id!(DirectiveId, "dir");
