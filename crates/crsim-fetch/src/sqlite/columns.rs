//! The columns a `CREATE TABLE` statement declares.

/// The column names of a `CREATE TABLE` statement, and the column that aliases the rowid.
pub fn columns(sql: &str) -> (Vec<String>, Option<usize>) {
    let (Some(open), Some(close)) = (sql.find('('), sql.rfind(')')) else {
        return (Vec::new(), None);
    };
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0, open + 1);
    for (i, c) in sql[..close].char_indices().skip_while(|(i, _)| *i <= open) {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&sql[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&sql[start..close]);
    let mut names = Vec::new();
    let mut alias = None;
    for part in parts {
        let words: Vec<String> = part
            .split_whitespace()
            .map(|w| w.to_ascii_uppercase())
            .collect();
        let Some(first) = words.first() else { continue };
        if ["PRIMARY", "UNIQUE", "CHECK", "FOREIGN", "CONSTRAINT"].contains(&first.as_str()) {
            continue;
        }
        if words.get(1).is_some_and(|t| t == "INTEGER")
            && words.windows(2).any(|w| w[0] == "PRIMARY" && w[1] == "KEY")
        {
            alias = Some(names.len());
        }
        let name = part.split_whitespace().next().unwrap_or_default();
        names.push(
            name.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'))
                .to_owned(),
        );
    }
    (names, alias)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_table_columns() {
        let sql = "CREATE TABLE t(\n id INTEGER PRIMARY KEY, \"name\" TEXT, v NUMERIC(10, 2), \
                   PRIMARY KEY(name)) STRICT";
        let (c, a) = columns(sql);
        assert_eq!(c, ["id", "name", "v"]);
        assert_eq!(a, Some(0));
    }
}
