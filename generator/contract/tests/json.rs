//! What the reader of JSON keeps as it is, and what it refuses.

use openapi_mcp_contract::{Source, object};
use serde_json::Value;

fn read(text: &str) -> Result<String, String> {
    let source = Source {
        name: "model.json",
        text,
    };
    object(source, "model", "give a whole one.")
        .map(|object| Value::Object(object).to_string())
        .map_err(|problem| problem.to_string())
}

#[test]
fn what_would_be_changed_by_reading_is_refused() {
    let not_whole = |place, said| {
        format!("{place}\n  The model is not whole JSON: {said}.\n  What to do: give a whole one.")
    };
    let rounded = |place, number| {
        format!(
            "{place}\n  The model has a number with more digits than can be kept: {number}.\n  What to do: give it with fewer digits in the contract."
        )
    };
    for (text, message) in [
        (
            " \n",
            "model.json\n  The model is empty.\n  What to do: give a whole one.".to_owned(),
        ),
        (
            "[1]",
            "model.json\n  The model is not a JSON object.\n  What to do: give a whole one."
                .to_owned(),
        ),
        (
            "{\"shapes\": {\n",
            not_whole("model.json:2:1", "EOF while parsing an object"),
        ),
        (
            "{\"a\": 1,\n \"a\": 2}",
            not_whole("model.json:2:4", "the key \"a\" stands twice in one object"),
        ),
        (
            "{\"max\": 18446744073709551616}",
            rounded("model.json:1:9", "18446744073709551616"),
        ),
        (
            "{\"min\": -9223372036854775809}",
            rounded("model.json:1:9", "-9223372036854775809"),
        ),
        ("{\"max\": 1e400}", rounded("model.json:1:9", "1e400")),
        (
            "{\"a\": \"\\\"\\\\\",\n \"max\": [12, 99999999999999.9999]}",
            rounded("model.json:2:14", "99999999999999.9999"),
        ),
        (
            "{\"é\": 0.10000000000000000001}",
            rounded("model.json:1:7", "0.10000000000000000001"),
        ),
    ] {
        assert_eq!(read(text), Err(message), "{text}");
    }
}

#[test]
fn what_is_read_stays_as_it_is() {
    for text in [
        r#"{"a":1,"b":2}"#,
        r#"{"max":18446744073709551615,"min":-9223372036854775808}"#,
        r#"{"max":0.1,"min":1.0}"#,
        r#"{"a":"99999999999999.9999 \" 1e400","b":-0.5,"c":0}"#,
        r#"{"a":[null,true,"\u0001",{"b":{}}]}"#,
    ] {
        assert_eq!(read(text).as_deref(), Ok(text));
    }
}

#[test]
fn a_number_may_be_written_in_another_way() {
    for (text, read_as) in [
        (r#"{"max":1E+2}"#, r#"{"max":100.0}"#),
        (r#"{"max":2.50}"#, r#"{"max":2.5}"#),
        (r#"{"max":0.0}"#, r#"{"max":0.0}"#),
        (r#"{"max":1e300}"#, r#"{"max":1e+300}"#),
    ] {
        assert_eq!(read(text).as_deref(), Ok(read_as));
    }
}

#[test]
fn a_byte_order_mark_says_nothing() {
    assert_eq!(read("\u{feff}{}").as_deref(), Ok("{}"));
}
