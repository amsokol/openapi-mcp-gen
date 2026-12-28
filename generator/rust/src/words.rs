//! Puts words into the files of openapi-to-rust: those of the document over the methods of the
//! logic, and those of a refusal, which are to be the same over HTTP and over MCP.

use std::ops::Range;

use openapi_mcp_contract::{Document, Operation};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

use crate::code::{Files, INTERFACES, Unknown, VALIDATION};

/// The ways in which rustdoc reads a comment: for its pages, and for its tests.
const WAYS: [Options; 2] = [
    Options::ENABLE_TABLES
        .union(Options::ENABLE_FOOTNOTES)
        .union(Options::ENABLE_STRIKETHROUGH)
        .union(Options::ENABLE_TASKLISTS)
        .union(Options::ENABLE_SMART_PUNCTUATION),
    Options::empty(),
];

/// The words of a document as the lines of a comment, which Rust reads as nothing but words.
/// `cargo test` runs each block of code that names no other language, so such a block gets
/// the name `text`.
pub fn lines(words: &str) -> Vec<String> {
    let mut words = words.trim().replace("\r\n", "\n").replace('\r', "\n");
    // Rust takes no comment with a sign that turns the direction of a text.
    words.retain(|sign| !matches!(sign, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'));
    for way in WAYS {
        name_blocks(&mut words, way);
    }
    if WAYS.iter().any(|way| !unnamed(&words, *way).is_empty()) {
        // A block that begins with spaces has no name. So all of it becomes one that has.
        let mut fence = "```".to_owned();
        while words.contains(&fence) {
            fence.push('`');
        }
        words = format!("{fence}text\n{words}\n{fence}");
    }
    let lines = words.lines().map(|line| line.trim_end().to_owned());
    lines.collect()
}

/// A block of code that rustdoc could take for a test.
struct Unnamed {
    /// Where it stands.
    place: Range<usize>,
    /// The name that it is to get, when it can have one.
    name: Option<String>,
}

fn unnamed(words: &str, way: Options) -> Vec<Unnamed> {
    let events = Parser::new_ext(words, way).into_offset_iter();
    let blocks = events.filter_map(|(event, place)| {
        let Event::Start(Tag::CodeBlock(kind)) = event else {
            return None;
        };
        let name = match kind {
            CodeBlockKind::Fenced(said) => {
                let name = said.split_whitespace().next();
                let name = name.filter(|name| is_other(name)).unwrap_or("text");
                if *name == *said {
                    return None;
                }
                Some(name.to_owned())
            }
            CodeBlockKind::Indented => None,
        };
        Some(Unnamed { place, name })
    });
    blocks.collect()
}

/// Whether a word names a language, and one that is not Rust. rustdoc has words of its own
/// for a test, such as `no_run`, `edition2024` and `E0308`.
fn is_other(name: &str) -> bool {
    const RUST: [&str; 9] = [
        "compile_fail",
        "custom",
        "edition",
        "ignore",
        "no_run",
        "rust",
        "should_panic",
        "standalone",
        "test_harness",
    ];
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "+#_-".contains(letter);
    name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name.chars().all(is_plain)
        && !RUST.iter().any(|rust| name.starts_with(rust))
        && !(name.len() == 5 && name.starts_with('E'))
}

/// Gives each block that begins with a line of its own a name there.
fn name_blocks(words: &mut String, way: Options) {
    // From the end, so that the places before stay as they are.
    for block in unnamed(words, way).into_iter().rev() {
        let Some(name) = block.name else { continue };
        let first = words.get(block.place.clone()).unwrap_or_default();
        let first = first.lines().next().unwrap_or_default();
        let sign = first.chars().next().unwrap_or_default();
        let start = block.place.start + first.len() - first.trim_start_matches(sign).len();
        words.replace_range(start..block.place.start + first.len(), &name);
    }
}

/// Writes over each method of the logic what the document says of the operation: its summary
/// and its description. openapi-to-rust would write the summary alone, and an empty line when
/// there is none, so it gets none.
///
/// # Errors
///
/// An operation whose method has no comment.
pub fn described(
    files: &mut Files,
    document: &Document,
    operations: &[Operation],
) -> Result<(), Unknown> {
    let text = files.entry(INTERFACES.to_owned()).or_default();
    for operation in operations {
        let address = format!("    /// `{} {}`\n", operation.method, operation.path);
        let unknown = || format!("{} has no comment in {INTERFACES}", operation.id);
        // The words of another operation can hold the same line, but no code follows it there.
        let mut places = text.match_indices(&address).map(|(place, _)| place);
        let end = places.find(|place| {
            let after = text.get(place + address.len()..).unwrap_or_default();
            !after.trim_start().starts_with("///")
        });
        let end = end.ok_or_else(unknown)?;
        let before = text.get(..end).unwrap_or_default();
        let old = before.split_inclusive('\n').rev();
        let old = old.take_while(|line| line.starts_with("    ///"));
        let start = end - old.map(str::len).sum::<usize>();

        let mut comment = String::new();
        for key in ["summary", "description"] {
            let words = lines(document.text(&operation.place, key));
            for line in &words {
                comment.push_str(format!("    /// {line}").trim_end());
                comment.push('\n');
            }
            if !words.is_empty() {
                comment.push_str("    ///\n");
            }
        }
        text.replace_range(start..end, &comment);
    }
    Ok(())
}

/// What openapi-to-rust does with an error of an argument, and what is to stand there.
const WORDS: [(&str, &str); 2] = [
    (
        "            message: message.to_string(),
        };
        if !errors.contains(&violation) {
            errors.push(violation);
            if errors.len() == MAX_VALIDATION_ERRORS {
                break;
            }
        }
",
        "            message: super::super::super::wrong::right(&error)
                .unwrap_or_else(|| message.to_string()),
        };
        super::super::super::wrong::add(&mut errors, violation);
        if errors.len() == MAX_VALIDATION_ERRORS {
            break;
        }
",
    ),
    (
        "//! Offline request-schema validators and normalized public rejections.\n",
        "//! Offline request-schema validators and normalized public rejections.
//! openapi-mcp-rust has it say of a wrong value what it says over MCP.\n",
    ),
];

/// Has the check of a request say of a wrong value what is said over MCP.
///
/// # Errors
///
/// When the check is not written as this program knows it.
pub fn alike(files: &mut Files) -> Result<(), Unknown> {
    let text = files.entry(VALIDATION.to_owned()).or_default();
    for (theirs, ours) in WORDS {
        if text.matches(theirs).count() != 1 {
            return Err(format!(
                "{VALIDATION} tells of a wrong value in another way than is known here"
            ));
        }
        *text = text.replace(theirs, ours);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use openapi_mcp_contract::{Document, Marks, operations};
    use serde_json::json;

    use super::{WORDS, alike, described, lines};
    use crate::code::{Files, INTERFACES, VALIDATION};

    /// Whatever becomes of the words, no block in them is one that `cargo test` runs.
    #[test]
    fn no_word_of_a_document_becomes_a_test() {
        let same = [
            "A word, `a` and ```a```.\n\n1. one\n    - two\n\n    of one",
            "```json\n{}\n```\n\n~~~sh\nls\n~~~",
        ];
        for words in same {
            assert_eq!(lines(words).join("\n"), words);
        }
        let named = [
            (
                "Say:\r\n```\r\na\r\n\r\n    b\n```",
                "Say:\n```text\na\n\n    b\n```",
            ),
            ("  ~~~~ rust,no_run\n~~~\n~~~~", "~~~~text\n~~~\n~~~~"),
            (
                "- ```\n  a\n  ```\n- two\n\n```\nb\n```",
                "- ```text\n  a\n  ```\n- two\n\n```text\nb\n```",
            ),
            ("1. ```rust\n   a\n   ```", "1. ```text\n   a\n   ```"),
            ("> ```\n> a\n> ```", "> ```text\n> a\n> ```"),
            ("```rust,json\na\n```", "```text\na\n```"),
            ("```json title=a\na\n```", "```json\na\n```"),
            ("```{.yaml}\na\n```", "```text\na\n```"),
            ("```\nnever closed", "```text\nnever closed"),
        ];
        for (words, expected) in named {
            assert_eq!(lines(words).join("\n"), expected);
        }
        // Here only the spaces say that it is code, so all of it becomes one block.
        let spaces = [
            "one\n\n    a",
            "> one\n>\n>     a",
            "# One\n    a",
            "```sh\n```\n    a",
            "one\n\n  \ta",
            "one\n\n    ```\n    a\n    ```",
        ];
        for words in spaces {
            let told = lines(words);
            let fence = if words.contains("```") { "````" } else { "```" };
            assert_eq!(told.first(), Some(&format!("{fence}text")), "{words}");
            assert_eq!(told[1..told.len() - 1].join("\n"), words);
            assert_eq!(told.last().unwrap(), fence);
        }
        assert_eq!(lines(" \n"), [""; 0]);
    }

    /// Rust takes no code with a sign that turns the direction of a text.
    #[test]
    fn no_word_of_a_document_turns_the_code_around() {
        assert_eq!(lines("a\u{202e}b \u{2066}\u{5d0}\u{2069}"), ["ab \u{5d0}"]);
    }

    #[test]
    fn each_method_has_the_words_of_its_operation() {
        let answers = json!({ "204": { "description": "Done." } });
        let paths = json!({ "/a": {
            "get": { "operationId": "A", "responses": answers },
            "put": { "operationId": "B", "responses": answers, "summary": "Put it",
                     "description": "Not `GET /a`:\n`GET /a`\n" },
            "delete": { "operationId": "C", "responses": answers, "description": "Out." },
        } });
        let document = Document::from(json!({ "openapi": "3.1.0", "paths": paths }));
        let operations = operations(("openapi.json", &document), &Marks::default()).unwrap();
        let old = "pub trait Api {
    /// Put it
    ///
    /// `PUT /a`
    async fn b(&self);
    ///
    ///
    /// `DELETE /a`
    async fn c(&self);
    ///
    ///
    /// `GET /a`
    #[odd]
    async fn a(&self);
}
";
        let expected = "pub trait Api {
    /// Put it
    ///
    /// Not `GET /a`:
    /// `GET /a`
    ///
    /// `PUT /a`
    async fn b(&self);
    /// Out.
    ///
    /// `DELETE /a`
    async fn c(&self);
    /// `GET /a`
    #[odd]
    async fn a(&self);
}
";
        let mut files = Files::from([(INTERFACES.to_owned(), old.to_owned())]);
        described(&mut files, &document, &operations).unwrap();
        assert_eq!(files[INTERFACES], expected);

        let mut files = Files::from([(INTERFACES.to_owned(), "trait Api {}".to_owned())]);
        let unknown = described(&mut files, &document, &operations).unwrap_err();
        assert!(
            unknown.ends_with("has no comment in server/api.rs"),
            "{unknown}"
        );
    }

    #[test]
    fn a_check_that_is_written_in_another_way_stops_the_program() {
        let known: String = WORDS.iter().map(|(theirs, _)| *theirs).collect();
        let changed = known.replace("errors.push", "all.push");
        for (text, is_known) in [(known, true), (changed, false)] {
            let mut files = Files::from([(VALIDATION.to_owned(), text)]);
            assert_eq!(alike(&mut files).is_ok(), is_known);
        }
    }
}
