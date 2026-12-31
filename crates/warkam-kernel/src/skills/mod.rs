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
fn candidates(
    objective: &str,
    requested: Option<&[String]>,
    has_images: bool,
) -> Vec<&'static Skill> {
    if let Some(ids) = requested {
        return ids
            .iter()
            .filter_map(|id| CATALOG.iter().find(|s| s.id == id))
            .collect();
    }
    // Bound and normalize the input once, then reuse it across the catalogue.
    let mut query = String::from(" ");
    for c in objective.chars().take(4096) {
        // Devanagari vowel signs, nukta, nasal marks and virama belong to the word.
        if c.is_alphanumeric()
            || matches!(c, '\u{0900}'..='\u{0903}' | '\u{093a}'..='\u{094f}' | '\u{0951}'..='\u{0957}' | '\u{0962}'..='\u{0963}')
        {
            query.push(c.to_ascii_lowercase());
        } else if !query.ends_with(' ') {
            query.push(' ');
        }
    }
    query.push(' ');
    let has = |phrase: &str| {
        query.match_indices(phrase).any(|(i, matched)| {
            let before = &query[..i];
            before.ends_with(' ')
                && query.as_bytes()[i + matched.len()] == b' '
                && ![" मत ", " नहीं ", " mat ", " nahi "]
                    .iter()
                    .any(|negative| query[i + matched.len()..].starts_with(negative))
                && !["not ", "don t ", "no ", "without ", "skip ", "मत ", "mat "]
                    .iter()
                    .any(|negative| before.ends_with(negative))
        })
    };
    let any = |terms: &str| terms.split('|').any(has);
    let fixing = any("fix|repair|resolve|debug");
    let code = any("code|function|script|codebase|patch|program|repository|repo");
    let writing = any("create|write|make|build|draft|prepare|generate|compose");
    let review = any("check|review|inspect|audit|assess");
    let transcribe = any("extract|transcribe|ocr|copy|handwriting|read|text from|image to text");
    let bug = any("keeps crashing|keeps failing|app crashes|stack trace|traceback")
        || (fixing && (code || any("bug|error|crash|issue in the app|build")));
    let repo = any("codebase|repository|repo|monorepo");
    let upgrade = repo && any("upgrade|modernize|modernise|migrate|restructure|upgrade karo");
    let stack = any("rust|python|javascript|typescript|kotlin|java|react|swift|golang|node js");
    let ui = any("responsive|mobile friendly|accessible")
        && any("website|webpage|landing page|interface|dashboard|component|app")
        && any("create|make|build|design|implement|develop");
    let api = any("api endpoint|rest api|graphql api|http handler");
    let delivery = (writing || any("implement|develop|likho|banao|बनाओ"))
        && ((stack && any("function|parser|class|component|cli|script|app|service|module|कोड"))
            || api);
    let bug = bug
        || any("compiler error|compilation error|build failed|failing build|failing test|tests fail|segmentation fault|panic in|runtime error|type error|build toot gaya");
    let skip_tests = [
        "no tests",
        "without tests",
        "skip tests",
        "not write tests",
        "don t write tests",
        "don t add tests",
        "not add tests",
        "no unit tests",
        "without unit tests",
        "skip unit tests",
        "tests mat likho",
        "परीक्षण मत लिखो",
    ]
    .iter()
    .any(|phrase| query.contains(phrase));
    let mut matches = Vec::new();
    for skill in CATALOG {
        if skill.id == "test-design" && skip_tests {
            continue;
        }
        // Direct requests take precedence over inferred companion skills.
        let direct = skill
            .triggers
            .split('|')
            .filter(|p| has(p))
            .map(str::len)
            .max();
        let inferred = match skill.id {
            "debug" => bug,
            "code-review" => upgrade || (review && (code || repo || any("diff|pull request"))),
            "refactor" => upgrade,
            "api-design" => delivery && api,
            "coding" => {
                delivery
                    || (writing
                        && any("function|script|program|app|component|cli|website|webpage|html|html5|landing page"))
            }
            "ui-design" => {
                ui || (any("design|improve|fix|build|create")
                    && any("ui|ux|interface|layout|kiosk|dashboard|wireframe"))
            }
            "email" => writing && any("email|mail|reply"),
            "report" => writing && any("report|brief|sop"),
            "study-notes" => writing && any("notes|revision sheet"),
            "quiz" => writing && any("questions|quizzes"),
            "legal" => {
                (review || writing) && any("contract|agreement|lease|nda|non disclosure")
            }
            "slides" => writing && any("slide|deck|ppt|presentation"),
            "data" => any("analyse|analyze|explore") && any("dataset|data|csv|trends"),
            "charts" => writing && any("chart|graph|charts|graphs|svg|diagram"),
            "ideation" => writing && any("pitch|storyboard|tagline"),
            "roadmap" => writing && any("plan|timeline"),
            "performance" => any("optimize|optimise|speed up") && code,
            "ocr" => has_images && transcribe,
            "visual" => has_images && !transcribe,
            _ => false,
        };
        let companion = match skill.id {
            "test-design" => bug || upgrade || delivery,
            "data" => any("bar chart|line chart|pie chart") && any("csv|dataset"),
            "math-check" => any("thermal resistance|deflection|junction temp|dimensional"),
            "risk" => any("emergency stop|loto|lockout|reflow soldering|thermal runaway"),
            "accessibility" => ui || any("wcag|touch target|contrast ratio|kiosk"),
            _ => false,
        };
        if let Some(length) = direct {
            matches.push((length + 2, skill));
        } else if inferred || companion {
            matches.push((if inferred { 2 } else { 1 }, skill));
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
        Self::for_input(objective, requested, profile, available, blocked, false)
    }

    pub fn for_input(
        objective: &str,
        requested: Option<&[String]>,
        profile: ResourceProfile,
        available: usize,
        blocked: Option<&'static str>,
        visual: bool,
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
        for skill in candidates(intent, requested, visual) {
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
            let named = candidates(s.name, None, false);
            assert!(named.iter().any(|x| x.id == s.id));
            assert!(!s.guide.is_empty());
            for phrase in s.triggers.split('|') {
                assert!(!phrase.is_empty() && phrase.trim() == phrase);
                let found = candidates(phrase, None, false);
                assert!(found.iter().any(|x| x.id == s.id));
            }
        }
    }

    #[test]
    fn auto_combines_intent_and_input_without_manual_selection() {
        let auto = |text, images| {
            let plan = SkillPlan::for_input(text, None, Balanced, 4096, None, images);
            plan.steps.into_iter().map(|s| s.id).collect::<Vec<_>>()
        };
        assert_eq!(
            auto("My app keeps crashing", false),
            ["debug", "test-design"]
        );
        assert_eq!(auto("Fix my code without tests", false), ["debug"]);
        assert_eq!(auto("Write a short formal email", false), ["email"]);
        assert_eq!(auto("What is shown here?", true), ["visual"]);
        assert_eq!(
            auto("Read this and make flash cards", true),
            ["ocr", "quiz"]
        );
        assert_eq!(auto("Read this and make flash cards", false), ["quiz"]);
        assert!(auto("Don't translate this", false).is_empty());
        assert!(auto("Hello [Attached File: debug.rs] write tests", false).is_empty());
        let off = SkillPlan::for_input("read this", Some(&[]), Balanced, 4096, None, true);
        assert!(off.steps.is_empty());
    }

    #[test]
    fn coding_composes_only_relevant_steps_within_device_limits() {
        let steps = |text, profile| {
            SkillPlan::compose(text, None, profile, 4096, None)
                .steps
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        let upgrade = "Upgrade the full codebase";
        assert_eq!(
            steps(upgrade, Balanced),
            ["code-review", "refactor", "test-design"]
        );
        assert_eq!(steps(upgrade, Constrained), ["code-review", "refactor"]);
        assert_eq!(steps(upgrade, Critical), ["code-review"]);
        assert_eq!(
            steps("Write a Rust parser without unit tests", Balanced),
            ["coding"]
        );
        assert_eq!(
            steps("Build a responsive React component", Balanced),
            ["coding", "ui-design", "test-design", "accessibility"]
        );
        assert!(steps("Explain a Rust parser", Balanced).is_empty());
    }

    #[test]
    fn multilingual_routing_regression() {
        let mut expected = 0;
        let mut selected = 0;
        let mut hits = 0;
        let cases = include_str!("../../tests/skill-routing.tsv");
        assert!(cases.lines().count() >= 250);
        for row in cases.lines() {
            let (ids, text) = row.split_once('\t').expect("expected labels and request");
            let wanted: Vec<_> = ids.split(',').filter(|s| *s != "-").collect();
            let plan = SkillPlan::for_input(text, None, Balanced, 4096, None, false);
            if wanted.is_empty() {
                assert!(plan.steps.is_empty(), "unexpected match for {text}");
            }
            expected += wanted.len();
            selected += plan.steps.len();
            hits += plan.steps.iter().filter(|s| wanted.contains(&s.id)).count();
        }
        println!("Skill labels matched {hits}, selected {selected}, expected {expected}");
        assert!(hits * 100 >= selected * 90, "precision below 90%");
        assert!(hits * 100 >= expected * 85, "recall below 85%");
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
