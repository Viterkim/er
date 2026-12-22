use crate::InternalReport;
use crate::render::{REPORT_CAPACITY, report::write_report};
use crate::{ErLevel, ErSaved, ErSrcLocation, ErSub};
use alloc::string::String;
use core::{error::Error, fmt};

/// Everything prints into this one. With a second writer type you get all the printing code in your program twice.
pub(crate) struct ReportBuffer<'a> {
    pub text: &'a mut String,
    pub location_bytes: usize,
}
impl ReportBuffer<'_> {
    #[cold]
    #[inline(never)]
    fn reserve(&mut self, len: usize) {
        self.text.reserve(len.saturating_add(self.location_bytes));
    }
}
impl fmt::Write for ReportBuffer<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        if value.len() > self.text.capacity() - self.text.len() {
            self.reserve(value.len());
        }
        self.text.push_str(value);
        Ok(())
    }

    fn write_char(&mut self, character: char) -> fmt::Result {
        self.text.push(character);
        Ok(())
    }
}

impl InternalReport<'_> {
    #[inline(never)]
    pub fn render_tree(
        top: &(dyn Error + 'static),
        sub: &[ErSub],
        src_location: Option<ErSrcLocation>,
    ) -> String {
        InternalReport {
            top,
            sub,
            extra: &[],
            src_location,
        }
        .render_string()
    }

    pub fn write_to(&self, writer: &mut dyn fmt::Write) -> fmt::Result {
        write_report(
            writer,
            self.top,
            ErLevel::new(self.sub),
            self.extra,
            self.src_location,
        )
    }

    pub fn render_string(&self) -> String {
        render_level(
            self.top,
            ErLevel::new(self.sub),
            self.extra,
            self.src_location,
        )
    }
}

#[inline(never)]
pub(crate) fn render_level(
    top: &(dyn Error + 'static),
    sub: ErLevel<'_>,
    extra: &[&[ErSaved]],
    src_location: Option<ErSrcLocation>,
) -> String {
    let (mut text, location_bytes) = if sub.is_empty() && extra.iter().all(|slice| slice.is_empty())
    {
        (
            String::new(),
            src_location.map_or(16, |loc| loc.file().len() + 40),
        )
    } else {
        let rows = match sub.local {
            [ErSub::Branch(branch)] => 1 + branch.sub.len(),
            sub => sub.len(),
        };
        let capacity = (8 * rows).max(REPORT_CAPACITY).next_power_of_two();
        (String::with_capacity(capacity), 0)
    };
    let mut buffer = ReportBuffer {
        text: &mut text,
        location_bytes,
    };
    if write_report(&mut buffer, top, sub, extra, src_location).is_err() {
        text.clear();
        text.push_str("ER_FMT_FAILED");
    }

    text
}
impl fmt::Display for InternalReport<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.render_string())
    }
}
