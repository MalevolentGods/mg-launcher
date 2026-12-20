// Run against a disposable database. No system service or elevation.
use vst3_helper::store::{Claim, Ledger};
#[test]
fn rejects_replay_and_preserves_pending_receipts() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ledger = Ledger::isolated(tmp.path()).unwrap();
    let mut c = Claim {
        owner: "user",
        product: "fixture-gain",
        component: "vst3",
        class: "4D47544553544741494E303030303031",
        generation: "gen1",
        nonce: "one",
        digest: &"a".repeat(64),
    };
    assert!(ledger.prepare(&c, "other", true).is_err());
    assert!(ledger.prepare(&c, "user", false).is_err());
    ledger.prepare(&c, "user", true).unwrap();
    assert!(ledger.prepare(&c, "user", true).is_err());
    assert!(ledger.acknowledge("one", "other", c.digest).is_err());
    assert!(ledger.acknowledge("one", "user", &"b".repeat(64)).is_err());
    drop(ledger);
    let mut ledger = Ledger::isolated(tmp.path()).unwrap();
    assert!(ledger.pending("one").unwrap());
    ledger.acknowledge("one", "user", c.digest).unwrap();
    assert!(!ledger.pending("one").unwrap());
    assert!(ledger.prepare(&c, "user", true).is_err());
    c.owner = "other";
    c.nonce = "two";
    assert!(ledger.prepare(&c, "other", true).is_err());
}

#[test]
fn lost_acknowledgement_is_read_only_and_bound_to_current_claim() {
    use vst3_helper::store::Receipt;
    let tmp = tempfile::tempdir().unwrap();
    let mut ledger = Ledger::isolated(tmp.path()).unwrap();
    let hash = "a".repeat(64);
    let mut c = Claim {
        owner: "alice",
        product: "fixture-gain",
        component: "vst3",
        class: "4D47544553544741494E303030303031",
        generation: "first",
        nonce: "install",
        digest: &hash,
    };
    assert!(ledger.prepare(&c, "alice", false).is_err());
    assert!(!ledger.pending(c.nonce).unwrap());
    ledger.prepare(&c, "alice", true).unwrap();
    assert_eq!(ledger.receipt(&c, "alice").unwrap(), Receipt::Pending);
    let mut peer = Ledger::isolated(tmp.path()).unwrap();
    assert!(peer.receipt(&c, "bob").is_err());
    assert!(
        peer.prepare(
            &Claim {
                nonce: "racing",
                generation: "different",
                ..c
            },
            "alice",
            true
        )
        .is_err()
    );
    ledger.acknowledge(c.nonce, "alice", c.digest).unwrap();
    drop(ledger);
    drop(peer);
    let mut reopened = Ledger::isolated(tmp.path()).unwrap();
    for _ in 0..2 {
        assert_eq!(reopened.receipt(&c, "alice").unwrap(), Receipt::Applied);
    }
    assert!(reopened.acknowledge(c.nonce, "alice", c.digest).is_err());
    assert!(
        reopened
            .receipt(
                &Claim {
                    component: "docs",
                    ..c
                },
                "alice"
            )
            .is_err()
    );
    assert!(
        reopened
            .receipt(
                &Claim {
                    generation: "other",
                    ..c
                },
                "alice"
            )
            .is_err()
    );
    let old = c;
    c.nonce = "update";
    assert!(reopened.prepare(&c, "alice", true).is_err());
    c.generation = "second";
    reopened.prepare(&c, "alice", true).unwrap();
    reopened.acknowledge(c.nonce, "alice", c.digest).unwrap();
    assert!(reopened.receipt(&old, "alice").is_err());
    assert_eq!(reopened.receipt(&c, "alice").unwrap(), Receipt::Applied);
}
