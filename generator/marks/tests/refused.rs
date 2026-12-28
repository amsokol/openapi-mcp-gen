//! Every folder of `tests/refused` is a contract, or its `OpenAPI` document, that breaks
//! one rule: the program refuses it with exactly the message of the folder.

use std::fs;
use std::path::Path;

use openapi_mcp_contract::Source;
use serde_json::Value;
use smithy_openapi_marks::{Constant, complete};

/// Without this a case could be refused for what all of them have in common.
#[test]
fn what_stands_beside_the_cases_is_whole() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/refused");
    let text = |file: &str| fs::read_to_string(root.join(file)).unwrap();
    let result = complete(
        Source {
            name: "model.json",
            text: &text("model.json"),
        },
        Source {
            name: "openapi.json",
            text: &text("openapi.json"),
        },
        text("service.txt").trim(),
        &[],
    );
    let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    assert_eq!(json(&result.unwrap()), json(&text("openapi.json")));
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
        let constants = fs::read_to_string(case.join("constants.txt")).unwrap_or_default();
        let constants: Vec<Constant> = constants
            .lines()
            .map(|constant| constant.parse().unwrap())
            .collect();
        let result = complete(
            Source {
                name: "model.json",
                text: &text("model.json"),
            },
            Source {
                name: "openapi.json",
                text: &text("openapi.json"),
            },
            text("service.txt").trim(),
            &constants,
        );
        let expected = fs::read_to_string(case.join("message.txt")).unwrap();
        let said = result.map_or_else(|refusal| format!("{refusal}\n"), |_| "nothing".to_owned());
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
