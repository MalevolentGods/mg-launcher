use manager::{
    diagnostics::{Outcome, record},
    operation::Phase,
};
#[test]
fn bounded_records() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("ops.log");
    let id = uuid::Uuid::new_v4();
    for _ in 0..40 {
        record(&file, id, Phase::Staging, Outcome::Busy, 23, 512).unwrap();
    }
    for path in [file.clone(), file.with_extension("previous")] {
        let body = std::fs::read_to_string(path).unwrap();
        assert!(
            body.len() <= 512
                && body.contains(&id.to_string())
                && !body.contains('/')
                && !body.contains('?')
        );
    }
}
