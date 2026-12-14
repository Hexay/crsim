//! Reads a TileMap from a bundled text resource: `#` lines and blank lines are skipped, every other
//! line is one row, top first, of whitespace-separated integers; the first row fixes the width.
//! The resources under `resources/` are compiled in.

use crsim_tables::num_parse;

use super::tile_map::TileMap;

const RESOURCES: [(&str, &str); 3] = [
    (
        "/arena/standard_1v1_cells.txt",
        include_str!("../../../resources/arena/standard_1v1_cells.txt"),
    ),
    (
        "/arena/team_2v2_cells.txt",
        include_str!("../../../resources/arena/team_2v2_cells.txt"),
    ),
    (
        "/arena/touchdown_cells.txt",
        include_str!("../../../resources/arena/touchdown_cells.txt"),
    ),
];

/// Panics on a missing or malformed resource.
pub fn load(resource_path: &str) -> TileMap {
    let Some((_, text)) = RESOURCES.iter().find(|(path, _)| *path == resource_path) else {
        panic!("Tile map resource not found: {resource_path}");
    };
    parse(text, resource_path)
}

pub fn parse(text: &str, source: &str) -> TileMap {
    let mut rows: Vec<Vec<i32>> = Vec::new();
    let mut width: i32 = -1;
    for (line_number, line) in read_lines(text).enumerate() {
        let line_number = line_number + 1;
        let trimmed = num_parse::trim(line);
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // Whitespace here is exactly [ \t\n\x0B\f\r], not Unicode whitespace.
        let tokens: Vec<&str> = trimmed
            .split([' ', '\t', '\n', '\x0B', '\x0C', '\r'])
            .filter(|t| !t.is_empty())
            .collect();
        let count = i32::try_from(tokens.len()).expect("token count fits i32");
        if width == -1 {
            width = count;
        } else if count != width {
            panic!("{source} line {line_number}: expected {width} values, got {count}");
        }
        let row = tokens
            .iter()
            .map(|t| match num_parse::parse_int(t) {
                Some(v) => v,
                None => panic!("{source} line {line_number}: not an integer: {t}"),
            })
            .collect();
        rows.push(row);
    }
    assert!(!rows.is_empty(), "{source} holds no map rows");
    let height = i32::try_from(rows.len()).expect("row count fits i32");
    let values: Vec<i32> = rows.concat();
    TileMap::new(width, height, &values)
}

/// BufferedReader.readLine: lines end at `\n`, `\r` or `\r\n`.
fn read_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let line = &rest[..end];
        let mut next = end;
        if rest[next..].starts_with("\r\n") {
            next += 2;
        } else if next < rest.len() {
            next += 1;
        }
        rest = &rest[next..];
        Some(line)
    })
}
