//! A read-only reader of SQLite database files, enough to scan a rowid table whole: the file
//! header, table b-tree pages, overflow chains and records. Indexes are not read.

mod columns;

use crate::Error;
use columns::columns;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Null,
    Int(i64),
    Real(f64),
    Text(Vec<u8>),
    Blob(Vec<u8>),
}

impl Cell {
    pub fn text(&self) -> Option<String> {
        match self {
            Cell::Text(t) | Cell::Blob(t) => Some(String::from_utf8_lossy(t).into_owned()),
            Cell::Int(n) => Some(n.to_string()),
            Cell::Real(r) => Some(r.to_string()),
            Cell::Null => None,
        }
    }

    pub fn int(&self) -> i64 {
        match self {
            Cell::Int(n) => *n,
            Cell::Real(r) => *r as i64,
            Cell::Text(t) => String::from_utf8_lossy(t).trim().parse().unwrap_or(0),
            _ => 0,
        }
    }
}

pub struct Database<'a> {
    bytes: &'a [u8],
    page_size: usize,
    usable: usize,
}

/// A table's column names, in declaration order, and its rows.
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    pub fn column(&self, name: &str) -> Result<usize, Error> {
        self.columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error(format!("no column {name}")))
    }
}

fn bad(what: &str) -> Error {
    Error(format!("a malformed SQLite database: {what}"))
}

impl<'a> Database<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Database<'a>, Error> {
        if bytes.len() < 100 || &bytes[..16] != b"SQLite format 3\0" {
            return Err(bad("no SQLite header"));
        }
        let raw = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
        let page_size = if raw == 1 { 65536 } else { raw };
        if page_size < 512 || !page_size.is_power_of_two() {
            return Err(bad("page size"));
        }
        if u32::from_be_bytes(bytes[56..60].try_into().expect("4 bytes")) > 1 {
            return Err(Error("a SQLite database not in UTF-8".into()));
        }
        Ok(Database {
            bytes,
            page_size,
            usable: page_size - bytes[20] as usize,
        })
    }

    /// Every row of a rowid table, by its `CREATE TABLE` statement's columns.
    pub fn table(&self, name: &str) -> Result<Table, Error> {
        let master = self.scan(1)?;
        for row in master {
            let field = |i: usize| row.get(i).and_then(Cell::text).unwrap_or_default();
            if field(0) == "table" && field(1).eq_ignore_ascii_case(name) {
                let root = row.get(3).map(Cell::int).unwrap_or(0) as usize;
                let (columns, alias) = columns(&field(4));
                let mut rows = self.scan_rowids(root)?;
                for (rowid, cells) in &mut rows {
                    cells.resize(columns.len(), Cell::Null);
                    if let Some(a) = alias.filter(|a| cells[*a] == Cell::Null) {
                        cells[a] = Cell::Int(*rowid);
                    }
                }
                return Ok(Table {
                    columns,
                    rows: rows.into_iter().map(|(_, c)| c).collect(),
                });
            }
        }
        Err(Error(format!("the database has no table {name}")))
    }

    fn scan(&self, root: usize) -> Result<Vec<Vec<Cell>>, Error> {
        Ok(self
            .scan_rowids(root)?
            .into_iter()
            .map(|(_, c)| c)
            .collect())
    }

    fn scan_rowids(&self, root: usize) -> Result<Vec<(i64, Vec<Cell>)>, Error> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut visited = 0usize;
        while let Some(page) = stack.pop() {
            visited += 1;
            if visited > self.bytes.len() / self.page_size + 1 {
                return Err(bad("a b-tree cycle"));
            }
            let data = self.page(page)?;
            let at = if page == 1 { 100 } else { 0 };
            let kind = *data.get(at).ok_or_else(|| bad("page"))?;
            let count = be16(data, at + 3)?;
            let header = if kind == 0x05 { 12 } else { 8 };
            let pointer = |i: usize| be16(data, at + header + 2 * i);
            match kind {
                0x05 => {
                    stack.push(be32(data, at + 8)? as usize);
                    for i in (0..count).rev() {
                        stack.push(be32(data, pointer(i)?)? as usize);
                    }
                }
                0x0d => {
                    for i in 0..count {
                        out.push(self.leaf_cell(data, pointer(i)?)?);
                    }
                }
                _ => return Err(bad("not a table b-tree page")),
            }
        }
        Ok(out)
    }

    fn page(&self, n: usize) -> Result<&'a [u8], Error> {
        let start = n.checked_sub(1).ok_or_else(|| bad("page 0"))? * self.page_size;
        self.bytes
            .get(start..start + self.page_size)
            .ok_or_else(|| bad("a page past the end"))
    }

    fn leaf_cell(&self, data: &[u8], at: usize) -> Result<(i64, Vec<Cell>), Error> {
        let (size, n) = varint(data, at)?;
        let (rowid, m) = varint(data, at + n)?;
        let start = at + n + m;
        let size = size as usize;
        let u = self.usable;
        let x = u - 35;
        let local = if size <= x {
            size
        } else {
            let min = (u - 12) * 32 / 255 - 23;
            let k = min + (size - min) % (u - 4);
            if k <= x { k } else { min }
        };
        let mut payload = data
            .get(start..start + local)
            .ok_or_else(|| bad("cell"))?
            .to_vec();
        if local < size {
            let mut next = be32(data, start + local)? as usize;
            while payload.len() < size {
                let page = self.page(next)?;
                let take = (size - payload.len()).min(u - 4);
                payload.extend_from_slice(page.get(4..4 + take).ok_or_else(|| bad("overflow"))?);
                next = be32(page, 0)? as usize;
            }
        }
        Ok((rowid as i64, record(&payload)?))
    }
}

fn record(p: &[u8]) -> Result<Vec<Cell>, Error> {
    let (header_size, mut at) = varint(p, 0)?;
    let mut body = header_size as usize;
    let mut out = Vec::new();
    while at < header_size as usize {
        let (t, n) = varint(p, at)?;
        at += n;
        let len = match t {
            0 | 8 | 9 => 0,
            1..=4 => t as usize,
            5 => 6,
            6 | 7 => 8,
            t if t >= 12 => ((t - 12) / 2) as usize,
            _ => return Err(bad("serial type")),
        };
        let bytes = p.get(body..body + len).ok_or_else(|| bad("record"))?;
        body += len;
        out.push(match t {
            0 => Cell::Null,
            8 => Cell::Int(0),
            9 => Cell::Int(1),
            1..=6 => {
                let mut v = if bytes[0] & 0x80 != 0 { -1i64 } else { 0 };
                for b in bytes {
                    v = (v << 8) | *b as i64;
                }
                Cell::Int(v)
            }
            7 => Cell::Real(f64::from_bits(u64::from_be_bytes(
                bytes.try_into().expect("8 bytes"),
            ))),
            t if t % 2 == 0 => Cell::Blob(bytes.to_vec()),
            _ => Cell::Text(bytes.to_vec()),
        });
    }
    Ok(out)
}

fn varint(p: &[u8], at: usize) -> Result<(u64, usize), Error> {
    let mut v = 0u64;
    for i in 0..9 {
        let b = *p.get(at + i).ok_or_else(|| bad("varint"))?;
        if i == 8 {
            return Ok(((v << 8) | b as u64, 9));
        }
        v = (v << 7) | (b & 0x7f) as u64;
        if b & 0x80 == 0 {
            return Ok((v, i + 1));
        }
    }
    unreachable!("a varint ends by its 9th byte")
}

fn be16(p: &[u8], at: usize) -> Result<usize, Error> {
    p.get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
        .ok_or_else(|| bad("short page"))
}

fn be32(p: &[u8], at: usize) -> Result<u32, Error> {
    p.get(at..at + 4)
        .map(|b| u32::from_be_bytes(b.try_into().expect("4 bytes")))
        .ok_or_else(|| bad("short page"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_and_records() {
        assert_eq!(varint(&[0x81, 0x00], 0).unwrap(), (128, 2));
        // header 4 bytes: NULL, int8, text of 2 bytes
        let rec = [4, 0, 1, 17, 0xff, b'h', b'i'];
        assert_eq!(
            record(&rec).unwrap(),
            vec![Cell::Null, Cell::Int(-1), Cell::Text(b"hi".to_vec())]
        );
    }

    #[test]
    fn refuses_other_files() {
        assert!(Database::open(&[0u8; 200]).is_err());
    }
}
