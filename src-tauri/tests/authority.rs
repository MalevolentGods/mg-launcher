use manager::authorize::{Authority, Binding};
use mg_launcher::protocol::Request;
use uuid::Uuid;
#[test]
fn no_raw_authority() {
    for input in [
        r#"{"command":"shell"}"#,
        r#"{"command":"launch","productId":"game","componentId":"game","arguments":["-run"]}"#,
        r#"{"command":"launch","productId":"../x","componentId":"game"}"#,
        r#"{"command":"chooseRoot","purpose":"system"}"#,
        r#"{"command":"preview","productId":"game","action":"install","selection":{"path":"/tmp"}}"#,
        r#"{"command":"preview","productId":"game","action":"execute","selection":{}}"#,
    ] {
        assert!(serde_json::from_str::<Request>(input).is_err(), "{input}");
    }
}
#[test]
fn caller_revision_and_replay() {
    let mut a = Authority::default();
    let b = Binding {
        product: "fixture-score".into(),
        action: "install".into(),
        source: None,
        release: 101,
        closure: vec!["portable".into()],
        digests: vec!["a".repeat(64)],
        roots: vec![Uuid::new_v4()],
        destinations: vec!["fixture-score".into()],
        policy: 1,
        sequence: 1,
    };
    let req = Uuid::new_v4();
    assert!(a.preview("other", &b, 0).is_err());
    let q = a.preview("main", &b, 0).unwrap();
    let mut stale = b.clone();
    stale.policy += 1;
    assert!(a.confirm("main", q, req, &stale, 1, true).is_err());
    assert!(a.confirm("other", q, req, &b, 1, true).is_err());
    assert!(a.confirm("main", q, req, &b, 1, false).is_err());
    let op = a.confirm("main", q, req, &b, 1, true).unwrap();
    assert_eq!(a.confirm("main", q, req, &b, 200, true).unwrap(), op);
    assert!(a.confirm("main", q, Uuid::new_v4(), &b, 1, true).is_err());
    let next = a.preview("main", &b, 1).unwrap();
    assert!(a.confirm("main", next, req, &b, 1, true).is_err());
    assert!(
        a.confirm("main", next, Uuid::new_v4(), &b, 2, true)
            .is_err()
    );
    a.finish(op);
    assert!(
        a.confirm("main", next, Uuid::new_v4(), &b, 500, true)
            .is_err()
    );
}
