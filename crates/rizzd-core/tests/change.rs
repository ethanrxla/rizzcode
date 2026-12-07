//! The change flow: R-060..R-064.

use rizzd_core::change::{ChangeError, ChangeFlow, ChangeProposal, ChangeStatus};

fn proposal() -> ChangeProposal {
    ChangeProposal {
        id: "C-1".into(),
        reason: "Count characters too".into(),
        spec_diff: "+### R-003 Characters\n".into(),
        test_diff: "+def test_r003_counts_chars(): ...\n".into(),
    }
}

#[test]
fn test_r060_a_change_needs_reason_spec_diff_and_test_diff() {
    let mut p = proposal();
    p.reason = "  ".into();
    assert_eq!(ChangeFlow::propose(p).err(), Some(ChangeError::MissingReason));
    let mut p = proposal();
    p.spec_diff = String::new();
    assert_eq!(ChangeFlow::propose(p).err(), Some(ChangeError::MissingSpecDiff));
    let mut p = proposal();
    p.test_diff = "\n".into();
    assert_eq!(ChangeFlow::propose(p).err(), Some(ChangeError::MissingTestDiff));
    assert!(ChangeFlow::propose(proposal()).is_ok());
}

#[test]
fn test_r061_approvals_move_the_status() {
    let mut a = ChangeFlow::propose(proposal()).unwrap();
    assert_eq!(a.status(), ChangeStatus::AwaitingApproval);
    a.approve_spec();
    assert_eq!(a.status(), ChangeStatus::SpecApproved);
    a.approve_tests();
    assert_eq!(a.status(), ChangeStatus::Approved);

    let mut b = ChangeFlow::propose(proposal()).unwrap();
    b.approve_tests();
    assert_eq!(b.status(), ChangeStatus::TestsApproved);
    b.approve_spec();
    assert_eq!(b.status(), ChangeStatus::Approved);
}

#[test]
fn test_r062_code_may_change_only_after_both_approvals() {
    let mut f = ChangeFlow::propose(proposal()).unwrap();
    assert!(!f.may_change_code());
    f.approve_spec();
    assert!(!f.may_change_code());
    f.approve_tests();
    assert!(f.may_change_code());
}

#[test]
fn test_r063_apply_bumps_the_revision_once() {
    let mut f = ChangeFlow::propose(proposal()).unwrap();
    assert_eq!(f.apply(3).err(), Some(ChangeError::NotApproved));
    f.approve_spec();
    f.approve_tests();
    let entry = f.apply(3).unwrap();
    assert_eq!((entry.from_revision, entry.to_revision), (3, 4));
    assert_eq!(entry.reason, "Count characters too");
    assert_eq!(entry.spec_diff, proposal().spec_diff);
    assert_eq!(entry.test_diff, proposal().test_diff);
    assert_eq!(f.status(), ChangeStatus::Applied);
    assert_eq!(f.apply(4).err(), Some(ChangeError::AlreadyApplied));
}

#[test]
fn test_r064_version_log_entry_shows_both_diffs() {
    let mut f = ChangeFlow::propose(proposal()).unwrap();
    f.approve_spec();
    f.approve_tests();
    let md = f.apply(3).unwrap().to_markdown();
    assert!(md.starts_with("## r3 -> r4: Count characters too\n"), "{md}");
    let spec_at = md.find("```diff\n+### R-003 Characters\n").expect("spec diff block");
    let test_at = md.find("```diff\n+def test_r003_counts_chars(): ...\n").expect("test diff block");
    assert!(spec_at < test_at, "spec diff comes first");
}
