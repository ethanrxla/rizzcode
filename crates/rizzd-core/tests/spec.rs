//! Master spec parsing: R-001..R-009.

use rizzd_core::ids::ReqId;
use rizzd_core::spec::{MasterSpec, SpecError};

const SPEC: &str = "# Wordcount master spec
Revision: 3

## Goal
Count words in text from the command line.

## Constraints
- Python 3.11 standard library only
- No network access

## Requirements
### R-001 Count words
When the user runs `wc count <text>`, the system shall print the number of words.
Done when: `wc count \"a b c\"` prints 3.

### R-002 Empty text
When the text is empty,
the system shall print 0.
Done when: `wc count \"\"` prints 0.

### R-010 Characters
When the user passes --chars, the system shall print the number of characters.

## Design
### Not a requirement
This heading is outside Requirements and is ignored.
";

fn parsed() -> MasterSpec {
    MasterSpec::parse(SPEC).expect("valid spec")
}

#[test]
fn test_r001_reads_title_and_revision() {
    let spec = parsed();
    assert_eq!(spec.title, "Wordcount master spec");
    assert_eq!(spec.revision, 3);
}

#[test]
fn test_r001_rejects_missing_revision() {
    let src = SPEC.replace("Revision: 3\n", "");
    assert_eq!(MasterSpec::parse(&src), Err(SpecError::MissingRevision));
}

#[test]
fn test_r001_rejects_non_numeric_revision() {
    let src = SPEC.replace("Revision: 3", "Revision: three");
    assert_eq!(MasterSpec::parse(&src), Err(SpecError::BadRevision("three".into())));
}

#[test]
fn test_r002_reads_goal_and_constraints() {
    let spec = parsed();
    assert_eq!(spec.goal.as_deref(), Some("Count words in text from the command line."));
    assert_eq!(spec.constraints, vec!["Python 3.11 standard library only".to_owned(), "No network access".to_owned()]);
}

#[test]
fn test_r002_missing_goal_is_none_and_missing_constraints_empty() {
    let src = SPEC
        .replace("## Goal\nCount words in text from the command line.\n", "## Goal\n\n")
        .replace("- Python 3.11 standard library only\n- No network access\n", "");
    let spec = MasterSpec::parse(&src).expect("valid spec");
    assert_eq!(spec.goal, None);
    assert!(spec.constraints.is_empty());
}

#[test]
fn test_r003_reads_requirements_in_file_order() {
    let spec = parsed();
    let ids: Vec<u32> = spec.requirements.iter().map(|r| r.id.number()).collect();
    assert_eq!(ids, vec![1, 2, 10]);
    let titles: Vec<&str> = spec.requirements.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, vec!["Count words", "Empty text", "Characters"]);
}

#[test]
fn test_r003_joins_multiline_text_with_single_spaces() {
    let spec = parsed();
    assert_eq!(spec.requirements[1].text, "When the text is empty, the system shall print 0.");
    assert_eq!(spec.requirements[0].text, "When the user runs `wc count <text>`, the system shall print the number of words.");
}

#[test]
fn test_r004_reads_done_when() {
    let spec = parsed();
    assert_eq!(spec.requirements[0].done_when.as_deref(), Some("`wc count \"a b c\"` prints 3."));
    assert_eq!(spec.requirements[2].done_when, None);
}

#[test]
fn test_r005_rejects_requirement_without_shall() {
    let src =
        SPEC.replace("When the user passes --chars, the system shall print the number of characters.", "Print characters when asked.");
    assert_eq!(MasterSpec::parse(&src), Err(SpecError::NotEars(ReqId::new(10))));
}

#[test]
fn test_r005_shall_is_case_insensitive() {
    let src = SPEC.replace("the system shall print the number of characters", "the system SHALL print the number of characters");
    assert!(MasterSpec::parse(&src).is_ok());
}

#[test]
fn test_r006_rejects_duplicate_ids() {
    let src = SPEC.replace("### R-010 Characters", "### R-002 Characters");
    assert_eq!(MasterSpec::parse(&src), Err(SpecError::DuplicateId(ReqId::new(2))));
}

#[test]
fn test_r007_rejects_malformed_requirement_heading() {
    let src = SPEC.replace("### R-010 Characters", "### Characters");
    let line = SPEC.lines().position(|l| l == "### R-010 Characters").unwrap() + 1;
    assert_eq!(MasterSpec::parse(&src), Err(SpecError::BadHeading { line, text: "### Characters".into() }));
}

#[test]
fn test_r008_ignores_other_sections_and_looks_up_by_id() {
    let spec = parsed();
    assert_eq!(spec.requirements.len(), 3);
    assert_eq!(spec.requirement(ReqId::new(10)).map(|r| r.title.as_str()), Some("Characters"));
    assert!(spec.requirement(ReqId::new(99)).is_none());
}

#[test]
fn test_r009_req_id_displays_zero_padded() {
    assert_eq!(ReqId::new(7).to_string(), "R-007");
    assert_eq!(ReqId::new(120).to_string(), "R-120");
    assert_eq!(ReqId::new(1000).to_string(), "R-1000");
}

#[test]
fn test_r009_req_id_parses_and_rejects() {
    assert_eq!(ReqId::parse("R-12"), Ok(ReqId::new(12)));
    assert_eq!(ReqId::parse("R-012"), Ok(ReqId::new(12)));
    for bad in ["R12", "r-1", "R-", "R-1a", " R-1", ""] {
        assert!(ReqId::parse(bad).is_err(), "{bad:?} should not parse");
    }
}

#[test]
fn test_r009_req_id_serializes_as_string() {
    assert_eq!(serde_json::to_string(&ReqId::new(12)).unwrap(), "\"R-012\"");
    assert_eq!(serde_json::from_str::<ReqId>("\"R-5\"").unwrap(), ReqId::new(5));
    assert!(serde_json::from_str::<ReqId>("\"X-5\"").is_err());
}
