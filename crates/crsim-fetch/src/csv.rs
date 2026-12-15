//! The game's CSV files split into records and cells: comma separated; a cell quoted with `"` may
//! hold commas and line breaks, `""` inside quotes is one quote, and a quote in the middle of an
//! unquoted cell is an ordinary character, as is anything after a closing quote. A blank line is a
//! record of no cells.

pub type Record = Vec<String>;

#[derive(Clone, Copy, PartialEq)]
enum State {
    StartRecord,
    StartField,
    InField,
    InQuoted,
    QuoteInQuoted,
    EatNewline,
}

/// Line breaks as `\n`, whichever of `\r\n`, `\r` or `\n` the text uses.
pub fn universal_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The records of a text whose line breaks are `\n`: each line keeps its `\n`.
pub fn records(text: &str) -> Result<Vec<Record>, String> {
    parse(text.split_inclusive('\n'))
}

/// The records of a text split at every line boundary Python's `str.splitlines` knows.
pub fn split_line_records(text: &str) -> Result<Vec<Record>, String> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        match rest.char_indices().find(|(_, c)| is_line_boundary(*c)) {
            Some((i, c)) => {
                lines.push(&rest[..i]);
                let skip = if c == '\r' && rest[i + 1..].starts_with('\n') {
                    2
                } else {
                    c.len_utf8()
                };
                rest = &rest[i + skip..];
            }
            None => {
                lines.push(rest);
                rest = "";
            }
        }
    }
    parse(lines.into_iter())
}

/// The data records grouped into rows: a row starts at a record whose first cell is set, and the
/// records after it, up to the next such record, are its own.
pub fn named_rows(records: &[Record]) -> Vec<(&str, Vec<&Record>)> {
    let mut rows: Vec<(&str, Vec<&Record>)> = Vec::new();
    for cells in records {
        match cells.first().filter(|c| !c.is_empty()) {
            Some(name) => rows.push((name, vec![cells])),
            None => {
                if let Some(last) = rows.last_mut() {
                    last.1.push(cells);
                }
            }
        }
    }
    rows
}

fn is_line_boundary(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{b}'
            | '\u{c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

fn parse<'a>(lines: impl Iterator<Item = &'a str>) -> Result<Vec<Record>, String> {
    let mut records = Vec::new();
    let mut fields: Record = Vec::new();
    let mut field = String::new();
    let mut state = State::StartRecord;
    for line in lines {
        for next in line.chars().map(Some).chain(std::iter::once(None)) {
            let eol = next.is_none();
            let c = next.unwrap_or('\0');
            let newline = !eol && (c == '\n' || c == '\r');
            if state == State::StartRecord {
                if eol {
                    continue;
                }
                if newline {
                    state = State::EatNewline;
                    continue;
                }
                state = State::StartField;
            }
            match state {
                State::StartField => {
                    if eol || newline {
                        fields.push(std::mem::take(&mut field));
                        state = if eol {
                            State::StartRecord
                        } else {
                            State::EatNewline
                        };
                    } else if c == '"' {
                        state = State::InQuoted;
                    } else if c == ',' {
                        fields.push(std::mem::take(&mut field));
                    } else {
                        field.push(c);
                        state = State::InField;
                    }
                }
                State::InField => {
                    if eol || newline {
                        fields.push(std::mem::take(&mut field));
                        state = if eol {
                            State::StartRecord
                        } else {
                            State::EatNewline
                        };
                    } else if c == ',' {
                        fields.push(std::mem::take(&mut field));
                        state = State::StartField;
                    } else {
                        field.push(c);
                    }
                }
                State::InQuoted => {
                    if eol {
                        continue;
                    }
                    if c == '"' {
                        state = State::QuoteInQuoted;
                    } else {
                        field.push(c);
                    }
                }
                State::QuoteInQuoted => {
                    if !eol && c == '"' {
                        field.push('"');
                        state = State::InQuoted;
                    } else if !eol && c == ',' {
                        fields.push(std::mem::take(&mut field));
                        state = State::StartField;
                    } else if eol || newline {
                        fields.push(std::mem::take(&mut field));
                        state = if eol {
                            State::StartRecord
                        } else {
                            State::EatNewline
                        };
                    } else {
                        field.push(c);
                        state = State::InField;
                    }
                }
                State::EatNewline => {
                    if eol {
                        state = State::StartRecord;
                    } else if !newline {
                        return Err("a line break inside an unquoted cell".into());
                    }
                }
                State::StartRecord => unreachable!("handled above"),
            }
        }
        if state == State::StartRecord {
            records.push(std::mem::take(&mut fields));
        }
    }
    // the end of the text inside a record: keep what was read
    if !field.is_empty() || state == State::InQuoted {
        fields.push(field);
        records.push(fields);
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(v: &[&str]) -> Record {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn quoted_cells_and_blank_lines() {
        let got = records("a,\"b,c\",d\n\n\"x\"\"y\",\"multi\nline\"\nq\"r,s\"t\n").unwrap();
        assert_eq!(
            got,
            vec![
                rec(&["a", "b,c", "d"]),
                rec(&[]),
                rec(&["x\"y", "multi\nline"]),
                rec(&["q\"r", "s\"t"])
            ]
        );
    }

    #[test]
    fn unterminated_quote_keeps_what_was_read() {
        assert_eq!(records("a,\"bc").unwrap(), vec![rec(&["a", "bc"])]);
    }

    #[test]
    fn splitlines_boundaries() {
        let got = split_line_records("1,a\r\n2,b\u{2028}3,c").unwrap();
        assert_eq!(
            got,
            vec![rec(&["1", "a"]), rec(&["2", "b"]), rec(&["3", "c"])]
        );
    }

    #[test]
    fn newlines_normalized() {
        assert_eq!(universal_newlines("a\r\nb\rc\n"), "a\nb\nc\n");
    }
}
