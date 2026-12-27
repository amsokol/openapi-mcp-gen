//! Every folder of `tests/refused` is a document, or its settings, that breaks one rule:
//! the program refuses it with exactly the message of the folder.

use std::fs;
use std::path::Path;

use openapi_mcp_contract::Source;
use openapi_mcp_rust::Plan;

const SETTINGS: &str = "openapi-mcp-rust.toml";
const DOCUMENT: &str = "openapi.json";

/// What the program says of the settings and the document, or `nothing`.
fn said(settings: &str, document: &str) -> String {
    let settings = Source {
        name: SETTINGS,
        text: settings,
    };
    let document = Source {
        name: DOCUMENT,
        text: document,
    };
    match Plan::read(settings, document) {
        Ok(_) => "nothing\n".to_owned(),
        Err(refusal) => format!("{refusal}\n"),
    }
}

/// Without this a case could be refused for what all of them have in common.
#[test]
fn what_stands_beside_the_cases_is_whole() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/refused");
    let text = |file: &str| fs::read_to_string(root.join(file)).unwrap();
    assert_eq!(said(&text(SETTINGS), &text(DOCUMENT)), "nothing\n");
}

#[test]
fn each_case_is_refused_with_its_message() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/refused");
    let mut cases: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no cases in {}", root.display());

    let mut failures = Vec::new();
    for case in cases {
        let name = case.file_name().unwrap().to_string_lossy().into_owned();
        // A file that says nothing of the rule stands once, beside the cases.
        let text = |file: &str| {
            fs::read_to_string(case.join(file))
                .or_else(|_| fs::read_to_string(root.join(file)))
                .unwrap()
        };
        let expected = fs::read_to_string(case.join("message.txt")).unwrap();
        let said = said(&text(SETTINGS), &text(DOCUMENT));
        if said != expected {
            failures.push(format!("--- {name}\nexpected:\n{expected}\nsaid:\n{said}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
