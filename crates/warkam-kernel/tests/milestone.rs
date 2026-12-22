//! End-to-end integration test executing all 7 mandatory Section 41 milestone scenarios.

use warkam_core::WarkamConfig;
use warkam_kernel::WarkamKernel;

#[tokio::test]
async fn milestone_vertical_slice_all_seven_scenarios_pass() {
    let temp = std::env::temp_dir().join(format!("warkam_ms_{}", uuid::Uuid::new_v4()));
    let data_dir = temp.join("data");
    let isolated_ws = temp.join("isolated_ws");
    std::fs::create_dir_all(&isolated_ws).expect("create isolated workspace");

    let config = WarkamConfig {
        data_dir,
        workspace_root: isolated_ws.clone(),
        ..WarkamConfig::default()
    };
    let mut kernel = WarkamKernel::initialize(config).await.expect("init kernel");
    let report = kernel
        .run_milestone_suite(&isolated_ws)
        .await
        .expect("run milestone suite");

    for s in &report.scenarios {
        assert!(
            s.passed,
            "Scenario {} ({}) failed: status={} evidence={}",
            s.id, s.name, s.status, s.evidence
        );
    }
    assert_eq!(report.passed, 7);
    assert!(report.audit_chain_entries >= 7);

    let _ = std::fs::remove_dir_all(&temp);
}
