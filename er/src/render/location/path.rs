use super::RenderedPath;
use core::{fmt, panic::Location};

pub const MIN_CACHE_PATH: usize = "registry/src/-0000000000000000/a/b".len();

#[inline]
pub fn render_path(file: &str) -> RenderedPath<'_> {
    let path = dependency_path(file);
    #[cfg(feature = "small_path_src")]
    let path = small_path(path);
    path
}

pub fn write_location(writer: &mut fmt::Formatter<'_>, location: &Location<'_>) -> fmt::Result {
    match render_path(location.file()) {
        RenderedPath::Plain(path) => writer.write_str(path)?,
        RenderedPath::Git { repo, tail } => write!(writer, "{repo}{tail}")?,
    }

    write!(writer, ":{}:{}", location.line(), location.column())
}

/// Code you didn't write: a crates.io or git dependency in cargo's cache, or std in the toolchain.
#[cfg(feature = "stack_traces")]
pub fn not_yours(file: &str) -> bool {
    let file_slashes = file.replace('\\', "/");
    if file_slashes.contains("/rustlib/src/rust/library/") || file_slashes.starts_with("/rustc/") {
        return true;
    }

    match dependency_path(file) {
        RenderedPath::Plain(path) => path.len() != file.len(),
        RenderedPath::Git { .. } => true,
    }
}

// rustc can remap the cache to a relative path.
fn dependency_path(file: &str) -> RenderedPath<'_> {
    if file.len() < MIN_CACHE_PATH {
        return RenderedPath::Plain(file);
    }

    find_dependency(file).unwrap_or(RenderedPath::Plain(file))
}

/// Looks for `registry/src/index.crates.io-1949cf8c6b5b557f/` or `git/checkouts/repo-1949cf8c6b5b557f/ab12cd3/`.
fn find_dependency(file: &str) -> Option<RenderedPath<'_>> {
    let bytes = file.as_bytes();

    for (dash, _) in file.match_indices('-') {
        let Some((hash, [end, ..])) = bytes[dash + 1..].split_at_checked(16) else {
            return None;
        };
        if !is_sep(*end) || !is_hex(hash) {
            continue;
        }

        let mut dirs = bytes[..dash].rsplit(|&byte| is_sep(byte));
        let name = dirs.next().unwrap_or_default();
        let rest = file.get(dash + 18..)?;
        let sep = rest.bytes().position(is_sep);

        match (dirs.next(), dirs.next(), sep) {
            (Some(b"src"), Some(b"registry"), Some(sep)) if sep > 0 && sep + 1 < rest.len() => {
                return Some(RenderedPath::Plain(rest));
            }
            (Some(b"checkouts"), Some(b"git"), Some(sep))
                if !name.is_empty()
                    && sep + 1 < rest.len()
                    && (7..=40).contains(&sep)
                    && is_hex(&rest.as_bytes()[..sep]) =>
            {
                let repo = file.get(dash - name.len()..dash)?;
                let tail = rest.get(sep..)?;
                let path = &tail.as_bytes()[1..];

                return Some(
                    if path.starts_with(repo.as_bytes())
                        && path.get(repo.len()).is_some_and(|&byte| is_sep(byte))
                    {
                        RenderedPath::Plain(tail.get(1..)?)
                    } else {
                        RenderedPath::Git { repo, tail }
                    },
                );
            }
            _ => {}
        }
    }

    None
}

fn is_sep(byte: u8) -> bool {
    matches!(byte, b'/' | b'\\')
}

#[inline(never)]
fn is_hex(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .fold(true, |valid, byte| valid & byte.is_ascii_hexdigit())
}

#[cfg(feature = "small_path_src")]
fn small_path(path: RenderedPath<'_>) -> RenderedPath<'_> {
    let file = match path {
        RenderedPath::Plain(file) => file,
        RenderedPath::Git { tail, .. } => &tail[1..],
    };
    let mut dirs = file.as_bytes().rsplit(|&byte| is_sep(byte));
    let mut start = file.len() - dirs.next().unwrap_or_default().len();

    while let Some(dir) = dirs.next() {
        start -= dir.len() + 1;
        if dir != b"src" {
            continue;
        }

        let src = &file[start..];
        for parent in dirs {
            start -= parent.len() + 1;
            if parent.is_empty() {
                continue;
            }
            if matches!(parent, [drive, b':'] if drive.is_ascii_alphabetic()) {
                break;
            }
            return RenderedPath::Plain(&file[start..]);
        }

        return match path {
            RenderedPath::Plain(_) => RenderedPath::Plain(src),
            RenderedPath::Git { .. } => path,
        };
    }

    path
}
