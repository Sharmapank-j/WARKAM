//! Allocation for the existing sequential specialist loop. This never grants permission.
use serde::Serialize;
use warkam_core::TaskBudget;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ReviewPlan {
    pub reviewers: usize,
    pub reason: &'static str,
}

impl ReviewPlan {
    pub fn allocate(
        budget: &TaskBudget,
        domains: usize,
        deep: bool,
        local_model: bool,
        gates_ok: bool,
        context_headroom: usize,
    ) -> Self {
        let remaining = budget
            .max_inference_calls
            .saturating_sub(budget.inference_calls_used);
        let (reviewers, reason) = if !gates_ok {
            (0, "review_gate_closed")
        } else if !deep {
            (0, "standard_mode")
        } else if !local_model {
            (0, "local_model_required")
        } else if domains < 2 {
            (0, "single_domain")
        } else if context_headroom <= 1500 {
            (0, "context_limit")
        } else {
            // Protect the final call and retain the existing two-slot adapter contract.
            match remaining {
                0 | 1 => (0, "call_limit"),
                2 => (1, "call_limit"),
                _ => (2, "eligible"),
            }
        };
        Self { reviewers, reason }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserves_synthesis_even_after_prior_calls() {
        for (limit, spent, expected) in [(0, 0, 0), (1, 2, 0), (3, 2, 0), (4, 2, 1), (9, 1, 2)] {
            let budget = TaskBudget {
                max_inference_calls: limit,
                inference_calls_used: spent,
                ..Default::default()
            };
            let plan = ReviewPlan::allocate(&budget, 4, true, true, true, 2048);
            assert_eq!(plan.reviewers, expected);
        }
    }

    #[test]
    fn rejects_ineligible_reviews_before_allocation() {
        for (domains, deep, local, safe, space) in [
            (1, true, true, true, 2048),
            (2, false, true, true, 2048),
            (2, true, false, true, 2048),
            (2, true, true, false, 2048),
            (2, true, true, true, 1500),
        ] {
            let budget = TaskBudget::default();
            let plan = ReviewPlan::allocate(&budget, domains, deep, local, safe, space);
            assert_eq!(plan.reviewers, 0);
        }
    }
}
