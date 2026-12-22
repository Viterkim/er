use er::*;
use std::{cell::Cell, error::Error, fmt};

#[derive(Debug)]
pub struct WriteChunks {
    pub parts: &'static [&'static str],
    pub calls: Cell<usize>,
}
impl fmt::Display for WriteChunks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.calls.set(self.calls.get() + 1);

        for part in self.parts {
            f.write_str(part)?;
        }

        Ok(())
    }
}
impl Error for WriteChunks {}

#[derive(Debug)]
pub struct IgnoresWriter;
impl fmt::Display for IgnoresWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f.write_str("first\nsecond\n");
        let _ = f.write_str("third\npartial");

        Ok(())
    }
}
impl Error for IgnoresWriter {}

#[test]
pub fn chunks() {
    let report = ErTree::from(WriteChunks {
        parts: &["first\nsec", "ond\n", "third"],
        calls: Cell::new(0),
    });
    let expected = report.er_report();

    report.top.calls.set(0);
    let mut lines = Vec::new();
    report.for_each_line(|l| lines.push(l.to_owned()));

    assert_eq!(lines, expected.lines().collect::<Vec<_>>());
    assert_eq!(report.top.calls.get(), 1);
}

#[derive(Debug)]
pub struct Broken;
impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("done\npartial")?;
        Err(fmt::Error)
    }
}
impl Error for Broken {}

#[test]
pub fn format_failure() {
    let mut lines = Vec::new();
    ErTree::from(Broken).for_each_line(|l| lines.push(l.to_owned()));

    assert!(lines[1].starts_with("partialER_FMT_FAILED"));
}
