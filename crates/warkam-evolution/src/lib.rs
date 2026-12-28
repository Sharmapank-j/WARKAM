//! Self-Learning (43), Meta-Learning (44), Verified Skill Evolution (45),
//! Controlled Self-Evolution (46), and Evolution Governance (47).

pub mod engine;

pub use engine::{
    EvolutionGovernanceEngine, EvolutionProposal, EvolutionStage, ExperienceRecord,
    ExperienceStore, MetaLearningTracker, SelfEvolutionEngine, SkillManifest, SkillRegistry,
    TeamRunFeedback, TeamTierStats,
};
