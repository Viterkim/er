pub use super::ReportEntry;

use super::location::Locations;
use super::{Gutter, LineWriter};
use crate::impls::walk::{prints_report, same_error};
use crate::walk::ErEvents;
use crate::{ErLevel, ErSaved, ErSrcLocation, ErWalkItem};
use core::{error::Error, fmt};
use fmt::Write as _;

pub fn write_entry<W: fmt::Write + ?Sized>(
    entry: ReportEntry<'_>,
    writer: &mut LineWriter<'_, '_, W>,
) -> fmt::Result {
    write_entry_cached(entry, writer, &mut Locations::default())
}

fn write_entry_cached<'a, W: fmt::Write + ?Sized, M: Message + ?Sized>(
    entry: ReportEntry<'a, M>,
    writer: &mut LineWriter<'_, '_, W>,
    locations: &mut Locations<'a>,
) -> fmt::Result {
    entry.message.write_message(writer)?;

    if let Some((file, line, column)) = entry.src_location {
        locations.write(writer, file, line, column)?;
    }

    if entry.source_truncated {
        writer.forget_pending_break();
        writer.inner.write_str(" [source cut short]")?;
    }

    Ok(())
}

pub trait Message {
    fn write_message<W: fmt::Write + ?Sized>(
        &self,
        writer: &mut LineWriter<'_, '_, W>,
    ) -> fmt::Result;
}
impl Message for str {
    fn write_message<W: fmt::Write + ?Sized>(
        &self,
        writer: &mut LineWriter<'_, '_, W>,
    ) -> fmt::Result {
        writer.write_str(self)
    }
}
impl Message for dyn fmt::Display + '_ {
    fn write_message<W: fmt::Write + ?Sized>(
        &self,
        writer: &mut LineWriter<'_, '_, W>,
    ) -> fmt::Result {
        let formatted = write!(writer, "{self}");
        // Display can swallow a write error and return Ok.
        if writer.failed {
            return Err(fmt::Error);
        }

        if formatted.is_err() {
            writer.write_str("ER_FMT_FAILED")?;
        }

        Ok(())
    }
}

#[inline(never)]
pub(crate) fn write_report<W: fmt::Write + ?Sized>(
    writer: &mut W,
    error: &(dyn Error + 'static),
    sub: ErLevel<'_>,
    extra: &[&[ErSaved]],
    src_location: Option<ErSrcLocation>,
) -> fmt::Result {
    let tail = extra.iter().any(|slice| !slice.is_empty());
    let mut events = if sub.is_empty() && !tail {
        let mut source_truncated = false;
        let mut next_source = None;
        let mut src_location = src_location;
        if let Some(source) = error.source() {
            if prints_report(source) {
                src_location = None;
            } else if same_error(source, error) {
                source_truncated = true;
            } else {
                next_source = Some(source);
            }
        }
        let entry = ReportEntry {
            message: error as &dyn fmt::Display,
            index: 0,
            depth: 0,
            is_last: true,
            source_truncated,
            src_location: src_location.map(|loc| (loc.file(), loc.line(), loc.column())),
        };
        write_entry(entry, &mut LineWriter::indent(writer, ""))?;
        let Some(source) = next_source else {
            return Ok(());
        };

        let mut events = ErEvents::new(source, &[], None);
        if let Some(next) = &mut events.next_error {
            next.checkpoint = error;
            next.parent = Some(0);
            next.depth = 1;
            next.sources_left -= 1;
        }
        events.next_index = 1;
        events
    } else {
        ErEvents::from_level(error, sub, src_location)
    };
    let mut rows = ReportRows::new(writer);
    while let Some(event) = events.next_report_row() {
        match event {
            ErWalkItem::Error(mut entry) => {
                if tail && entry.depth == 1 {
                    entry.is_last = false;
                }
                rows.entry(entry.into())?;
            }
            ErWalkItem::Saved {
                saved,
                depth,
                is_last,
                ..
            } => {
                rows.attachment(depth, saved, is_last && !(tail && depth == 1))?;
            }
        }
    }

    rows.attachment_slices(1, extra)
}

pub fn valid_depth(previous: Option<usize>, depth: usize) -> bool {
    match previous {
        None => depth == 0,
        Some(previous) => depth > 0 && depth <= previous.saturating_add(1),
    }
}

pub fn write_entries<'a, W: fmt::Write + ?Sized>(
    writer: &mut W,
    entries: impl IntoIterator<Item = impl Into<ReportEntry<'a>>>,
) -> fmt::Result {
    let mut rows = ReportRows::new(writer);
    let mut previous_depth = None;
    for entry in entries {
        let entry = entry.into();
        if !valid_depth(previous_depth, entry.depth) {
            return Err(fmt::Error);
        }
        previous_depth = Some(entry.depth);

        rows.entry(entry)?;
    }

    Ok(())
}

pub struct ReportRows<'a, W: ?Sized> {
    writer: &'a mut W,
    gutter: Gutter,
    locations: Locations<'a>,
}
impl<'a, W: fmt::Write + ?Sized> ReportRows<'a, W> {
    pub fn new(writer: &'a mut W) -> Self {
        Self {
            writer,
            gutter: Gutter::default(),
            locations: Locations::default(),
        }
    }

    #[inline]
    pub fn entry<M: Message + ?Sized>(&mut self, mut entry: ReportEntry<'a, M>) -> fmt::Result {
        self.locations.hide_repeated(&mut entry);

        let gutter = self
            .gutter
            .branch(self.writer, entry.depth, entry.is_last)?;
        let mut line = LineWriter::indent(self.writer, Gutter::message_indent(gutter));
        write_entry_cached(entry, &mut line, &mut self.locations)
    }

    pub fn orphan(&mut self, saved: &ErSaved, first: bool) -> fmt::Result {
        if first {
            write!(self.writer, "{saved}")
        } else {
            write!(self.writer, "\n\n{saved}")
        }
    }

    pub fn attachment(&mut self, depth: usize, saved: &ErSaved, is_last: bool) -> fmt::Result {
        let gutter = self.gutter.branch(self.writer, depth, is_last)?;
        let mut line = LineWriter::indent(self.writer, Gutter::message_indent(gutter));
        line.write_str(&saved.title)?;
        line.forget_pending_break();
        line.write_str(" [saved]")?;

        let mut body = LineWriter::indent(self.writer, gutter);
        body.write_char('\n')?;
        write!(body, "{}", saved.kind)
    }

    pub fn attachment_slices(&mut self, depth: usize, slices: &[&[ErSaved]]) -> fmt::Result {
        let total: usize = slices.iter().map(|slice| slice.len()).sum();
        let mut seen = 0;
        for slice in slices {
            for saved in *slice {
                seen += 1;
                self.attachment(depth, saved, seen == total)?;
            }
        }
        Ok(())
    }
}
