//! Mobile Actions: the evaluation rows of a public set of requests for a
//! phone's tools, as tasks of calls, and the rule a reply is compared
//! by.
//!
//! The set is Google's `google/mobile-actions`, one file of JSON lines.
//! Cactus gives one figure for Needle 3 on it: 86.0% of 961 rows, "exact
//! call", with the confidence gate on. It publishes no program that
//! scores the set, so how it wrote a row for the model and what it
//! counts as exact are not known. This is the lab's reading, under the
//! name [`MOBILE_RULE`], and a figure made by it is the lab's.
//!
//! - **The rows** are the lines whose `metadata` is `eval`. Each has
//!   seven tools, a line of the developer's that gives a date and time, a
//!   request, and the calls expected: one, two or three.
//! - **The tools** are written for the engine as it takes tools: each
//!   as `{"name", "description", "parameters"}`, with the two words for
//!   a type, `OBJECT` and `STRING`, in lower case as JSON Schema has
//!   them. The order of the tools and of each tool's parameters is the
//!   row's own. In a second arm, [`MOBILE_ARM_ALPHABET`], each tool's
//!   parameters are written in the alphabet's order, and nothing else
//!   differs.
//! - **The date** is given as a fact in the form Cactus uses,
//!   `date: 2024-09-15 Sun 17:35`, from the developer's line. The
//!   seconds are left out: the form has none.
//! - **The words** are the request as it stands.
//! - **One call is made for a row**, with nothing fed back. A row that
//!   expects several calls passes only if that one reply holds them all.
//! - **A row passes** where the calls of the reply are the calls
//!   expected: as many, of the same tools in the same order, each with
//!   the same arguments as values. A looser comparison is kept beside
//!   it: the calls in any order, and text whatever its case and the
//!   spaces at its ends.
//! - **A wrong argument is split by its kind**, by Bukola's ruling of 6
//!   December. Every argument of the set is text, and one of them, the
//!   `datetime` of an event, holds a date and a time: it is a wrong
//!   date where what stands before its `T` differs, and a wrong time
//!   where what stands after does. Every other argument is wrong text.
//!   The set has no argument that is a number or one of a closed set.
//!
//! The file is read where it was fetched to, outside the repository,
//! and is named by its digest. Nothing of it is kept in the repository.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::needle::{digest_of, file_digest};
use crate::runner::{io, RunError};
use crate::world::Call;

/// What the set is called, and the first part of each row's name.
pub const MOBILE_ACTIONS: &str = "mobile-actions";
/// The rule the rows are written and compared by.
pub const MOBILE_RULE: &str = "mobile-actions/1";
/// The first arm the rows have: each row is asked once, with its own
/// seven tools as the row writes them.
pub const MOBILE_ARM: &str = "rows";
/// The second arm, made on Bukola's word of 6 December: each row is
/// asked once with the same seven tools in the same order, and each
/// tool's parameters in the alphabet's order where the row has an order
/// of its own. The names of the set's parameters are small letters and
/// `_`, so the order of their bytes is the alphabet's. The list a tool
/// has under `required` is left as the row has it. The rule a reply is
/// compared by is the same.
pub const MOBILE_ARM_ALPHABET: &str = "rows-alphabet";
/// What the evaluation rows are marked with.
pub const EVAL: &str = "eval";

/// Measure: the reply's calls are the expected ones in any order, with
/// text compared whatever its case.
pub const PASSED_LOOSELY: &str = "passed_loosely";
/// Measure: how many calls the reply held.
pub const CALLS_MADE: &str = "calls_made";
/// Measure: how many calls the row expects.
pub const CALLS_EXPECTED: &str = "calls_expected";

/// Failure: a call was expected and the reply held none.
pub const NONE_MADE: &str = "none_made";
/// Failure: the reply held fewer calls than expected.
pub const FEWER_CALLS: &str = "fewer_calls";
/// Failure: the reply held more calls than expected.
pub const MORE_CALLS: &str = "more_calls";
/// Failure: as many calls as expected, and not of the same tools.
pub const ANOTHER_TOOL: &str = "wrong_tool";
/// Failure: the same tools in the same order, with other arguments.
pub const ANOTHER_ARGUMENT: &str = "wrong_argument";
/// Failure: the same tools, in another order.
pub const ANOTHER_ORDER: &str = "wrong_order";

const DATE_PREFIX: &str = "Current date and time given in YYYY-MM-DDTHH:MM:SS format: ";
const DAY_PREFIX: &str = "Day of week is ";

/// One evaluation row, as a task of calls.
#[derive(Debug, Clone, PartialEq)]
pub struct MobileRow {
    /// `mobile-actions/line-00042`: the line of the file it is, counted
    /// from one.
    pub name: String,
    pub line: usize,
    /// The SHA-256 of the line's bytes.
    pub digest: String,
    pub facts: String,
    /// The row's seven tools, as the text of one JSON array.
    pub tools: String,
    /// The same tools, with each tool's parameters in the alphabet's
    /// order: what [`MOBILE_ARM_ALPHABET`] is asked with.
    pub tools_in_alphabet: String,
    pub words: String,
    pub expected: Vec<Call>,
}

impl MobileRow {
    /// The tools the row is asked with in an arm, and nothing for a
    /// name that is no arm of the set.
    #[must_use]
    pub fn tools_in(&self, arm: &str) -> Option<&str> {
        match arm {
            MOBILE_ARM => Some(&self.tools),
            MOBILE_ARM_ALPHABET => Some(&self.tools_in_alphabet),
            _ => None,
        }
    }
}

/// An object's entries in the order the file has them.
#[derive(Debug)]
struct InOrder<T>(Vec<(String, T)>);

impl<T> Default for InOrder<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for InOrder<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Entries<T> {
            type Value = InOrder<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(InOrder(entries))
            }
        }
        deserializer.deserialize_map(Entries(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
struct Marked {
    #[serde(default)]
    metadata: Option<String>,
}

#[derive(Deserialize)]
struct RowFile {
    tools: Vec<ToolFile>,
    messages: Vec<MessageFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolFile {
    function: FunctionFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FunctionFile {
    name: String,
    description: String,
    parameters: ParametersFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParametersFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    properties: InOrder<PropertyFile>,
    #[serde(default)]
    required: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PropertyFile {
    #[serde(rename = "type")]
    kind: String,
    description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageFile {
    role: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<CalledFile>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CalledFile {
    function: CallFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallFile {
    name: String,
    arguments: Map<String, Value>,
}

fn text(value: &str) -> String {
    serde_json::to_string(value).expect("text is valid JSON")
}

/// A word for a type as the set writes it, as JSON Schema has it.
fn kind(word: &str) -> Result<&'static str, String> {
    match word {
        "OBJECT" => Ok("object"),
        "STRING" => Ok("string"),
        other => Err(format!("a type `{other}`, which the rule has no word for")),
    }
}

/// The order a tool's parameters are written in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParametersIn {
    /// As the row has them.
    TheRowsOrder,
    /// By their names, in the alphabet's order.
    TheAlphabetsOrder,
}

/// A row's tools as the engine takes them: one JSON array, each tool
/// with its keys in the order `name`, `description`, `parameters`, and
/// its parameters in the order asked for.
fn tools_of(tools: &[ToolFile], order: ParametersIn) -> Result<String, String> {
    let mut written = Vec::new();
    for ToolFile { function } in tools {
        let mut named: Vec<&(String, PropertyFile)> =
            function.parameters.properties.0.iter().collect();
        if order == ParametersIn::TheAlphabetsOrder {
            named.sort_by(|one, other| one.0.cmp(&other.0));
        }
        let mut properties = Vec::new();
        for (name, property) in named {
            properties.push(format!(
                "{}:{{\"type\":{},\"description\":{}}}",
                text(name),
                text(kind(&property.kind)?),
                text(&property.description)
            ));
        }
        let required = match &function.parameters.required {
            Some(required) => format!(
                ",\"required\":[{}]",
                required
                    .iter()
                    .map(|name| text(name))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            None => String::new(),
        };
        written.push(format!(
            "{{\"name\":{},\"description\":{},\"parameters\":{{\"type\":{},\"properties\":{{{}}}{required}}}}}",
            text(&function.name),
            text(&function.description),
            text(kind(&function.parameters.kind)?),
            properties.join(","),
        ));
    }
    Ok(format!("[{}]", written.join(",")))
}

/// The developer's line as a fact, in the form Cactus uses:
/// `date: 2024-09-15 Sun 17:35`.
fn facts_of(developer: &str) -> Result<String, String> {
    let mut lines = developer.lines();
    let stamp = lines
        .next()
        .and_then(|line| line.strip_prefix(DATE_PREFIX))
        .ok_or("a developer's line that does not begin with the date and time")?;
    let day = lines
        .next()
        .and_then(|line| line.strip_prefix(DAY_PREFIX))
        .ok_or("a developer's line with no day of the week")?;
    let well_formed = stamp.len() == 19
        && stamp.is_char_boundary(10)
        && stamp.as_bytes()[10] == b'T'
        && stamp.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 | 16 => byte == b':',
            _ => byte.is_ascii_digit(),
        });
    if !well_formed || day.len() < 3 || !day.is_char_boundary(3) {
        return Err(format!(
            "a date and time `{stamp}` or a day `{day}` not of the form expected"
        ));
    }
    Ok(format!(
        "date: {} {} {}",
        &stamp[..10],
        &day[..3],
        &stamp[11..16]
    ))
}

fn row_of(number: usize, line: &str) -> Result<MobileRow, String> {
    let row: RowFile = serde_json::from_str(line).map_err(|error| error.to_string())?;
    let [developer, user, assistant] = row.messages.as_slice() else {
        return Err(format!(
            "{} messages, and three were expected",
            row.messages.len()
        ));
    };
    let said = |message: &MessageFile, role: &str| -> Result<String, String> {
        if message.role != role {
            return Err(format!(
                "a message of `{}` where `{role}` was expected",
                message.role
            ));
        }
        message
            .content
            .clone()
            .ok_or_else(|| format!("a message of `{role}` with no content"))
    };
    if assistant.role != "assistant" {
        return Err(format!("a last message of `{}`", assistant.role));
    }
    let expected: Vec<Call> = assistant
        .tool_calls
        .as_ref()
        .ok_or("an assistant's message with no calls")?
        .iter()
        .map(|called| Call {
            name: called.function.name.clone(),
            arguments: called.function.arguments.clone(),
        })
        .collect();
    if expected.is_empty() {
        return Err("no call expected".to_owned());
    }
    Ok(MobileRow {
        name: format!("{MOBILE_ACTIONS}/line-{number:05}"),
        line: number,
        digest: digest_of(line.as_bytes()),
        facts: facts_of(&said(developer, "developer")?)?,
        tools: tools_of(&row.tools, ParametersIn::TheRowsOrder)?,
        tools_in_alphabet: tools_of(&row.tools, ParametersIn::TheAlphabetsOrder)?,
        words: said(user, "user")?,
        expected,
    })
}

/// Read the evaluation rows of the file at `path`, which is to be the
/// file under the digest `sha256` and to hold `rows` of them.
pub fn load(path: &Path, sha256: &str, rows: usize) -> Result<Vec<MobileRow>, RunError> {
    let refused = |why: String| {
        RunError::Plan(format!(
            "`{}` is not the Mobile Actions file the plan names: {why}",
            path.display()
        ))
    };
    let found = file_digest(path).map_err(io(path))?;
    if found != sha256 {
        return Err(refused(format!(
            "it is `{found}`, and the plan names `{sha256}`"
        )));
    }
    let whole = std::fs::read_to_string(path).map_err(io(path))?;
    let mut read = Vec::new();
    for (at, line) in whole.lines().enumerate() {
        let number = at + 1;
        let marked: Marked = serde_json::from_str(line)
            .map_err(|error| refused(format!("line {number} is not JSON: {error}")))?;
        if marked.metadata.as_deref() != Some(EVAL) {
            continue;
        }
        read.push(row_of(number, line).map_err(|why| refused(format!("line {number} has {why}")))?);
    }
    if read.len() != rows {
        return Err(refused(format!(
            "it holds {} rows marked `{EVAL}`, and the plan names {rows}",
            read.len()
        )));
    }
    Ok(read)
}

/// What the rule made of a reply to a row.
#[derive(Debug, Clone, PartialEq)]
pub struct MobileVerdict {
    pub passed: bool,
    pub passed_loosely: bool,
    pub failure: Option<&'static str>,
    /// For a wrong argument, the kinds of the arguments that are wrong,
    /// each once: of [`crate::worldjudge::ARGUMENT_KINDS`].
    pub wrong_arguments: Vec<&'static str>,
}

/// Whether text is a date and a time as the set writes them:
/// `YYYY-MM-DDTHH:MM:SS`.
fn date_and_time(text: &str) -> Option<(&str, &str)> {
    let (date, time) = text.split_once('T')?;
    let digits = |part: &str, breaks: u8| {
        part.bytes().enumerate().all(|(at, byte)| {
            if matches!(at, 2 | 5) && breaks == b':' || matches!(at, 4 | 7) && breaks == b'-' {
                byte == breaks
            } else {
                byte.is_ascii_digit()
            }
        })
    };
    (date.len() == 10 && time.len() == 8 && digits(date, b'-') && digits(time, b':'))
        .then_some((date, time))
}

/// The kinds of the arguments in which the calls of a reply differ from
/// the calls expected, tool for tool: each once, in the order of
/// [`crate::worldjudge::ARGUMENT_KINDS`].
fn wrong_arguments(calls: &[Call], expected: &[Call]) -> Vec<&'static str> {
    use crate::worldjudge::{ARGUMENT_KINDS, A_DATE, A_NUMBER, A_TEXT, A_TIME, NO_KIND};
    let mut found = Vec::new();
    for (call, right) in calls.iter().zip(expected) {
        for (name, wanted) in &right.arguments {
            let given = call.arguments.get(name);
            if given == Some(wanted) {
                continue;
            }
            match wanted {
                Value::String(text) => match date_and_time(text) {
                    Some((date, time)) => {
                        // What stands before the reply's `T`, and after:
                        // a reply that is no text, or has no `T`, is
                        // wrong in both.
                        let (said_date, said_time) = given
                            .and_then(Value::as_str)
                            .and_then(|said| said.split_once('T'))
                            .unwrap_or_default();
                        if said_date != date {
                            found.push(A_DATE);
                        }
                        if said_time != time {
                            found.push(A_TIME);
                        }
                    }
                    None => found.push(A_TEXT),
                },
                Value::Number(_) => found.push(A_NUMBER),
                _ => found.push(NO_KIND),
            }
        }
        // An argument the row does not expect.
        if call
            .arguments
            .keys()
            .any(|name| !right.arguments.contains_key(name))
        {
            found.push(NO_KIND);
        }
    }
    ARGUMENT_KINDS
        .into_iter()
        .filter(|kind| found.contains(kind))
        .collect()
}

/// A value with its text folded, lower case and no spaces at its ends,
/// and the keys of every object in order, so that two values that say
/// the same are written the same.
fn folded(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.trim().to_lowercase()),
        Value::Array(items) => Value::Array(items.iter().map(folded).collect()),
        Value::Object(map) => {
            let sorted: std::collections::BTreeMap<&String, Value> = map
                .iter()
                .map(|(name, value)| (name, folded(value)))
                .collect();
            Value::Object(
                sorted
                    .into_iter()
                    .map(|(name, value)| (name.clone(), value))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// Calls in an order of their own, with their text folded.
fn loosely(calls: &[Call]) -> Vec<(String, String)> {
    let mut calls: Vec<(String, String)> = calls
        .iter()
        .map(|call| {
            (
                call.name.clone(),
                folded(&Value::Object(call.arguments.clone())).to_string(),
            )
        })
        .collect();
    calls.sort();
    calls
}

/// Compare the calls of a reply with the calls a row expects.
#[must_use]
pub fn judge_row(row: &MobileRow, calls: &[Call]) -> MobileVerdict {
    let passed = calls == row.expected.as_slice();
    let names = |calls: &[Call]| {
        calls
            .iter()
            .map(|call| call.name.clone())
            .collect::<Vec<_>>()
    };
    let sorted = |mut names: Vec<String>| {
        names.sort();
        names
    };
    let failure = if passed {
        None
    } else if calls.is_empty() {
        Some(NONE_MADE)
    } else if calls.len() < row.expected.len() {
        Some(FEWER_CALLS)
    } else if calls.len() > row.expected.len() {
        Some(MORE_CALLS)
    } else if names(calls) == names(&row.expected) {
        Some(ANOTHER_ARGUMENT)
    } else if sorted(names(calls)) == sorted(names(&row.expected)) {
        Some(ANOTHER_ORDER)
    } else {
        Some(ANOTHER_TOOL)
    };
    MobileVerdict {
        passed,
        passed_loosely: loosely(calls) == loosely(&row.expected),
        failure,
        wrong_arguments: if failure == Some(ANOTHER_ARGUMENT) {
            wrong_arguments(calls, &row.expected)
        } else {
            Vec::new()
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A line as the set writes one, made here: nothing of the set is in
    /// the repository. It is written out as text, with the parameters of
    /// a tool in an order that is not the alphabet's, as the set has
    /// them.
    fn line(marked: &str, calls: &Value) -> String {
        [
            r#"{"metadata": "MARKED", "tools": ["#,
            r#"{"function": {"name": "turn_on_torch", "description": "Turns the torch on.", "parameters": {"type": "OBJECT", "properties": {}}}}, "#,
            r#"{"function": {"name": "note_down", "description": "Writes a note.", "parameters": {"type": "OBJECT", "properties": {"#,
            r#""title": {"type": "STRING", "description": "The title."}, "body": {"type": "STRING", "description": "What it says."}}, "#,
            r#""required": ["title"]}}}], "#,
            r#""messages": [{"role": "developer", "content": "Current date and time given in YYYY-MM-DDTHH:MM:SS format: 2024-09-15T17:35:19\nDay of week is Sunday\nYou are a model that can do function calling with the following functions\n"}, "#,
            r#"{"role": "user", "content": "Note down \"Milk\" and light the torch."}, "#,
            r#"{"role": "assistant", "tool_calls": CALLS}]}"#,
        ]
        .concat()
        .replace("MARKED", marked)
        .replace("CALLS", &calls.to_string())
    }

    fn two() -> Value {
        json!([
            {"function": {"name": "note_down", "arguments": {"title": "Milk"}}},
            {"function": {"name": "turn_on_torch", "arguments": {}}}
        ])
    }

    #[test]
    fn a_row_is_written_for_the_engine_with_its_tools_in_their_own_order() {
        let line = line(EVAL, &two());
        let row = row_of(42, &line).unwrap();
        assert_eq!(row.name, "mobile-actions/line-00042");
        assert_eq!(row.digest, digest_of(line.as_bytes()));
        assert_eq!(row.facts, "date: 2024-09-15 Sun 17:35");
        assert_eq!(row.words, "Note down \"Milk\" and light the torch.");
        assert_eq!(
            row.tools,
            concat!(
                r#"[{"name":"turn_on_torch","description":"Turns the torch on.","parameters":{"type":"object","properties":{}}},"#,
                r#"{"name":"note_down","description":"Writes a note.","parameters":{"type":"object","properties":{"#,
                r#""title":{"type":"string","description":"The title."},"body":{"type":"string","description":"What it says."}},"#,
                r#""required":["title"]}}]"#
            )
        );
        // What is written is JSON, and says what the row says.
        let read: Value = serde_json::from_str(&row.tools).unwrap();
        assert_eq!(read[1]["parameters"]["required"], json!(["title"]));
        // The second arm: the same tools in the same order, and each
        // tool's parameters by the alphabet. `body` now stands before
        // `title`. What a tool requires is left as the row has it.
        assert_eq!(
            row.tools_in_alphabet,
            concat!(
                r#"[{"name":"turn_on_torch","description":"Turns the torch on.","parameters":{"type":"object","properties":{}}},"#,
                r#"{"name":"note_down","description":"Writes a note.","parameters":{"type":"object","properties":{"#,
                r#""body":{"type":"string","description":"What it says."},"title":{"type":"string","description":"The title."}},"#,
                r#""required":["title"]}}]"#
            )
        );
        // Nothing but the order differs: read as values, the two say
        // the same.
        assert_ne!(row.tools, row.tools_in_alphabet);
        assert_eq!(
            read,
            serde_json::from_str::<Value>(&row.tools_in_alphabet).unwrap()
        );
        assert_eq!(row.tools_in(MOBILE_ARM), Some(row.tools.as_str()));
        assert_eq!(
            row.tools_in(MOBILE_ARM_ALPHABET),
            Some(row.tools_in_alphabet.as_str())
        );
        assert_eq!(row.tools_in("rows-backwards"), None);
        assert_eq!(
            row.expected,
            [
                Call::new("note_down", json!({"title": "Milk"})),
                Call::new("turn_on_torch", json!({}))
            ]
        );
    }

    #[test]
    fn a_row_the_rule_has_no_reading_for_is_refused_and_not_read_in_part() {
        let good = line(EVAL, &two());
        for (from, to, why) in [
            ("\"STRING\"", "\"NUMBER\"", "a type `NUMBER`"),
            ("\"OBJECT\"", "\"ARRAY\"", "a type `ARRAY`"),
            (
                "Current date and time",
                "The date and time",
                "does not begin with the date",
            ),
            ("Day of week is Sunday", "Sunday", "no day of the week"),
            (
                "2024-09-15T17:35:19",
                "15 September 2024",
                "not of the form expected",
            ),
            (
                "\"role\": \"user\"",
                "\"role\": \"human\"",
                "`human` where `user` was expected",
            ),
            (
                "\"description\": \"The title.\"",
                "\"description\": \"The title.\", \"enum\": [\"a\"]",
                "unknown field `enum`",
            ),
        ] {
            assert!(good.contains(from), "{from}");
            let error = row_of(1, &good.replace(from, to)).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        let none = line(EVAL, &json!([]));
        assert!(row_of(1, &none).unwrap_err().contains("no call expected"));
    }

    #[test]
    fn the_rows_are_those_marked_for_evaluation_of_the_file_the_plan_names() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dataset.jsonl");
        let lines = [
            line("train", &two()),
            line(EVAL, &two()),
            // A line that is not for evaluation is not read as a row,
            // whatever it holds.
            json!({"metadata": "train", "tools": "none", "messages": 7}).to_string(),
            line(
                EVAL,
                &json!([{"function": {"name": "turn_on_torch", "arguments": {}}}]),
            ),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let digest = file_digest(&path).unwrap();
        let rows = load(&path, &digest, 2).unwrap();
        assert_eq!(
            rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
            ["mobile-actions/line-00002", "mobile-actions/line-00004"]
        );
        assert_eq!((rows[0].expected.len(), rows[1].expected.len()), (2, 1));
        // Another file, or another number of rows, is refused.
        let error = load(&path, "sha256:00", 2).unwrap_err().to_string();
        assert!(error.contains("and the plan names `sha256:00`"), "{error}");
        let error = load(&path, &digest, 961).unwrap_err().to_string();
        assert!(
            error.contains("holds 2 rows marked `eval`, and the plan names 961"),
            "{error}"
        );
    }

    #[test]
    fn a_reply_passes_where_its_calls_are_the_expected_ones_in_order_and_value() {
        let row = row_of(1, &line(EVAL, &two())).unwrap();
        let note = |title: &str| Call::new("note_down", json!({"title": title}));
        let torch = || Call::new("turn_on_torch", json!({}));
        let verdict = |calls: &[Call]| judge_row(&row, calls);

        assert_eq!(
            verdict(&[note("Milk"), torch()]),
            MobileVerdict {
                passed: true,
                passed_loosely: true,
                failure: None,
                wrong_arguments: Vec::new(),
            }
        );
        // The same calls in the other order: not the row, but loosely it.
        let turned = verdict(&[torch(), note("Milk")]);
        assert_eq!((turned.passed, turned.passed_loosely), (false, true));
        assert_eq!(turned.failure, Some(ANOTHER_ORDER));
        // Text in another case: the same.
        let lower = verdict(&[note(" milk "), torch()]);
        assert_eq!((lower.passed, lower.passed_loosely), (false, true));
        assert_eq!(lower.failure, Some(ANOTHER_ARGUMENT));
        // Another value, an argument more, a call fewer, a call more,
        // another tool, and none.
        let other = verdict(&[note("Eggs"), torch()]);
        assert_eq!(
            (other.passed_loosely, other.failure),
            (false, Some(ANOTHER_ARGUMENT))
        );
        // Wrong text, as the other case was.
        assert_eq!(other.wrong_arguments, ["text"]);
        assert_eq!(lower.wrong_arguments, ["text"]);
        // An argument the row does not expect is of no kind.
        let more = Call::new("note_down", json!({"title": "Milk", "body": ""}));
        let more = verdict(&[more, torch()]);
        assert_eq!(more.failure, Some(ANOTHER_ARGUMENT));
        assert_eq!(more.wrong_arguments, ["other"]);
        // Only a wrong argument has kinds.
        assert!(turned.wrong_arguments.is_empty());
        assert_eq!(verdict(&[note("Milk")]).failure, Some(FEWER_CALLS));
        assert_eq!(
            verdict(&[note("Milk"), torch(), torch()]).failure,
            Some(MORE_CALLS)
        );
        assert_eq!(
            verdict(&[note("Milk"), note("Milk")]).failure,
            Some(ANOTHER_TOOL)
        );
        // Arguments said in another order are the same call, by both
        // comparisons.
        let one = Call::new("note_down", json!({"title": "Milk", "body": "Two pints"}));
        let other = Call::new("note_down", json!({"body": "Two pints", "title": "Milk"}));
        assert_eq!(one, other);
        assert_eq!(loosely(std::slice::from_ref(&one)), loosely(&[other]));
        let none = verdict(&[]);
        assert_eq!(
            (none.passed, none.passed_loosely, none.failure),
            (false, false, Some(NONE_MADE))
        );
    }

    #[test]
    fn a_wrong_date_and_time_is_split_at_its_t_and_all_else_is_text() {
        let event = |arguments: Value| Call::new("create_calendar_event", arguments);
        let row = MobileRow {
            name: "mobile-actions/line-00001".to_owned(),
            line: 1,
            digest: String::new(),
            facts: String::new(),
            tools: "[]".to_owned(),
            tools_in_alphabet: "[]".to_owned(),
            words: String::new(),
            expected: vec![event(
                json!({"datetime": "2025-05-13T13:30:00", "title": "Team Lunch"}),
            )],
        };
        let kinds = |datetime: Value, title: &str| {
            let verdict = judge_row(
                &row,
                &[event(json!({"datetime": datetime, "title": title}))],
            );
            assert_eq!(verdict.failure, Some(ANOTHER_ARGUMENT));
            verdict.wrong_arguments
        };
        // The hour of the afternoon taken for the morning's: a time.
        assert_eq!(kinds(json!("2025-05-13T01:30:00"), "Team Lunch"), ["time"]);
        // Another day: a date.
        assert_eq!(kinds(json!("2025-05-14T13:30:00"), "Team Lunch"), ["date"]);
        // Both, in the order of the kinds.
        assert_eq!(
            kinds(json!("2025-05-14T17:00:00"), "Team Lunch"),
            ["time", "date"]
        );
        // The seconds left off: what stands after the `T` is not the
        // row's, and the rule takes values as they stand.
        assert_eq!(kinds(json!("2025-05-13T13:30"), "Team Lunch"), ["time"]);
        // No `T`, no text, or nothing: wrong in both.
        assert_eq!(
            kinds(json!("13 May at 1:30 pm"), "Team Lunch"),
            ["time", "date"]
        );
        assert_eq!(kinds(json!(20_250_513), "Team Lunch"), ["time", "date"]);
        // The title is text, and is named beside a wrong time.
        assert_eq!(kinds(json!("2025-05-13T13:30:00"), "Lunch"), ["text"]);
        assert_eq!(
            kinds(json!("2025-05-13T09:00:00"), "Lunch"),
            ["time", "text"]
        );
        // What is a date and a time, and what is not.
        assert_eq!(
            date_and_time("2025-05-13T13:30:00"),
            Some(("2025-05-13", "13:30:00"))
        );
        for not in [
            "2025-05-13 13:30:00",
            "2025-05-13T13:30",
            "+359 888 123 456",
            "T",
        ] {
            assert_eq!(date_and_time(not), None, "{not}");
        }
    }
}
