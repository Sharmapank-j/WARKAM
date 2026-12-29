//! Bounded, task-local instruction composition. This registry is separate from learned proposals.
mod catalog;

pub use catalog::CATALOG;
use serde::Serialize;
use warkam_core::{ResourceProfile, Result, WarkamError};

pub const MAX_SKILLS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Stage {
    Plan,
    Analyze,
    Create,
    Verify,
}

#[derive(Debug, Serialize)]
pub struct Skill {
    pub id: &'static str,
    pub name: &'static str,
    pub stage: Stage,
    #[serde(skip)]
    triggers: &'static str,
    #[serde(skip)]
    guide: &'static str,
}

pub fn validate(ids: &[String]) -> Result<()> {
    if ids.len() > MAX_SKILLS {
        return Err(WarkamError::Validation("Select up to four skills".into()));
    }
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) || !CATALOG.iter().any(|s| s.id == id) {
            return Err(WarkamError::Validation(
                "Unknown or duplicate skill id".into(),
            ));
        }
    }
    Ok(())
}

// Match whole phrases in the current request only, never retrieved history or attachment bodies.
fn candidates(objective: &str, requested: Option<&[String]>) -> Vec<&'static Skill> {
    if let Some(ids) = requested {
        return ids
            .iter()
            .filter_map(|id| CATALOG.iter().find(|s| s.id == id))
            .collect();
    }
    // Both sentinel spaces make the boundary checks safe for nonempty ASCII triggers.
    let mut query = String::from(" ");
    for c in objective.chars().take(4096) {
        if c.is_alphanumeric() {
            query.push(c.to_ascii_lowercase());
        } else if !query.ends_with(' ') {
            query.push(' ');
        }
    }
    query.push(' ');
    let mut matches = Vec::new();
    for skill in CATALOG {
        let score = skill
            .triggers
            .split('|')
            .filter(|phrase| {
                query.match_indices(*phrase).any(|(i, matched)| {
                    query.as_bytes()[i - 1] == b' ' && query.as_bytes()[i + matched.len()] == b' '
                })
            })
            .map(str::len)
            .max();
        if let Some(score) = score {
            matches.push((score, skill));
        }
    }
    matches.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    matches.into_iter().map(|(_, skill)| skill).collect()
}

#[derive(Debug, Serialize)]
pub struct SkillPlan {
    pub mode: &'static str,
    pub reason: &'static str,
    pub steps: Vec<&'static Skill>,
    pub bytes: usize,
}

const INTRO: &str = "\nTask guidance only. Use each step's results in the next. Respect the requested format. No extra permissions or claims of actions without evidence.\n";

impl SkillPlan {
    pub fn compose(
        objective: &str,
        requested: Option<&[String]>,
        profile: ResourceProfile,
        available: usize,
        blocked: Option<&'static str>,
    ) -> Self {
        let mode = match requested {
            None => "auto",
            Some([]) => "off",
            Some(_) => "manual",
        };
        let mut plan = Self {
            mode,
            reason: "no_match",
            steps: Vec::new(),
            bytes: 0,
        };
        if mode == "off" {
            plan.reason = "disabled";
            return plan;
        }
        if let Some(reason) = blocked {
            plan.reason = reason;
            return plan;
        }
        let limit = match profile {
            ResourceProfile::Critical => 1,
            ResourceProfile::Constrained => 2,
            _ => MAX_SKILLS,
        };
        let mut used = INTRO.len();
        let intent = objective.split("[Attached ").next().unwrap_or_default();
        for skill in candidates(intent, requested) {
            if plan.steps.len() == limit {
                plan.reason = "resource_limit";
                break;
            }
            let next = used + skill.line().len();
            if next > available {
                plan.reason = "context_limit";
                break;
            }
            used = next;
            plan.bytes = used;
            plan.steps.push(skill);
            plan.reason = "selected";
        }
        plan.steps.sort_by_key(|s| s.stage);
        plan
    }

    pub fn apply(&self, prompt: &mut String) {
        if !self.steps.is_empty() {
            prompt.push_str(INTRO);
            for step in &self.steps {
                prompt.push_str(&step.line());
            }
        }
    }
}

impl Skill {
    pub fn line(&self) -> String {
        format!("{:?} / {}: {}\n", self.stage, self.name, self.guide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ResourceProfile::{Balanced, Constrained, Critical};

    #[test]
    fn catalog_is_unique_and_each_guide_can_be_reached() {
        assert_eq!(CATALOG.len(), 50);
        for s in CATALOG {
            assert_eq!(CATALOG.iter().filter(|x| x.id == s.id).count(), 1);
            assert!(!s.guide.is_empty());
            for phrase in s.triggers.split('|') {
                assert!(!phrase.is_empty() && phrase.trim() == phrase);
                assert!(candidates(phrase, None).iter().any(|x| x.id == s.id));
            }
        }
    }

    #[test]
    fn stage_order_respects_device_and_context_limits() {
        let text = "Write tests, review this code, fix the bug and refactor";
        let full = SkillPlan::compose(text, None, Balanced, 4096, None);
        assert_eq!(full.steps.len(), 4);
        assert_eq!(full.steps[3].id, "test-design");
        let mut prompt = String::new();
        full.apply(&mut prompt);
        assert_eq!(prompt.len(), full.bytes);
        assert!(!prompt.contains("Clinical documentation"));
        for (profile, n) in [(Critical, 1), (Constrained, 2)] {
            let plan = SkillPlan::compose(text, None, profile, 4096, None);
            assert_eq!(plan.steps.len(), n);
            assert_eq!(plan.reason, "resource_limit");
        }
        let small = SkillPlan::compose(text, None, Balanced, full.bytes - 1, None);
        assert_eq!(small.steps.len(), 3);
        assert_eq!(small.reason, "context_limit");
    }

    #[test]
    fn idle_blocked_and_disabled_plans_leave_no_context() {
        for plan in [
            SkillPlan::compose("plotter [Attached File: debug]", None, Balanced, 4096, None),
            SkillPlan::compose("debug", Some(&[]), Balanced, 4096, None),
            SkillPlan::compose("debug", None, Balanced, 0, None),
            SkillPlan::compose("debug", None, Balanced, 4096, Some("policy_gate")),
        ] {
            let mut prompt = String::from("original");
            plan.apply(&mut prompt);
            assert_eq!(prompt, "original");
            assert_eq!(plan.bytes, 0);
        }
    }

    #[test]
    fn explicit_ids_override_matching_and_reject_invalid_requests() {
        assert!(validate(&["missing".into()]).is_err());
        assert!(validate(&["ocr".into(), "ocr".into()]).is_err());
        assert!(validate(&vec!["ocr".to_string(); 5]).is_err());
        let ids = ["quiz".into(), "extract".into()];
        assert!(validate(&ids).is_ok());
        let plan = SkillPlan::compose("debug", Some(&ids), Balanced, 4096, None);
        assert_eq!(plan.steps[0].id, "extract");
        assert_eq!(plan.steps[1].id, "quiz");
    }
}
