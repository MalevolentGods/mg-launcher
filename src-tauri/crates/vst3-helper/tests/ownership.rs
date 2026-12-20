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

#[test]
fn linked_ledger_never_initializes_a_neighbor() {
    let tmp = tempfile::tempdir().unwrap();
    let other = tmp.path().join("neighbor");
    std::fs::write(&other, []).unwrap();
    std::fs::hard_link(&other, tmp.path().join("fixture-ownership.db")).unwrap();
    assert!(Ledger::isolated(tmp.path()).is_err());
    assert_eq!(std::fs::metadata(other).unwrap().len(), 0);
}

#[test]
fn shared_slot_cannot_be_claimed_under_another_class() {
    let tmp = tempfile::tempdir().unwrap();
    let mut ledger = Ledger::isolated(tmp.path()).unwrap();
    let claim = Claim {
        owner: "alice",
        product: "fixture-gain",
        component: "vst3",
        class: "4D47544553544741494E303030303031",
        nonce: "first",
        generation: "one",
        digest: &"a".repeat(64),
    };
    ledger.prepare(&claim, "alice", true).unwrap();
    let shadow = Claim {
        class: "4D47544553544741494E303030303032",
        owner: "bob",
        nonce: "second",
        ..claim
    };
    assert!(ledger.prepare(&shadow, "bob", true).is_err());
}

#[test]
fn rollback_requires_exact_previous_state_and_retires_the_nonce() {
    use vst3_helper::store::Receipt;
    let tmp = tempfile::tempdir().unwrap();
    let mut db = Ledger::isolated(tmp.path()).unwrap();
    let first = Claim {
        owner: "alice",
        product: "fixture-gain",
        component: "vst3",
        class: "4D47544553544741494E303030303031",
        nonce: "first",
        generation: "one",
        digest: &"a".repeat(64),
    };
    db.prepare(&first, "alice", true).unwrap();
    assert!(db.rollback(&first, "bob", None).is_err());
    assert!(db.rollback(&first, "alice", Some(first.digest)).is_err());
    db.rollback(&first, "alice", None).unwrap();
    drop(db);
    let mut db = Ledger::isolated(tmp.path()).unwrap();
    assert!(!db.pending(first.nonce).unwrap());
    assert!(db.prepare(&first, "alice", true).is_err());
    let installed = Claim {
        owner: "bob",
        nonce: "second",
        generation: "two",
        ..first
    };
    db.prepare(&installed, "bob", true).unwrap();
    db.acknowledge(installed.nonce, "bob", installed.digest)
        .unwrap();
    let update = Claim {
        nonce: "third",
        generation: "three",
        digest: &"b".repeat(64),
        ..installed
    };
    db.prepare(&update, "bob", true).unwrap();
    assert!(db.rollback(&update, "bob", None).is_err());
    assert!(db.rollback(&update, "bob", Some(update.digest)).is_err());
    assert!(
        db.rollback(
            &Claim {
                component: "other",
                ..update
            },
            "bob",
            Some(installed.digest)
        )
        .is_err()
    );
    assert!(db.pending(update.nonce).unwrap());
    db.rollback(&update, "bob", Some(installed.digest)).unwrap();
    assert_eq!(db.receipt(&installed, "bob").unwrap(), Receipt::Applied);
    assert!(db.acknowledge(update.nonce, "bob", update.digest).is_err());
    assert!(
        db.prepare(
            &Claim {
                nonce: "fourth",
                ..update
            },
            "bob",
            true
        )
        .is_err()
    );
    assert!(db.rollback(&installed, "bob", None).is_err());
}

#[test]
fn confirmed_removal_releases_only_the_current_slot_and_prevents_replay() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = Ledger::isolated(tmp.path()).unwrap();
    let first = Claim {
        owner: "alice",
        product: "fixture-gain",
        component: "vst3",
        class: "4D47544553544741494E303030303031",
        nonce: "install",
        generation: "one",
        digest: &"a".repeat(64),
    };
    db.prepare(&first, "alice", true).unwrap();
    db.acknowledge(first.nonce, "alice", first.digest).unwrap();
    let update = Claim {
        nonce: "update",
        generation: "two",
        digest: &"b".repeat(64),
        ..first
    };
    db.prepare(&update, "alice", true).unwrap();
    assert!(db.finish_removal(&first, "alice", true, true).is_err());
    db.acknowledge(update.nonce, "alice", update.digest)
        .unwrap();
    assert!(db.finish_removal(&first, "alice", true, true).is_err());
    assert!(db.finish_removal(&update, "bob", true, true).is_err());
    assert!(db.finish_removal(&update, "alice", false, true).is_err());
    assert!(db.finish_removal(&update, "alice", true, false).is_err());
    db.finish_removal(&update, "alice", true, true).unwrap();
    drop(db);
    let mut db = Ledger::isolated(tmp.path()).unwrap();
    assert!(db.receipt(&update, "alice").is_err());
    for retired in [first, update] {
        assert!(db.prepare(&retired, "alice", true).is_err());
    }
    let other = Claim {
        owner: "bob",
        nonce: "fresh",
        generation: "three",
        ..first
    };
    db.prepare(&other, "bob", true).unwrap();
    assert!(db.finish_removal(&update, "alice", true, true).is_err());
    db.acknowledge(other.nonce, "bob", other.digest).unwrap();
}
