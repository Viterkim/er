use crate::{ErPrintedSubs, ErSub, ErSubs, ErSubsSource, ErWalkItem, ErWalkTree};
use alloc::vec::{self, Vec};
use core::{
    error::Error,
    fmt,
    ops::{Deref, DerefMut},
    slice,
};

/// Lets a list go through the walker without an error on top.
#[derive(Debug)]
struct NoTop;
impl fmt::Display for NoTop {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}
impl Error for NoTop {}

impl ErSubs {
    /// For your own `Error::source()` when your Display prints only the top error.
    #[inline]
    pub fn source(&self) -> Option<&(dyn Error + 'static)> {
        if self.is_empty() {
            return None;
        }

        Some(&self.source)
    }

    /// For your own `Error::source()` when your Display already prints the whole report.
    #[inline]
    pub fn printed_source(&self) -> Option<&(dyn Error + 'static)> {
        if self.is_empty() {
            return None;
        }

        Some(&self.source.list)
    }
}
impl Deref for ErSubs {
    type Target = Vec<ErSub>;

    #[inline]
    fn deref(&self) -> &Vec<ErSub> {
        &self.source.list.items
    }
}
impl DerefMut for ErSubs {
    #[inline]
    fn deref_mut(&mut self) -> &mut Vec<ErSub> {
        &mut self.source.list.items
    }
}
impl<'a> IntoIterator for &'a ErSubs {
    type Item = &'a ErSub;
    type IntoIter = slice::Iter<'a, ErSub>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<'a> IntoIterator for &'a mut ErSubs {
    type Item = &'a mut ErSub;
    type IntoIter = slice::IterMut<'a, ErSub>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}
impl IntoIterator for ErSubs {
    type Item = ErSub;
    type IntoIter = vec::IntoIter<ErSub>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.source.list.items.into_iter()
    }
}
impl From<Vec<ErSub>> for ErSubs {
    #[inline]
    fn from(items: Vec<ErSub>) -> Self {
        Self {
            source: ErSubsSource {
                list: ErPrintedSubs { items },
            },
        }
    }
}
impl FromIterator<ErSub> for ErSubs {
    fn from_iter<I: IntoIterator<Item = ErSub>>(items: I) -> Self {
        Vec::from_iter(items).into()
    }
}
impl From<ErSubs> for Vec<ErSub> {
    #[inline]
    fn from(sub: ErSubs) -> Self {
        sub.source.list.items
    }
}

impl ErSubsSource {
    /// The error, if it's the only one in here.
    fn only(&self) -> Option<&(dyn Error + 'static)> {
        let [ErSub::Branch(branch)] = self.list.items.as_slice() else {
            return None;
        };

        let (error, below) = branch.stored_view();
        below.is_empty().then_some(error)
    }
}
// Other people's loggers print every source on the same line, so no reports in here.
impl fmt::Display for ErSubsSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.only() {
            Some(error) => fmt::Display::fmt(error, formatter),
            None => write_line(&self.list.items, formatter),
        }
    }
}
impl fmt::Debug for ErSubsSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErSubsSource {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.only()?
            .source()
            .filter(|below| !below.is::<ErPrintedSubs>())
    }
}

impl fmt::Display for ErPrintedSubs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[errors shown above]")
    }
}
impl fmt::Debug for ErPrintedSubs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}
impl Error for ErPrintedSubs {}

/// `SaveErr: (WriteErr: disk full; ReadPortErr; request [saved])`
fn write_line(items: &[ErSub], formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    // One for each level we're in, true if it has a `(` to close.
    let mut levels = Vec::new();

    for item in ErWalkTree::new(&NoTop, items, None).skip(1) {
        let (depth, is_last) = match &item {
            ErWalkItem::Error(entry) => (entry.depth, entry.is_last),
            ErWalkItem::Saved { depth, is_last, .. } => (*depth, *is_last),
        };

        if depth > levels.len() {
            if depth > 1 {
                formatter.write_str(": ")?;
            }
            if !is_last {
                formatter.write_str("(")?;
            }
            levels.push(!is_last);
        } else {
            for _ in levels.drain(depth..).filter(|several| *several) {
                formatter.write_str(")")?;
            }
            formatter.write_str("; ")?;
        }

        match item {
            ErWalkItem::Error(entry) => {
                fmt::Display::fmt(entry.error, formatter)?;
                if entry.source_truncated {
                    formatter.write_str(" [source cut short]")?;
                }
            }
            ErWalkItem::Saved { saved, .. } => write!(formatter, "{} [saved]", saved.title)?,
        }
    }

    for _ in levels.into_iter().filter(|several| *several) {
        formatter.write_str(")")?;
    }

    Ok(())
}
