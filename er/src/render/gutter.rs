use super::{Gutter, MAX_GUTTER_DEPTH};
use core::fmt;

impl Gutter {
    /// Where a message's own lines start, what's saved below it starts 2 further in.
    #[inline]
    pub fn message_indent(gutter: &str) -> &str {
        &gutter[..gutter.len().saturating_sub(2)]
    }

    #[inline]
    pub fn branch(
        &mut self,
        writer: &mut (impl fmt::Write + ?Sized),
        depth: usize,
        is_last: bool,
    ) -> Result<&str, fmt::Error> {
        let (branch, padded) = match (depth, is_last) {
            (0, _) => return Ok(""),
            (1, true) => ("\n`- ", "     "),
            (1, false) => ("\n|- ", "|    "),
            (2, true) if self.shallow.starts_with('|') => ("\n|  `- ", "|       "),
            (2, false) if self.shallow.starts_with('|') => ("\n|  |- ", "|  |    "),
            (2, true) => ("\n   `- ", "        "),
            (2, false) => ("\n   |- ", "   |    "),
            _ => return self.deep_branch(writer, depth, is_last),
        };
        writer.write_str(branch)?;
        self.shallow = padded;

        Ok(padded)
    }

    #[cold]
    fn deep_branch(
        &mut self,
        writer: &mut (impl fmt::Write + ?Sized),
        depth: usize,
        is_last: bool,
    ) -> Result<&str, fmt::Error> {
        let depth = depth.min(MAX_GUTTER_DEPTH);
        let parent_width = (depth - 1) * 3;
        if depth == 3 {
            self.deep.clear();
            self.deep.reserve(parent_width + 5);
            self.deep.push_str(&self.shallow[..parent_width]);
        } else {
            self.deep.truncate(parent_width);
        }
        let (branch, padded) = if is_last {
            ("`- ", "     ")
        } else {
            ("|- ", "|    ")
        };

        writer.write_char('\n')?;
        writer.write_str(&self.deep)?;
        writer.write_str(branch)?;
        self.deep.push_str(padded);

        Ok(&self.deep)
    }
}
