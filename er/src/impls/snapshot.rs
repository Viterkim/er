#[cfg(feature = "stack_traces")]
use crate::ErSavedKind;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
use crate::ErShared;
use crate::ErSub;
use crate::impls::presentation::report::ReportBuffer;
#[cfg(feature = "stack_traces")]
use crate::impls::saved::ShortTrace;
use crate::render::{MAX_GUTTER_DEPTH, REPORT_CAPACITY, report::ReportRows};
use crate::walk::ErEvents;
use crate::{
    ErBoxedInput, ErReportError, ErSaved, ErSnapshot, ErSnapshotEntry, ErSrcLocation, ErTree,
    ErWalkItem, InternalSnapshotReportRef, IntoErSnapshot,
};
use crate::{ErSnapshotLocation, ErSnapshotRow};
#[cfg(feature = "stack_traces")]
use alloc::string::ToString;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::{boxed::Box, rc::Rc, string::String, vec::Vec};
use core::{error::Error, fmt, mem};
#[cfg(feature = "stack_traces")]
use std::{backtrace::Backtrace, collections::HashMap};

impl ErSnapshotRow {
    pub fn as_error(&self) -> Option<&ErSnapshotEntry> {
        match self {
            Self::Error(entry) => Some(entry),
            Self::Saved { .. } => None,
        }
    }

    pub fn as_saved(&self) -> Option<&ErSaved> {
        match self {
            Self::Error(_) => None,
            Self::Saved { saved, .. } => Some(saved),
        }
    }
}

impl ErSnapshot {
    pub(crate) fn capture(
        error: &(dyn Error + 'static),
        sub: &[ErSub],
        src_location: Option<ErSrcLocation>,
    ) -> Self {
        Self::from_events(ErEvents::new(error, sub, src_location))
    }

    /// Copy the saved rows.
    pub fn er_snapshot(&self) -> Self {
        self.clone()
    }

    /// The saved report as text.
    #[must_use]
    pub fn er_report(&self) -> String {
        self.internal_report().render_string()
    }

    /// Write the saved report straight to a buffer, just like `ErTree::er_write_report`.
    pub fn er_write_report(&self, mut writer: &mut (impl fmt::Write + ?Sized)) -> fmt::Result {
        self.internal_report().write_to(&mut writer)
    }

    /// The saved top error's message.
    pub fn top(&self) -> &str {
        self.rows
            .iter()
            .find_map(|row| match row {
                ErSnapshotRow::Error(entry) => Some(entry.message.as_str()),
                ErSnapshotRow::Saved { .. } => None,
            })
            .unwrap_or("")
    }

    /// The saved report a line at a time, without line endings.
    pub fn for_each_line(&self, emit: impl FnMut(&str)) {
        self.er_report().lines().for_each(emit);
    }

    /// Like `for_each_line()`, but the callback can fail.
    pub fn try_for_each_line<X>(&self, emit: impl FnMut(&str) -> Result<(), X>) -> Result<(), X> {
        self.er_report().lines().try_for_each(emit)
    }

    pub(crate) fn push_save(&mut self, saved: ErSaved) {
        let parent = self
            .rows
            .first()
            .and_then(ErSnapshotRow::as_error)
            .map(|root| root.index);
        let depth = usize::from(parent.is_some());
        let last = if parent.is_none() {
            self.rows.last_mut()
        } else {
            self.rows.iter_mut().rev().find(|row| match row {
                ErSnapshotRow::Error(entry) => entry.depth == 1,
                ErSnapshotRow::Saved { depth, .. } => *depth == 1,
            })
        };
        if let Some(last) = last {
            match last {
                ErSnapshotRow::Error(entry) => entry.is_last = false,
                ErSnapshotRow::Saved { is_last, .. } => *is_last = false,
            }
        }
        self.rows.push(ErSnapshotRow::Saved {
            saved,
            parent,
            depth,
            is_last: true,
        });
    }

    pub(crate) fn internal_report(&self) -> InternalSnapshotReportRef<'_> {
        InternalSnapshotReportRef {
            rows: self.rows.as_slice(),
            extra: &[],
        }
    }
}
impl IntoErSnapshot for ErSnapshot {
    fn into_er_snapshot(self) -> Self {
        self
    }

    fn into_er_report_text(self) -> String {
        self.er_report()
    }

    fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
        (&self).into_er_report_with_saved(extra)
    }
}
impl IntoErSnapshot for &ErSnapshot {
    fn into_er_snapshot(self) -> ErSnapshot {
        self.clone()
    }

    fn into_er_report_text(self) -> String {
        self.er_report()
    }

    fn into_er_report_with_saved(self, extra: &[&[ErSaved]]) -> String {
        if extra.iter().all(|slice| slice.is_empty()) {
            return self.er_report();
        }

        InternalSnapshotReportRef {
            extra,
            ..self.internal_report()
        }
        .render_string()
    }
}
macro_rules! forward_snapshot {
    ([$($generics:tt)*] $outer:ty, [$($inner:tt)+], |$this:ident| $get:expr) => {
        impl<$($generics)* Input> IntoErSnapshot<Input> for $outer
        where
            $($inner)+: IntoErSnapshot<Input>,
        {
            fn into_er_snapshot(self) -> ErSnapshot {
                let $this = self;
                IntoErSnapshot::<Input>::into_er_snapshot($get)
            }

            fn into_er_report_text(self) -> String {
                let $this = self;
                IntoErSnapshot::<Input>::into_er_report_text($get)
            }

            fn into_er_report_with_saved(self, saved: &[&[ErSaved]]) -> String {
                let $this = self;
                IntoErSnapshot::<Input>::into_er_report_with_saved($get, saved)
            }
        }
    };
}
forward_snapshot!([P,] Box<P>, [P], |this| *this);
forward_snapshot!(['a, P: ?Sized,] &'a Box<P>, [&'a P], |this| &**this);
forward_snapshot!(['a, P: ?Sized,] &&'a P, [&'a P], |this| *this);
forward_snapshot!(['a, P: ?Sized,] &'a &mut P, [&'a P], |this| &**this);
forward_snapshot!(['a, P: ?Sized,] &'a mut P, [&'a P], |this| &*this);

macro_rules! shared_presentation {
    ($pointer:ident, $($input:ty),+) => {
        forward_snapshot!(['a, P: ?Sized,] &'a $pointer<P>, [&'a P], |this| &**this);
        forward_snapshot!([P: ?Sized,] $pointer<P>, [for<'a> &'a P], |this| &*this);

        $(
            impl<E: ErReportError<$input>> IntoErSnapshot<$input> for $pointer<ErTree<E>> {
                fn into_er_snapshot(self) -> ErSnapshot {
                    self.er_snapshot()
                }

                fn into_er_report_text(self) -> String {
                    self.er_report()
                }
            }
        )+
    };
}

shared_presentation!(Rc, (), ErBoxedInput);
#[cfg(target_has_atomic = "ptr")]
shared_presentation!(Arc, (), ErBoxedInput);
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
shared_presentation!(ErShared, (), ErBoxedInput);

impl ErSnapshot {
    pub(crate) fn from_events(mut walk: ErEvents<'_>) -> Self {
        let mut rows = Vec::with_capacity(walk.size_hint().0);
        let mut scratch = String::new();
        let mut traces = TraceCache::default();

        while let Some(event) = walk.next_report_row() {
            let entry = match event {
                ErWalkItem::Saved {
                    saved,
                    parent,
                    depth,
                    is_last,
                } => {
                    rows.push(ErSnapshotRow::Saved {
                        saved: traces.capture(saved),
                        parent: Some(parent),
                        depth,
                        is_last,
                    });
                    continue;
                }
                ErWalkItem::Error(entry) => entry,
            };
            let is_final = walk.size_hint().1 == Some(0);
            scratch.clear();
            if !is_final && scratch.capacity() == 0 {
                scratch.reserve(128);
            }
            if fmt::write(&mut scratch, format_args!("{}", entry.error)).is_err() {
                scratch.push_str("ER_FMT_FAILED");
            }

            let message = if is_final && scratch.capacity() <= scratch.len().saturating_add(64) {
                mem::take(&mut scratch)
            } else {
                String::from(scratch.as_str())
            };

            let src_location = entry.src_location.map(|location| ErSnapshotLocation {
                file: location.file().into(),
                line: location.line(),
                column: location.column(),
            });

            rows.push(ErSnapshotRow::Error(ErSnapshotEntry {
                message,
                kind: entry.kind,
                index: entry.index,
                parent: entry.parent,
                depth: entry.depth,
                is_last: entry.is_last,
                source_truncated: entry.source_truncated,
                src_location,
            }));
        }

        Self { rows }
    }
}

#[derive(Default)]
pub struct TraceCache {
    #[cfg(feature = "stack_traces")]
    texts: HashMap<*const Backtrace, String>,
}

impl TraceCache {
    pub fn capture(&mut self, saved: &ErSaved) -> ErSaved {
        #[cfg(feature = "stack_traces")]
        if let ErSavedKind::StackTrace(trace) = &saved.kind {
            let text = self
                .texts
                .entry(Arc::as_ptr(trace))
                .or_insert_with(|| ShortTrace(trace).to_string());
            return ErSaved {
                title: saved.title.clone(),
                kind: ErSavedKind::Text(text.clone()),
            };
        }
        saved.clone()
    }

    pub fn capture_owned(&mut self, saved: ErSaved) -> ErSaved {
        #[cfg(feature = "stack_traces")]
        if let ErSavedKind::StackTrace(trace) = &saved.kind {
            let text = self
                .texts
                .entry(Arc::as_ptr(trace))
                .or_insert_with(|| ShortTrace(trace).to_string());
            return ErSaved {
                title: saved.title,
                kind: ErSavedKind::Text(text.clone()),
            };
        }
        saved
    }
}

impl InternalSnapshotReportRef<'_> {
    fn render_string(&self) -> String {
        let mut capacity = 0usize;
        let valid = self.check_entries(|entry| {
            let message = entry.message.trim_end_matches(['\r', '\n']);
            capacity = capacity.saturating_add(
                message.len()
                    + entry.depth.min(MAX_GUTTER_DEPTH) * 3
                    + usize::from(entry.depth != 0),
            );
        });
        if !valid {
            return String::from("ER_INVALID_SNAPSHOT");
        }

        if let Some(location) = self.rows.first().and_then(|row| match row {
            ErSnapshotRow::Error(entry) => entry.src_location.as_ref(),
            ErSnapshotRow::Saved { .. } => None,
        }) {
            capacity = capacity.saturating_add(location.file.len() + 32);
        }
        if self.rows.len() > 1 || self.extra.iter().any(|slice| !slice.is_empty()) {
            capacity = capacity.max(REPORT_CAPACITY);
        }

        let mut report = String::with_capacity(capacity);
        let mut buffer = ReportBuffer {
            text: &mut report,
            location_bytes: 0,
        };
        if self.write_rows(&mut buffer).is_err() {
            report.clear();
            report.push_str("ER_FMT_FAILED");
        }
        report
    }

    fn write_to(&self, writer: &mut dyn fmt::Write) -> fmt::Result {
        if self.check_entries(|_| {}) {
            self.write_rows(writer)
        } else {
            writer.write_str("ER_INVALID_SNAPSHOT")
        }
    }

    fn check_entries(&self, mut visit: impl FnMut(&ErSnapshotEntry)) -> bool {
        let Some((ErSnapshotRow::Error(root), rows)) = self.rows.split_first() else {
            return self.rows.iter().all(|row| {
                matches!(
                    row,
                    ErSnapshotRow::Saved {
                        parent: None,
                        depth: 0,
                        ..
                    }
                )
            });
        };
        if root.depth != 0 || root.parent.is_some() {
            return false;
        }
        visit(root);

        let mut parents = Vec::new();
        for row in rows {
            let (depth, parent) = match row {
                ErSnapshotRow::Error(entry) => (entry.depth, entry.parent),
                ErSnapshotRow::Saved { depth, parent, .. } => (*depth, *parent),
            };
            let Some(parent_depth) = depth.checked_sub(1) else {
                return false;
            };
            parents.truncate(parent_depth);
            if parents.len() != parent_depth
                || parent != Some(parents.last().copied().unwrap_or(root.index))
            {
                return false;
            }

            if let ErSnapshotRow::Error(entry) = row {
                visit(entry);
                parents.push(entry.index);
            }
        }
        true
    }

    fn write_rows(&self, writer: &mut (impl fmt::Write + ?Sized)) -> fmt::Result {
        let mut rows = ReportRows::new(writer);
        let rooted = match self.rows.first() {
            Some(ErSnapshotRow::Error(_)) => true,
            Some(ErSnapshotRow::Saved { .. }) | None => false,
        };
        let has_tail = self.extra.iter().any(|slice| !slice.is_empty());
        let mut first = true;
        for row in self.rows {
            match row {
                ErSnapshotRow::Error(entry) => {
                    let mut line = entry.report_entry();
                    if line.depth == 1 && has_tail {
                        line.is_last = false;
                    }
                    rows.entry(line)?;
                }
                ErSnapshotRow::Saved {
                    saved,
                    parent,
                    depth,
                    is_last,
                } => {
                    if parent.is_none() {
                        rows.orphan(saved, first)?;
                        first = false;
                    } else {
                        rows.attachment(*depth, saved, *is_last && !(*depth == 1 && has_tail))?;
                    }
                }
            }
        }
        if rooted {
            rows.attachment_slices(1, self.extra)
        } else {
            for slice in self.extra {
                for saved in *slice {
                    rows.orphan(saved, first)?;
                    first = false;
                }
            }
            Ok(())
        }
    }
}
impl fmt::Display for InternalSnapshotReportRef<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.render_string())
    }
}
