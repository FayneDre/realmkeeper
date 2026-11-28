//! Steam's binary KeyValues, the format of `userdata/<user>/config/shortcuts.vdf`
//! (ADR 0032). Lossless: every node is kept with its type, in file order, so
//! a file read and written back without changes is the same bytes; the
//! launcher only adds, changes or removes its own entries.
//!
//! A node is a type byte, a NUL-terminated name, then its value: `0x00` a
//! map (nodes up to `0x08`), `0x01` a NUL-terminated string, `0x02` an
//! int32, `0x03` a float, `0x04` a pointer, `0x06` a colour (4 bytes each),
//! `0x05` a NUL-terminated UTF-16 string, `0x07` a uint64, `0x0A` an int64
//! (8 bytes), all little-endian. The file itself is a map ended by `0x08`.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VdfError {
    #[error("unexpected end of file at byte {0}")]
    Truncated(usize),
    #[error("unknown node type {kind:#04x} at byte {at}")]
    UnknownType { kind: u8, at: usize },
    #[error("a name or string at byte {0} is not UTF-8")]
    NotUtf8(usize),
    #[error("data after the end of the file at byte {0}")]
    Trailing(usize),
}

/// A map: its nodes in file order (names may repeat; Steam's never do).
pub type Map = Vec<(String, Value)>;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Map(Map),
    Str(String),
    Int(i32),
    /// Raw bits: kept as read.
    Float(u32),
    Ptr(u32),
    WStr(Vec<u16>),
    Color(u32),
    U64(u64),
    I64(i64),
}

const MAP: u8 = 0x00;
const STR: u8 = 0x01;
const INT: u8 = 0x02;
const FLOAT: u8 = 0x03;
const PTR: u8 = 0x04;
const WSTR: u8 = 0x05;
const COLOR: u8 = 0x06;
const U64: u8 = 0x07;
const END: u8 = 0x08;
const I64: u8 = 0x0A;

/// Reads a whole file. An empty file is an empty map (Steam writes the
/// file only once a shortcut exists).
pub fn parse(bytes: &[u8]) -> Result<Map, VdfError> {
    if bytes.is_empty() {
        return Ok(Map::new());
    }
    let mut reader = Reader { bytes, at: 0 };
    let map = reader.map()?;
    if reader.at != bytes.len() {
        return Err(VdfError::Trailing(reader.at));
    }
    Ok(map)
}

/// Writes a whole file (the inverse of [`parse`]).
pub fn write(map: &Map) -> Vec<u8> {
    let mut out = Vec::new();
    write_map(&mut out, map);
    out
}

/// The value named `name` in `map`, if any.
pub fn get<'a>(map: &'a Map, name: &str) -> Option<&'a Value> {
    map.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// Sets `name` to `value`: in place when it exists (its position kept),
/// else appended.
pub fn set(map: &mut Map, name: &str, value: Value) {
    match map.iter_mut().find(|(n, _)| n == name) {
        Some((_, slot)) => *slot = value,
        None => map.push((name.to_owned(), value)),
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, VdfError> {
        let b = *self
            .bytes
            .get(self.at)
            .ok_or(VdfError::Truncated(self.at))?;
        self.at += 1;
        Ok(b)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], VdfError> {
        let end = self.at + N;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or(VdfError::Truncated(self.at))?;
        self.at = end;
        Ok(slice.try_into().expect("slice of N bytes"))
    }

    fn cstr(&mut self) -> Result<String, VdfError> {
        let start = self.at;
        let len = self.bytes[start..]
            .iter()
            .position(|b| *b == 0)
            .ok_or(VdfError::Truncated(self.bytes.len()))?;
        self.at = start + len + 1;
        String::from_utf8(self.bytes[start..start + len].to_vec())
            .map_err(|_| VdfError::NotUtf8(start))
    }

    fn wstr(&mut self) -> Result<Vec<u16>, VdfError> {
        let mut units = Vec::new();
        loop {
            let unit = u16::from_le_bytes(self.take::<2>()?);
            if unit == 0 {
                return Ok(units);
            }
            units.push(unit);
        }
    }

    fn map(&mut self) -> Result<Map, VdfError> {
        let mut map = Map::new();
        loop {
            let at = self.at;
            let kind = self.byte()?;
            if kind == END {
                return Ok(map);
            }
            let name = self.cstr()?;
            let value = match kind {
                MAP => Value::Map(self.map()?),
                STR => Value::Str(self.cstr()?),
                INT => Value::Int(i32::from_le_bytes(self.take()?)),
                FLOAT => Value::Float(u32::from_le_bytes(self.take()?)),
                PTR => Value::Ptr(u32::from_le_bytes(self.take()?)),
                WSTR => Value::WStr(self.wstr()?),
                COLOR => Value::Color(u32::from_le_bytes(self.take()?)),
                U64 => Value::U64(u64::from_le_bytes(self.take()?)),
                I64 => Value::I64(i64::from_le_bytes(self.take()?)),
                kind => return Err(VdfError::UnknownType { kind, at }),
            };
            map.push((name, value));
        }
    }
}

fn write_map(out: &mut Vec<u8>, map: &Map) {
    for (name, value) in map {
        let kind = match value {
            Value::Map(_) => MAP,
            Value::Str(_) => STR,
            Value::Int(_) => INT,
            Value::Float(_) => FLOAT,
            Value::Ptr(_) => PTR,
            Value::WStr(_) => WSTR,
            Value::Color(_) => COLOR,
            Value::U64(_) => U64,
            Value::I64(_) => I64,
        };
        out.push(kind);
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        match value {
            Value::Map(inner) => write_map(out, inner),
            Value::Str(s) => {
                out.extend_from_slice(s.as_bytes());
                out.push(0);
            }
            Value::Int(v) => out.extend_from_slice(&v.to_le_bytes()),
            Value::Float(v) | Value::Ptr(v) | Value::Color(v) => {
                out.extend_from_slice(&v.to_le_bytes())
            }
            Value::WStr(units) => {
                for unit in units.iter().chain(std::iter::once(&0)) {
                    out.extend_from_slice(&unit.to_le_bytes());
                }
            }
            Value::U64(v) => out.extend_from_slice(&v.to_le_bytes()),
            Value::I64(v) => out.extend_from_slice(&v.to_le_bytes()),
        }
    }
    out.push(END);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file as Steam writes it: one shortcut with the usual fields.
    fn steam_file() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"\x00shortcuts\x00\x000\x00");
        b.extend_from_slice(b"\x02appid\x00");
        b.extend_from_slice(&(-1_234_567_i32).to_le_bytes());
        b.extend_from_slice(b"\x01AppName\x00Some Game\x00");
        b.extend_from_slice(b"\x01Exe\x00\"/usr/bin/game\"\x00");
        b.extend_from_slice(b"\x02IsHidden\x00\x00\x00\x00\x00");
        b.extend_from_slice(b"\x02LastPlayTime\x00\x10\x20\x30\x40");
        b.extend_from_slice(b"\x00tags\x00\x010\x00favorite\x00\x08");
        b.extend_from_slice(b"\x08\x08\x08");
        b
    }

    #[test]
    fn reads_a_steam_file_and_writes_the_same_bytes() {
        let bytes = steam_file();
        let map = parse(&bytes).unwrap();
        let Some(Value::Map(shortcuts)) = get(&map, "shortcuts") else {
            panic!("no shortcuts map");
        };
        let Some(Value::Map(first)) = get(shortcuts, "0") else {
            panic!("no first shortcut");
        };
        assert_eq!(get(first, "appid"), Some(&Value::Int(-1_234_567)));
        assert_eq!(get(first, "AppName"), Some(&Value::Str("Some Game".into())));
        assert_eq!(write(&map), bytes);
    }

    #[test]
    fn every_value_type_survives_a_round_trip() {
        let map: Map = vec![(
            "root".into(),
            Value::Map(vec![
                ("f".into(), Value::Float(0x3f80_0000)),
                ("p".into(), Value::Ptr(7)),
                ("w".into(), Value::WStr(vec![0x48, 0xe9])),
                ("c".into(), Value::Color(0xff00_ff00)),
                ("u".into(), Value::U64(u64::MAX)),
                ("i".into(), Value::I64(-5)),
            ]),
        )];
        assert_eq!(parse(&write(&map)).unwrap(), map);
    }

    #[test]
    fn an_empty_file_is_an_empty_map() {
        assert_eq!(parse(b"").unwrap(), Map::new());
    }

    #[test]
    fn damaged_files_are_refused_not_rewritten() {
        let bytes = steam_file();
        assert!(matches!(
            parse(&bytes[..bytes.len() - 2]),
            Err(VdfError::Truncated(_))
        ));
        let mut unknown = bytes.clone();
        unknown[0] = 0x09;
        assert!(matches!(
            parse(&unknown),
            Err(VdfError::UnknownType { kind: 0x09, .. })
        ));
        let mut trailing = bytes;
        trailing.push(0);
        assert!(matches!(parse(&trailing), Err(VdfError::Trailing(_))));
    }

    #[test]
    fn set_keeps_the_position_of_an_existing_value() {
        let mut map: Map = vec![("a".into(), Value::Int(1)), ("b".into(), Value::Int(2))];
        set(&mut map, "a", Value::Int(3));
        set(&mut map, "c", Value::Int(4));
        let names: Vec<&str> = map.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(get(&map, "a"), Some(&Value::Int(3)));
    }
}
