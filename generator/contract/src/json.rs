//! Reads JSON and refuses what would be changed by reading it.

use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::{Problem, Source};

/// Reads a file that holds one JSON object. `what` is the name of such a file in a
/// message, such as `model`, and `remedy` says how to get a whole one.
///
/// A byte order mark, which some editors put before the text, says nothing and is
/// passed over.
///
/// # Errors
///
/// The [`Problem`] that the text is empty, no JSON or no object, that a key stands
/// twice in one object, or that a number has more digits than can be kept.
pub fn object(source: Source<'_>, what: &str, remedy: &str) -> Result<Map<String, Value>, Problem> {
    let text = source.text.strip_prefix('\u{feff}').unwrap_or(source.text);
    if text.trim().is_empty() {
        return Err(Problem::new(
            source.name,
            format!("The {what} is empty."),
            remedy,
        ));
    }
    if let Some((line, column, number)) = rounded(text) {
        return Err(Problem::new(
            format!("{}:{line}:{column}", source.name),
            format!("The {what} has a number with more digits than can be kept: {number}."),
            "give it with fewer digits in the contract.",
        ));
    }
    let Unique(root) = serde_json::from_str(text).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        let text = error.to_string();
        let said = text
            .strip_suffix(&format!(" at line {line} column {column}"))
            .unwrap_or(&text);
        // Where the text ends with a line break, the column of its end is 0.
        let place = format!("{}:{line}:{}", source.name, column.max(1));
        Problem::new(
            place,
            format!("The {what} is not whole JSON: {said}."),
            remedy,
        )
    })?;
    match root {
        Value::Object(root) => Ok(root),
        _ => Err(Problem::new(
            source.name,
            format!("The {what} is not a JSON object."),
            remedy,
        )),
    }
}

/// The first number of the text that would be rounded, with its line and column.
///
/// `serde_json` keeps a whole number within 64 bits, and any other as an `f64`. It says
/// nothing when that is another number than the one written.
fn rounded(text: &str) -> Option<(usize, usize, &str)> {
    let (mut line, mut column) = (1, 0);
    let (mut in_string, mut escaped) = (false, false);
    let mut letters = text.char_indices();
    while let Some((start, letter)) = letters.next() {
        column += 1;
        if letter == '\n' {
            (line, column) = (line + 1, 0);
        }
        if in_string {
            in_string = escaped || letter != '"';
            escaped = !escaped && letter == '\\';
        } else if letter == '"' {
            in_string = true;
        } else if letter == '-' || letter.is_ascii_digit() {
            let rest = text.get(start..)?;
            let is_part = |c: char| c.is_ascii_digit() || "+-.eE".contains(c);
            let number = rest.split(|c| !is_part(c)).next()?;
            if !is_kept(number) {
                return Some((line, column, number));
            }
            let more = number.len() - 1;
            column += more;
            if let Some(last) = more.checked_sub(1) {
                letters.nth(last);
            }
        }
    }
    None
}

/// Whether `serde_json` reads the number as it is. What is no number is left to it.
fn is_kept(number: &str) -> bool {
    if number.parse::<i64>().is_ok() || number.parse::<u64>().is_ok() {
        return true;
    }
    match number.parse::<f64>() {
        Ok(read) => digits(&format!("{read:e}")) == digits(number),
        Err(_) => true,
    }
}

/// The digits of a number without the zeros around them, and the power of ten that they
/// are multiplied by; `None` for what is none, such as `inf`.
fn digits(number: &str) -> Option<(&str, String, i64)> {
    let (sign, number) = match number.strip_prefix('-') {
        Some(number) => ("-", number),
        None => ("", number),
    };
    let (number, power) = number.split_once(['e', 'E']).unwrap_or((number, "0"));
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let all = format!("{whole}{fraction}");
    let kept = all.trim_end_matches('0');
    if kept.is_empty() {
        return Some((sign, String::new(), 0));
    }
    let power = power.parse::<i64>().ok()? - i64::try_from(fraction.len()).ok()?
        + i64::try_from(all.len() - kept.len()).ok()?;
    let is_number = kept.bytes().all(|digit| digit.is_ascii_digit());
    is_number.then(|| (sign, kept.trim_start_matches('0').to_owned(), power))
}

/// A JSON value in which no object has the same key twice. `serde_json` alone
/// would keep the last of them and say nothing.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueKeys).map(Self)
    }
}

struct UniqueKeys;

impl<'de> Visitor<'de> for UniqueKeys {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_string<E: Error>(self, value: String) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut array = Vec::new();
        while let Some(Unique(item)) = items.next_element()? {
            array.push(item);
        }
        Ok(Value::Array(array))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = entries.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(A::Error::custom(format_args!(
                    "the key \"{key}\" stands twice in one object"
                )));
            }
            let Unique(value) = entries.next_value()?;
            object.insert(key, value);
        }
        Ok(Value::Object(object))
    }
}
