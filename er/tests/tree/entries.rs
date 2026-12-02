use er::*;
use std::io::Error as IoError;
use std::marker::PhantomPinned;
use std::{error::Error, fmt};

#[derive(Er)]
pub struct Leaf(pub u8);

#[derive(Debug)]
pub struct Native(pub Leaf);
impl fmt::Display for Native {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("native")
    }
}
impl Error for Native {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

#[test]
pub fn walk() {
    let tree = ErTree::new(
        Native(Leaf(0)),
        [
            ErTree::new(Native(Leaf(1)), [ErTree::from(Leaf(2))]).into_er_branch(),
            ErTree::from(Leaf(3)).into_er_branch(),
        ],
    );
    let report = tree;
    let _: ErFindAll<'_, Leaf> = report.er_find_all();

    let entries: Vec<_> = report
        .er_walk_tree()
        .filter_map(|item| item.as_error())
        .collect();

    use ErEntryKind::{Branch, Root, Source};

    assert_eq!(
        entries
            .iter()
            .map(|e| (e.index, e.kind, e.parent, e.depth, e.is_last))
            .collect::<Vec<_>>(),
        [
            (0, Root, None, 0, true),
            (1, Source, Some(0), 1, false),
            (2, Branch, Some(0), 1, false),
            (3, Source, Some(2), 2, false),
            (4, Branch, Some(2), 2, true),
            (5, Branch, Some(0), 1, true),
        ]
    );

    let branches: Vec<_> = entries
        .iter()
        .filter(|entry| entry.kind == Branch)
        .map(|entry| entry.error.to_string())
        .collect();
    assert_eq!(branches, ["native", "Leaf(2)", "Leaf(3)"]);
}

#[test]
pub fn clone() {
    let tree = ErTree::new(Native(Leaf(0)), [Native(Leaf(1)), Native(Leaf(2))]);

    let mut walk = tree.er_walk_tree();
    walk.next();
    assert_eq!(
        walk.clone()
            .filter_map(|item| item.as_error().map(|entry| entry.index))
            .collect::<Vec<_>>(),
        walk.filter_map(|item| item.as_error().map(|entry| entry.index))
            .collect::<Vec<_>>()
    );

    let mut sources = ErSources::new(Some(&tree.top));
    sources.next();
    assert_eq!(sources.clone().count(), sources.count());
}

#[test]
pub fn hidden_payloads() {
    let tree = ErTree::from(IoError::other(Leaf(7)));
    assert!(tree.er_find::<Leaf>().is_none());

    let tree = ErTree::from(Box::new(Leaf(8)));
    assert!(tree.er_find::<Leaf>().is_none());
}

#[test]
pub fn lazy_matches() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Debug)]
    pub struct SharedSource {
        pub calls: Arc<AtomicUsize>,
    }
    impl fmt::Display for SharedSource {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("shared source")
        }
    }
    impl Error for SharedSource {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            static SOURCE: Leaf = Leaf(7);
            self.calls.fetch_add(1, Ordering::Relaxed);
            Some(&SOURCE)
        }
    }

    let calls = Arc::new(AtomicUsize::new(0));
    let tree = ErTree::new(
        SharedSource {
            calls: calls.clone(),
        },
        [SharedSource {
            calls: calls.clone(),
        }],
    );

    assert!(tree.er_find_all::<SharedSource>().next().is_some());
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    let mut matches = tree.er_find_all::<Leaf>();
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    matches.next().unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);

    #[derive(Er)]
    struct Outer(#[er(source)] SharedSource);

    let tree = er_new!(Outer(SharedSource {
        calls: calls.clone(),
    }));
    assert!(tree.er_find::<SharedSource>().is_some());
    assert!(tree.er_find_all::<SharedSource>().next().is_some());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
pub fn nested_matches() {
    let tree = ErTree::new(
        Leaf(0),
        [
            ErTree::new(
                Leaf(1),
                [ErTree::new(Leaf(2), [Leaf(3)]), ErTree::from(Leaf(4))],
            ),
            ErTree::from(Leaf(5)),
        ],
    );
    let matches = tree
        .er_find_all::<Leaf>()
        .map(|leaf| leaf.0)
        .collect::<Vec<_>>();

    assert_eq!(matches, [0, 1, 2, 3, 4, 5]);
}

#[derive(Debug)]
pub struct Pinned(pub PhantomPinned);
impl fmt::Display for Pinned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("pinned")
    }
}
impl Error for Pinned {}

#[test]
pub fn find_all_is_unpin() {
    pub fn needs_unpin(_: impl Unpin) {}

    let tree = ErTree::from(Pinned(PhantomPinned));
    needs_unpin(tree.er_find_all::<Pinned>());
}

#[test]
pub fn src_locations() {
    let line = line!() + 1;
    let direct = ErTree::from(Leaf(0));
    let src = direct.src_location;

    assert_eq!(
        src.map(|src| (src.file(), src.line())),
        cfg!(feature = "src_locations").then_some((file!(), line))
    );

    let first_item = line!() + 4;
    let tree: ErTree<Leaf> = er_all!(
        |_| 2,
        [
            Leaf(1),
            "bad".parse::<u16>().unwrap_err(),
            "bad".parse::<bool>(),
            direct,
        ]
    )
    .unwrap_err();

    let expected_lines = [first_item, first_item + 1, first_item + 2];
    for (branch, expected_line) in tree
        .er_sub()
        .filter_map(ErSub::as_branch)
        .take(3)
        .zip(expected_lines)
    {
        assert_eq!(
            branch.src_location.map(|loc| (loc.file(), loc.line())),
            cfg!(feature = "src_locations").then_some((file!(), expected_line))
        );
    }
    assert_eq!(
        tree.er_sub()
            .filter_map(ErSub::as_branch)
            .nth(3)
            .unwrap()
            .src_location,
        src
    );

    let add_line = line!() + 1;
    let tree = er_add!(tree, [Leaf(6), "bad".parse::<u16>()]);

    for branch in tree.er_sub().filter_map(ErSub::as_branch).skip(4) {
        assert_eq!(
            branch.src_location.map(|loc| (loc.file(), loc.line())),
            cfg!(feature = "src_locations").then_some((file!(), add_line))
        );
    }

    assert_eq!(ErBranch::new(Leaf(9)).src_location, None);

    let missing: Option<()> = None;
    let line = line!() + 1;
    let tree = missing.er::<Leaf>(|_| 3).unwrap_err();

    assert_eq!(
        tree.src_location.map(|src| src.line()),
        cfg!(feature = "src_locations").then_some(line)
    );

    let boxed: Box<dyn Error + Send + Sync> = Box::new(Leaf(7));
    let result: Result<(), ErBoxError> = Err(boxed);
    let line = line!() + 1;
    let tree = result.er::<Leaf>(|_| 8).unwrap_err();

    assert_eq!(
        tree.src_location.map(|src| src.line()),
        cfg!(feature = "src_locations").then_some(line)
    );
    assert_eq!(
        tree.er_sub()
            .filter_map(ErSub::as_branch)
            .next()
            .unwrap()
            .src_location
            .map(|src| src.line()),
        cfg!(feature = "src_locations").then_some(line)
    );
}
