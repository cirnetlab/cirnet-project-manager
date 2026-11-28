#![cfg(feature = "native")]

#[path = "../examples/qualified_consumer/workflow.rs"]
mod workflow;

#[test]
fn qualifies_the_public_project_manager_workflow() {
    let scratch = tempfile::tempdir().unwrap();
    workflow::run(&scratch.path().join("qualification")).unwrap();
}
