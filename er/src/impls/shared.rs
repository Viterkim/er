use crate::ErShared;
#[cfg(er_unsync)]
use alloc::rc::Rc as Shared;
#[cfg(not(er_unsync))]
use alloc::sync::Arc as Shared;
use alloc::{string::String, vec::Vec};
use core::{
    borrow::Borrow,
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    ops::Deref,
};
#[cfg(feature = "std")]
use std::path::{Path, PathBuf};

impl<T> ErShared<T> {
    /// Share the value without copying it.
    pub fn new(value: T) -> Self {
        Self {
            value: Shared::new(value),
        }
    }
}
impl<T: ?Sized> ErShared<T> {
    /// Whether both handles point to the same allocation.
    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        Shared::ptr_eq(&this.value, &other.value)
    }
}
impl<T> From<T> for ErShared<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}
impl<T: Clone> From<&T> for ErShared<T> {
    fn from(value: &T) -> Self {
        Self::new(value.clone())
    }
}
// `AsRef<Path>` would collide with `From<&T>` on `&PathBuf`.
impl From<&str> for ErShared<String> {
    fn from(value: &str) -> Self {
        Self::new(value.into())
    }
}
impl<T: Clone> From<&[T]> for ErShared<Vec<T>> {
    fn from(value: &[T]) -> Self {
        Self::new(value.into())
    }
}
#[cfg(feature = "std")]
impl From<&Path> for ErShared<PathBuf> {
    fn from(value: &Path) -> Self {
        Self::new(value.to_path_buf())
    }
}
#[cfg(feature = "std")]
impl From<&str> for ErShared<PathBuf> {
    fn from(value: &str) -> Self {
        Self::new(value.into())
    }
}
impl From<&str> for ErShared<str> {
    fn from(value: &str) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
impl From<&String> for ErShared<str> {
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}
impl From<String> for ErShared<str> {
    fn from(value: String) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
impl<T: Clone> From<&[T]> for ErShared<[T]> {
    fn from(value: &[T]) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
impl<T: Clone> From<&Vec<T>> for ErShared<[T]> {
    fn from(value: &Vec<T>) -> Self {
        Self::from(value.as_slice())
    }
}
impl<T: Clone, const N: usize> From<&[T; N]> for ErShared<[T]> {
    fn from(value: &[T; N]) -> Self {
        Self::from(value.as_slice())
    }
}
impl<T> From<Vec<T>> for ErShared<[T]> {
    fn from(value: Vec<T>) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
#[cfg(feature = "std")]
impl From<&Path> for ErShared<Path> {
    fn from(value: &Path) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
#[cfg(feature = "std")]
impl From<&PathBuf> for ErShared<Path> {
    fn from(value: &PathBuf) -> Self {
        Self::from(value.as_path())
    }
}
#[cfg(feature = "std")]
impl From<PathBuf> for ErShared<Path> {
    fn from(value: PathBuf) -> Self {
        Self {
            value: Shared::from(value),
        }
    }
}
#[cfg(feature = "std")]
impl From<&str> for ErShared<Path> {
    fn from(value: &str) -> Self {
        Self::from(Path::new(value))
    }
}
impl<T: ?Sized> From<Shared<T>> for ErShared<T> {
    fn from(value: Shared<T>) -> Self {
        Self { value }
    }
}
impl<T: ?Sized> From<&Shared<T>> for ErShared<T> {
    fn from(value: &Shared<T>) -> Self {
        Self::from(Shared::clone(value))
    }
}
impl<T: ?Sized> From<&Self> for ErShared<T> {
    fn from(value: &Self) -> Self {
        value.clone()
    }
}
impl<T: ?Sized> Clone for ErShared<T> {
    fn clone(&self) -> Self {
        Self {
            value: Shared::clone(&self.value),
        }
    }
}
impl<T: ?Sized> Deref for ErShared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T: ?Sized> AsRef<T> for ErShared<T> {
    fn as_ref(&self) -> &T {
        self
    }
}
impl<T: ?Sized> Borrow<T> for ErShared<T> {
    fn borrow(&self) -> &T {
        self
    }
}
impl<T: PartialEq + ?Sized> PartialEq for ErShared<T> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}
impl<T: Eq + ?Sized> Eq for ErShared<T> {}
impl<T: PartialOrd + ?Sized> PartialOrd for ErShared<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        (**self).partial_cmp(&**other)
    }
}
impl<T: Ord + ?Sized> Ord for ErShared<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        (**self).cmp(&**other)
    }
}
impl<T: Hash + ?Sized> Hash for ErShared<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}
impl<T: Default> Default for ErShared<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}
impl Default for ErShared<str> {
    fn default() -> Self {
        Self {
            value: Shared::default(),
        }
    }
}
impl<T> Default for ErShared<[T]> {
    fn default() -> Self {
        Self {
            value: Shared::default(),
        }
    }
}
#[cfg(feature = "std")]
impl Default for ErShared<Path> {
    fn default() -> Self {
        Self::from(Path::new(""))
    }
}
impl<T: fmt::Debug + ?Sized> fmt::Debug for ErShared<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}
impl<T: fmt::Display + ?Sized> fmt::Display for ErShared<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, formatter)
    }
}
