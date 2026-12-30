//! Source text, byte spans and human-readable positions.

use crate::diagnostics::Diagnostic;

/// Half-open range of UTF-8 byte offsets into the original file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    /// From the start of `self` to the end of `last`.
    pub fn to(self, last: Span) -> Self {
        Span::new(self.start, last.end)
    }
}

/// A line and column pair. The base and unit depend on the method that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

pub const BOM: char = '\u{FEFF}';

/// Lines and character counts, so finding a position does not reread the file.
#[derive(Debug, Clone)]
pub struct LineIndex {
    starts: Vec<usize>,
    /// Characters before every `BLOCK`-th byte.
    counts: Vec<Count>,
}

const BLOCK: usize = 256;

#[derive(Debug, Clone, Copy, Default)]
struct Count {
    scalars: usize,
    utf16: usize,
}

impl Count {
    /// Adds the characters that begin in `bytes`.
    fn add(mut self, bytes: &[u8]) -> Self {
        for byte in bytes {
            let begins = byte & 0xC0 != 0x80;
            self.scalars += usize::from(begins);
            self.utf16 += usize::from(begins) + usize::from(*byte >= 0xF0);
        }
        self
    }
}

impl LineIndex {
    fn new(bytes: &[u8]) -> Self {
        // A leading byte order mark belongs to no column.
        let first = if bytes.starts_with(BOM.to_string().as_bytes()) {
            BOM.len_utf8()
        } else {
            0
        };
        let ends = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
        let mut count = Count::default();
        let mut counts = vec![count];
        for block in bytes.chunks(BLOCK) {
            count = count.add(block);
            counts.push(count);
        }
        LineIndex {
            starts: std::iter::once(first)
                .chain(ends.map(|(offset, _)| offset + 1))
                .collect(),
            counts,
        }
    }

    /// Zero-based index of the line that contains `offset`.
    fn index(&self, offset: usize) -> usize {
        self.starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1)
    }

    /// One-based line number.
    pub fn line(&self, offset: usize) -> usize {
        self.index(offset) + 1
    }
}

/// A file as it was read from disk. `name` is only used for display.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    bytes: Vec<u8>,
    lines: LineIndex,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        SourceFile {
            name: name.into(),
            lines: LineIndex::new(&bytes),
            bytes,
        }
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn lines(&self) -> &LineIndex {
        &self.lines
    }

    pub fn text(&self) -> Result<&str, Diagnostic> {
        std::str::from_utf8(&self.bytes).map_err(|error| {
            let start = error.valid_up_to();
            let end = match error.error_len() {
                Some(length) => start + length,
                None => self.bytes.len(),
            };
            Diagnostic::error(
                "E4003",
                Span::new(start, end),
                "الملف ليس نصًا صالحًا بترميز UTF-8.",
            )
            .with_hint("احفظ الملف من المحرر بترميز UTF-8 ثم أعد المحاولة.")
        })
    }

    /// One-based line and Unicode scalar column, for people.
    pub fn position(&self, offset: usize) -> Position {
        let (line, start, end) = self.line_part(offset);
        Position {
            line: line + 1,
            column: self.count(end).scalars - self.count(start).scalars + 1,
        }
    }

    /// Zero-based line and UTF-16 column, as editors count them.
    pub fn position_utf16(&self, offset: usize) -> Position {
        let (line, start, end) = self.line_part(offset);
        Position {
            line,
            column: self.count(end).utf16 - self.count(start).utf16,
        }
    }

    /// The offset of a position as editors count it. A column after the end of
    /// the line means its end. `None` when there is no such line.
    pub fn offset_utf16(&self, line: usize, column: usize) -> Option<usize> {
        let start = *self.lines.starts.get(line)?;
        let next = self.lines.starts.get(line + 1);
        let rest = std::str::from_utf8(&self.bytes[start..]).ok()?;
        let line = &rest[..next.map_or(rest.len(), |next| next - start)];
        let line = line.trim_end_matches(['\n', '\r']);
        let mut units = 0;
        for (at, c) in line.char_indices() {
            if units >= column {
                return Some(start + at);
            }
            units += c.len_utf16();
        }
        Some(start + line.len())
    }

    /// The zero-based line of `offset`, where it starts, and `offset` itself
    /// kept inside the file.
    fn line_part(&self, offset: usize) -> (usize, usize, usize) {
        let offset = offset.min(self.bytes.len());
        let line = self.lines.index(offset);
        (line, self.lines.starts[line].min(offset), offset)
    }

    /// Characters before `offset`.
    fn count(&self, offset: usize) -> Count {
        let block = offset / BLOCK;
        self.lines.counts[block].add(&self.bytes[block * BLOCK..offset])
    }
}
