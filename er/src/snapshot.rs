use crate::ErSaved;
use crate::walk::ErEntryKind;
use alloc::{borrow::Cow, string::String, vec::Vec};

/// A copy of the tree's messages and locations that outlives the original errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub struct ErSnapshot {
    pub rows: Vec<ErSnapshotRow>,
}

/// A report row. Parent indices refer to errors in traversal order and skip saved rows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ErSnapshotRow {
    Error(ErSnapshotEntry),
    Saved {
        saved: ErSaved,
        parent: Option<usize>,
        depth: usize,
        is_last: bool,
    },
}

/// One saved error, not one printed line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ErSnapshotEntry {
    pub message: String,
    pub kind: ErEntryKind,
    pub index: usize,
    pub parent: Option<usize>,
    pub depth: usize,
    pub is_last: bool,
    pub source_truncated: bool,
    pub src_location: Option<ErSnapshotLocation>,
}

/// File, line, column.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ErSnapshotLocation {
    pub file: Cow<'static, str>,
    pub line: u32,
    pub column: u32,
}
