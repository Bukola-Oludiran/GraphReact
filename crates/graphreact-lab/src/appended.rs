//! What a model appended after its function: test code of its own.
//!
//! An answer is asked for as a function. A model may write lines after
//! it that try the function out: assertions, calls that print what it
//! gives, a block that is run when the file is run as a program. The
//! checker runs the answer whole, before the task's tests. So an
//! assertion of the model's own that fails stops the program before any
//! test of the task is reached, and the answer fails whatever its
//! function does.
//!
//! [`without_appended_tests`] gives an answer without those lines, so
//! that the function can be judged alone. It reads the answer as text
//! and runs none of it.
//!
//! The rule, [`APPENDED_RULE`]:
//!
//! - A statement of the answer's top level begins on a line that is not
//!   indented, is not blank and is no comment, and that does not carry
//!   on the line before it: inside brackets or a string of three quotes,
//!   or after a backslash. `elif`, `else`, `except` and `finally` carry
//!   on the statement before them. A statement runs to its last line
//!   that is neither blank nor a comment.
//! - Only what stands after the last `def` or `class` of the top level
//!   is looked at. An answer with neither is left as it is.
//! - There, three kinds of statement are taken out, each with every
//!   line of it: an `assert`; a call and nothing else, as
//!   `print(f(1))` is; and an `if` whose test names `__name__`, which
//!   holds what is run only when the file is run as a program.
//! - Everything else stays: an import, an assignment, a loop, a
//!   comment, a blank line. So does a line that holds several
//!   statements with `;` between them.
//! - An answer whose brackets or strings do not close is left as it is.

use serde::Serialize;

/// The rule's revision. A judging that takes appended test code out
/// says which rule it did so by.
pub const APPENDED_RULE: &str = "appended/1";

/// How many statements were taken out of an answer, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct TakenOut {
    /// `assert` statements.
    pub assertions: u64,
    /// Statements that are a call and nothing else.
    pub calls: u64,
    /// `if` blocks whose test names `__name__`.
    pub run_as_a_program: u64,
}

impl TakenOut {
    /// Whether anything was taken out.
    #[must_use]
    pub fn any(&self) -> bool {
        self.assertions + self.calls + self.run_as_a_program > 0
    }
}

/// What a character of an answer is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Code, and how many brackets are open around it. A bracket is at
    /// the depth outside it.
    Code(u32),
    /// A string, its quotes and its prefix letters among it, and how
    /// many brackets are open around it.
    Text(u32),
    Comment,
    /// Outside brackets: a backslash that joins a line to the next,
    /// and the ends of lines.
    Join,
}

/// An answer read as text: what each character is part of, and where
/// each line begins and whether it begins a statement or carries one on.
struct Read {
    chars: Vec<char>,
    parts: Vec<Part>,
    /// For each line: the index of its first character, and whether
    /// nothing is carried into it from the line before.
    lines: Vec<(usize, bool)>,
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Read an answer. `None` if a bracket closes that was never opened, or
/// a bracket or a string is still open at its end.
fn read(text: &str) -> Option<Read> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = vec![Part::Join; chars.len()];
    let mut lines = vec![(0, true)];
    let mut depth = 0_u32;
    // The quote a string was opened with, and whether by three of it.
    let mut string: Option<(char, bool)> = None;
    let mut comment = false;
    let mut joined = false;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c == '\n' {
            if matches!(string, Some((_, false))) {
                // A string of one quote does not run past its line.
                return None;
            }
            comment = false;
            // Inside brackets the end of a line is part of what the
            // brackets hold, and joins nothing.
            parts[at] = if string.is_some() {
                Part::Text(depth)
            } else if depth > 0 {
                Part::Code(depth)
            } else {
                Part::Join
            };
            let carried = depth > 0 || string.is_some() || joined;
            joined = false;
            lines.push((at + 1, !carried));
            at += 1;
            continue;
        }
        if comment {
            parts[at] = Part::Comment;
            at += 1;
            continue;
        }
        if let Some((quote, three)) = string {
            parts[at] = Part::Text(depth);
            if c == '\\' && at + 1 < chars.len() {
                // Whatever follows a backslash is part of the string,
                // a quote and the end of a line among it.
                parts[at + 1] = Part::Text(depth);
                if chars[at + 1] == '\n' {
                    lines.push((at + 2, false));
                }
                at += 2;
                continue;
            }
            if c == quote {
                if !three {
                    string = None;
                } else if chars.get(at + 1) == Some(&quote) && chars.get(at + 2) == Some(&quote) {
                    parts[at + 1] = Part::Text(depth);
                    parts[at + 2] = Part::Text(depth);
                    string = None;
                    at += 2;
                }
            }
            at += 1;
            continue;
        }
        joined = false;
        match c {
            '#' => {
                comment = true;
                parts[at] = Part::Comment;
            }
            '\'' | '"' => {
                // The letters that stand before a string's quote are
                // part of it: `r`, `b`, `u`, `f` and pairs of them.
                let mut before = at;
                while before > 0
                    && at - before < 2
                    && "rRbBuUfF".contains(chars[before - 1])
                    && matches!(parts[before - 1], Part::Code(_))
                {
                    before -= 1;
                }
                if before == 0 || !is_name(chars[before - 1]) {
                    for part in &mut parts[before..at] {
                        *part = Part::Text(depth);
                    }
                }
                parts[at] = Part::Text(depth);
                let three = chars.get(at + 1) == Some(&c) && chars.get(at + 2) == Some(&c);
                if three {
                    parts[at + 1] = Part::Text(depth);
                    parts[at + 2] = Part::Text(depth);
                    at += 2;
                }
                string = Some((c, three));
            }
            '(' | '[' | '{' => {
                parts[at] = Part::Code(depth);
                depth += 1;
            }
            ')' | ']' | '}' => {
                depth = depth.checked_sub(1)?;
                parts[at] = Part::Code(depth);
            }
            '\\' if chars.get(at + 1) == Some(&'\n') => {
                parts[at] = if depth > 0 {
                    Part::Code(depth)
                } else {
                    Part::Join
                };
                joined = true;
            }
            _ => parts[at] = Part::Code(depth),
        }
        at += 1;
    }
    if depth > 0 || string.is_some() {
        return None;
    }
    Some(Read {
        chars,
        parts,
        lines,
    })
}

impl Read {
    /// Where line `line` ends: the index after its last character, its
    /// end of line among them.
    fn end_of(&self, line: usize) -> usize {
        self.lines
            .get(line + 1)
            .map_or(self.chars.len(), |(start, _)| *start)
    }

    /// The first character of a line that is not a space or a tab, if
    /// the line has one.
    fn first_of(&self, line: usize) -> Option<char> {
        self.chars[self.lines[line].0..self.end_of(line)]
            .iter()
            .copied()
            .find(|c| !c.is_whitespace())
    }

    /// Whether a line begins a statement of its own and is blank or a
    /// comment and nothing else.
    fn says_nothing(&self, line: usize) -> bool {
        self.lines[line].1 && matches!(self.first_of(line), None | Some('#'))
    }

    /// The word a line begins with.
    fn first_word(&self, line: usize) -> String {
        self.chars[self.lines[line].0..self.end_of(line)]
            .iter()
            .take_while(|c| is_name(**c))
            .collect()
    }

    /// Whether a line begins a statement of the top level.
    fn begins_a_statement(&self, line: usize) -> bool {
        let (start, fresh) = self.lines[line];
        fresh
            && !self.says_nothing(line)
            && self.chars.get(start).is_some_and(|c| !c.is_whitespace())
            && !["elif", "else", "except", "finally"].contains(&self.first_word(line).as_str())
    }

    /// The code of some lines with what stands inside brackets and
    /// strings left out: a string is one `"`, a pair of brackets is the
    /// pair with nothing between, and a comment is nothing.
    fn outline(&self, from: usize, to: usize) -> String {
        let mut outline = String::new();
        let mut in_text = false;
        for at in from..to {
            match self.parts[at] {
                Part::Text(0) => {
                    if !in_text {
                        outline.push('"');
                    }
                    in_text = true;
                    continue;
                }
                Part::Code(0) => outline.push(self.chars[at]),
                Part::Join => outline.push(' '),
                Part::Code(_) | Part::Text(_) | Part::Comment => {}
            }
            in_text = false;
        }
        outline
    }

    /// Whether the code of some lines, inside brackets too, names
    /// `__name__`.
    fn names_the_program(&self, from: usize, to: usize) -> bool {
        let code: String = (from..to)
            .filter(|at| matches!(self.parts[*at], Part::Code(_)))
            .map(|at| self.chars[at])
            .collect();
        code.contains("__name__")
    }
}

/// The words of Python that no call begins with.
const NOT_CALLED: [&str; 31] = [
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

/// One piece of an outline.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
    Name(String),
    Dot,
    Text,
    /// A pair of round brackets.
    Round,
    /// A pair of square or curly ones.
    Square,
}

/// The pieces of an outline. `None` if it holds anything that is none
/// of them: an operator, a comma, a colon, a number.
fn pieces(outline: &str) -> Option<Vec<Piece>> {
    let chars: Vec<char> = outline.chars().collect();
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let pair = |close: char| chars.get(at + 1) == Some(&close);
        if c.is_whitespace() {
            at += 1;
        } else if c.is_alphabetic() || c == '_' {
            let name: String = chars[at..].iter().take_while(|c| is_name(**c)).collect();
            at += name.chars().count();
            pieces.push(Piece::Name(name));
        } else if c == '.' {
            pieces.push(Piece::Dot);
            at += 1;
        } else if c == '"' {
            pieces.push(Piece::Text);
            at += 1;
        } else if c == '(' && pair(')') {
            pieces.push(Piece::Round);
            at += 2;
        } else if (c == '[' && pair(']')) || (c == '{' && pair('}')) {
            pieces.push(Piece::Square);
            at += 2;
        } else {
            return None;
        }
    }
    Some(pieces)
}

/// Whether an outline is a call and nothing else. What is called is a
/// name that is no word of the language's, a string or several, or a
/// pair of brackets. After it come any of `.name` and pairs of
/// brackets, one at least, and the last of them is round.
fn is_a_call(outline: &str) -> bool {
    let Some(pieces) = pieces(outline) else {
        return false;
    };
    let mut rest = pieces.iter().peekable();
    match rest.next() {
        Some(Piece::Name(name)) if !NOT_CALLED.contains(&name.as_str()) => {}
        Some(Piece::Text) => {
            while rest.peek() == Some(&&Piece::Text) {
                rest.next();
            }
        }
        Some(Piece::Round | Piece::Square) => {}
        _ => return false,
    }
    let mut ends_round = false;
    while let Some(piece) = rest.next() {
        ends_round = match piece {
            Piece::Dot => match rest.next() {
                Some(Piece::Name(_)) => false,
                _ => return false,
            },
            Piece::Round => true,
            Piece::Square => false,
            Piece::Name(_) | Piece::Text => return false,
        };
    }
    ends_round
}

/// What a statement of the top level is, as far as the rule asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Defines,
    Asserts,
    Calls,
    RunAsAProgram,
    Other,
}

/// An answer without the test code its model appended after its
/// function, and how much was taken out. See the module's own words for
/// the rule.
///
/// An answer nothing is taken out of is given back character for
/// character.
#[must_use]
pub fn without_appended_tests(answer: &str) -> (String, TakenOut) {
    let untouched = || (answer.to_owned(), TakenOut::default());
    let Some(read) = read(answer) else {
        return untouched();
    };
    let count = read.lines.len();
    // Each statement of the top level: its first line, the line after
    // its last, and what it is.
    let begins: Vec<usize> = (0..count)
        .filter(|line| read.begins_a_statement(*line))
        .collect();
    let mut statements = Vec::new();
    for (at, first) in begins.iter().enumerate() {
        let mut after = begins.get(at + 1).copied().unwrap_or(count);
        while after > first + 1 && read.says_nothing(after - 1) {
            after -= 1;
        }
        // Its first line, with every line that line carries on to.
        let mut head = first + 1;
        while head < after && !read.lines[head].1 {
            head += 1;
        }
        let (from, head_to, to) = (
            read.lines[*first].0,
            read.end_of(head - 1),
            read.end_of(after - 1),
        );
        let word = read.first_word(*first);
        let second = read.outline(from, head_to);
        let second = second
            .trim_start_matches(|c: char| is_name(c))
            .trim_start()
            .to_owned();
        let kind = match word.as_str() {
            "def" | "class" => Kind::Defines,
            "async" if second.starts_with("def") => Kind::Defines,
            "assert" => Kind::Asserts,
            "if" if read.names_the_program(from, head_to) => Kind::RunAsAProgram,
            _ => {
                if is_a_call(&read.outline(from, to)) {
                    Kind::Calls
                } else {
                    Kind::Other
                }
            }
        };
        // A line of several statements is left whole.
        let several = kind != Kind::RunAsAProgram && read.outline(from, to).contains(';');
        statements.push((*first, after, if several { Kind::Other } else { kind }));
    }
    let Some(last_definition) = statements
        .iter()
        .rposition(|(_, _, kind)| *kind == Kind::Defines)
    else {
        return untouched();
    };
    let mut taken = TakenOut::default();
    let mut out = vec![false; count];
    for (first, after, kind) in &statements[last_definition + 1..] {
        match kind {
            Kind::Asserts => taken.assertions += 1,
            Kind::Calls => taken.calls += 1,
            Kind::RunAsAProgram => taken.run_as_a_program += 1,
            Kind::Defines | Kind::Other => continue,
        }
        for line in &mut out[*first..*after] {
            *line = true;
        }
    }
    if !taken.any() {
        return untouched();
    }
    let kept: String = (0..count)
        .filter(|line| !out[*line])
        .flat_map(|line| read.chars[read.lines[line].0..read.end_of(line)].iter())
        .collect();
    (kept, taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(assertions: u64, calls: u64, run_as_a_program: u64) -> TakenOut {
        TakenOut {
            assertions,
            calls,
            run_as_a_program,
        }
    }

    const HALVE: &str = "def halve(n):\n    return n // 2\n";

    #[test]
    fn assertions_and_calls_after_the_last_function_are_taken_out() {
        let answer = format!(
            "{HALVE}\n# Test cases\nassert halve(4) == 2\nassert halve(5) == 2, \"odd\"\nprint(halve(8))  # 4\n"
        );
        let (kept, out) = without_appended_tests(&answer);
        assert_eq!(kept, format!("{HALVE}\n# Test cases\n"));
        assert_eq!(out, taken(2, 1, 0));
        // An answer that holds nothing after its function is given back
        // as it was.
        assert_eq!(
            without_appended_tests(HALVE),
            (HALVE.to_owned(), TakenOut::default())
        );
    }

    #[test]
    fn a_statement_of_several_lines_goes_with_every_line_of_it() {
        let answer = format!(
            "{HALVE}assert halve(\n    4\n) == 2\nprint(\n    halve(8),\n    '''two\nlines''',\n)\nassert halve(2) == 1, \\\n    'one'\nx = 1\n"
        );
        let (kept, out) = without_appended_tests(&answer);
        assert_eq!(kept, format!("{HALVE}x = 1\n"));
        assert_eq!(out, taken(2, 1, 0));
    }

    #[test]
    fn a_block_that_is_run_as_a_program_goes_whole_and_another_if_stays() {
        let answer = format!(
            "{HALVE}\nif __name__ == \"__main__\":\n    print(halve(4))\n\n    # and once more\n    print(halve(6))\n# the end\n"
        );
        let (kept, out) = without_appended_tests(&answer);
        assert_eq!(kept, format!("{HALVE}\n# the end\n"));
        assert_eq!(out, taken(0, 0, 1));
        // An `if` on anything else is no test code by this rule, with
        // its `else` or without.
        let other = format!("{HALVE}if halve(4) == 2:\n    print('ok')\nelse:\n    print('no')\n");
        assert_eq!(
            without_appended_tests(&other),
            (other.clone(), TakenOut::default())
        );
        // A name in a string is no name.
        let named = format!("{HALVE}if halve(2) == '__name__':\n    pass\n");
        assert_eq!(
            without_appended_tests(&named),
            (named.clone(), TakenOut::default())
        );
    }

    #[test]
    fn what_stands_before_the_last_function_stays() {
        let answer = format!(
            "import math\nassert math.pi > 3\nprint(math.pi)\n{HALVE}assert halve(2) == 1\n"
        );
        let (kept, out) = without_appended_tests(&answer);
        assert_eq!(
            kept,
            format!("import math\nassert math.pi > 3\nprint(math.pi)\n{HALVE}")
        );
        assert_eq!(out, taken(1, 0, 0));
        // A class is a definition as a function is, and so is a
        // function that waits.
        for definition in [
            "class Half:\n    pass\n",
            "async def halve(n):\n    return n // 2\n",
            "@cache\ndef halve(n):\n    return n // 2\n",
        ] {
            let answer = format!("print(1)\n{definition}print(2)\n");
            assert_eq!(
                without_appended_tests(&answer),
                (format!("print(1)\n{definition}"), taken(0, 1, 0)),
                "{definition}"
            );
        }
    }

    #[test]
    fn an_assignment_an_import_a_loop_and_several_statements_on_a_line_stay() {
        for kept in [
            "cases = [(4, 2), (5, 2)]\n",
            "result = halve(4)\n",
            "import sys\n",
            "from math import floor\n",
            "for n in range(3):\n    assert halve(2 * n) == n\n",
            "while False:\n    print(halve(2))\n",
            "try:\n    print(halve(2))\nexcept ValueError:\n    pass\nfinally:\n    pass\n",
            "with open('x') as f:\n    print(f)\n",
            "assert halve(2) == 1; print(halve(4))\n",
            "halve(2) == 1\n",
            "not halve(0)\n",
            "halve(2), halve(4)\n",
            "halve\n",
            "\"\"\"A string of three quotes.\"\"\"\n",
            "(halve(2))\n",
            "del(halve)\n",
            "raise(ValueError(halve(2)))\n",
            "halve(2).real\n",
            "x = y = halve(2)\n",
        ] {
            let answer = format!("{HALVE}{kept}");
            assert_eq!(
                without_appended_tests(&answer),
                (answer.clone(), TakenOut::default()),
                "{kept}"
            );
        }
    }

    #[test]
    fn a_call_is_a_name_a_string_or_brackets_and_then_round_brackets_last() {
        for call in [
            "print(halve(2))\n",
            "halve(2)\n",
            "halve (2)\n",
            "sys.stdout.write(str(halve(2)))\n",
            "tests[0](halve)\n",
            "make()(halve)\n",
            "\", \".join([str(halve(2))])\n",
            "f\"{halve(2)}\".strip()\n",
            "print(halve(2))  # 1\n",
            "print(\"a ) b\", '#', halve(2))\n",
            "(lambda: halve(2))()\n",
            "unittest.main()\n",
        ] {
            let answer = format!("{HALVE}{call}");
            assert_eq!(
                without_appended_tests(&answer),
                (HALVE.to_owned(), taken(0, 1, 0)),
                "{call}"
            );
        }
    }

    #[test]
    fn brackets_strings_and_comments_do_not_hide_where_a_statement_begins() {
        // What looks like a statement inside a string of three quotes,
        // inside brackets or after a backslash is none.
        let answer = format!(
            "{HALVE}text = \"\"\"\nassert halve(1) == 5\n\"\"\"\ncases = [\nhalve(2),\n]\ntotal = 1 + \\\nhalve(2)\nassert halve(4) == 2  # ) ' \"\n"
        );
        let (kept, out) = without_appended_tests(&answer);
        assert_eq!(
            kept,
            format!(
                "{HALVE}text = \"\"\"\nassert halve(1) == 5\n\"\"\"\ncases = [\nhalve(2),\n]\ntotal = 1 + \\\nhalve(2)\n"
            )
        );
        assert_eq!(out, taken(1, 0, 0));
        // A quote after a backslash ends no string, and a raw string's
        // backslash still keeps its quote.
        let quoted = format!("{HALVE}assert halve(2) == 1, 'it\\'s'\nprint(r'\\'', halve(2))\n");
        assert_eq!(
            without_appended_tests(&quoted),
            (HALVE.to_owned(), taken(1, 1, 0))
        );
    }

    #[test]
    fn an_answer_that_does_not_close_or_defines_nothing_is_left_as_it_is() {
        for answer in [
            // A bracket left open, one closed that was never opened, a
            // string of three quotes with no end, and a string of one
            // that runs off its line.
            format!("{HALVE}print(halve(2)\nassert halve(2) == 1\n"),
            format!("{HALVE}assert halve(2) == 1)\n"),
            format!("{HALVE}assert halve(2) == 1\n\"\"\"never closed\n"),
            format!("{HALVE}assert halve(2) == 'one\n"),
            // Nothing defined at the top level.
            "assert 1 == 1\nprint(2)\n".to_owned(),
            "    def halve(n):\n        return n // 2\nassert 1\n".to_owned(),
            String::new(),
        ] {
            assert_eq!(
                without_appended_tests(&answer),
                (answer.clone(), TakenOut::default()),
                "{answer}"
            );
        }
    }

    #[test]
    fn an_answer_with_no_end_of_line_at_its_end_and_one_with_returns_are_read_too() {
        let (kept, out) = without_appended_tests(&format!("{HALVE}assert halve(2) == 1"));
        assert_eq!((kept.as_str(), out), (HALVE, taken(1, 0, 0)));
        let (kept, out) = without_appended_tests(
            "def halve(n):\r\n    return n // 2\r\nassert halve(2) == 1\r\nx = 1\r\n",
        );
        assert_eq!(
            (kept.as_str(), out),
            (
                "def halve(n):\r\n    return n // 2\r\nx = 1\r\n",
                taken(1, 0, 0)
            )
        );
    }
}
