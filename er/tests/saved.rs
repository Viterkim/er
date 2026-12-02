#[cfg(all(feature = "stack_traces", feature = "macros"))]
#[test]
pub fn traces_only_on_err() {
    use er::*;
    use std::{backtrace::Backtrace, fmt};

    #[derive(Er)]
    struct Top;

    let ok: ErResult<(), Top> = Ok::<(), fmt::Error>(())
        .er(())
        .er_save("trace", || -> Backtrace { panic!() });
    assert!(ok.is_ok());

    let tree: ErTree<Top> = Err::<(), _>(fmt::Error)
        .er(())
        .er_save("trace", Backtrace::force_capture)
        .unwrap_err();
    assert!(matches!(
        tree.er_sub().find_map(ErSub::as_saved).unwrap().kind,
        ErSavedKind::StackTrace(_)
    ));
}

#[cfg(feature = "stack_traces")]
#[test]
pub fn snapshot_report() {
    use er::ErTree;
    use std::{backtrace::Backtrace, fmt};

    let mut tree = ErTree::from(fmt::Error).er_save("trace", Backtrace::force_capture());
    let repeated = tree.er_sub().find_map(er::ErSub::as_saved).unwrap().clone();
    tree.sub.push(er::ErSub::Saved(Box::new(repeated)));
    let tree = tree
        .er_save("trace", Backtrace::disabled())
        .er_save("trace", Backtrace::disabled());
    let snapshot = tree.er_snapshot();

    assert_eq!(snapshot.er_report(), tree.er_report());
}

#[cfg(feature = "stack_traces")]
#[test]
fn owned_and_borrowed_snapshot_trace() {
    use er::*;
    use std::{backtrace::Backtrace, fmt, sync::Arc};

    let snapshot = ErTree::from(fmt::Error).er_snapshot();
    let trace = Arc::new(Backtrace::disabled());
    let borrowed = Err::<(), _>(&snapshot)
        .er_save("trace", Arc::clone(&trace))
        .er_snapshot();
    let owned = Err::<(), _>(snapshot).er_save("trace", trace).er_snapshot();

    assert_eq!(owned, borrowed);
    let saved = owned
        .unwrap_err()
        .rows
        .into_iter()
        .find_map(|row| match row {
            ErSnapshotRow::Saved { saved, .. } => Some(saved),
            ErSnapshotRow::Error(_) => None,
        })
        .unwrap();
    assert!(matches!(saved.kind, ErSavedKind::Text(_)));
}

#[cfg(all(feature = "stack_traces", feature = "macros"))]
#[test]
fn save_trace_fields() {
    use er::*;
    use std::{backtrace::Backtrace, sync::Arc};

    #[derive(Er)]
    struct AppErr {
        trace: Arc<Backtrace>,
        earlier: Option<Arc<Backtrace>>,
    }

    let trace = Arc::new(Backtrace::disabled());
    let result = Err::<(), _>(AppErr {
        trace: Arc::clone(&trace),
        earlier: Some(trace),
    });
    let tree = result
        .er_save_with("trace", |e| &e.trace)
        .er_save_with("earlier", |e| &e.top.earlier)
        .unwrap_err();

    assert_eq!(
        tree.er_walk_tree()
            .filter_map(|item| item.as_saved())
            .count(),
        2
    );
}

#[cfg(feature = "macros")]
#[test]
pub fn travels_up() {
    use er::*;
    use std::fmt;

    #[derive(Er)]
    struct Top;

    let first = er_new!(fmt::Error).er_save("first", "report");
    let second = Err::<(), _>(fmt::Error).er_save("second", "report");
    let tree: ErTree<Top> = er_all!(|_| (), [first, second])
        .er_save("third", "report")
        .unwrap_err();

    let titles: Vec<_> = tree
        .er_walk_tree()
        .filter_map(|item| item.as_saved())
        .map(|saved| saved.title.as_str())
        .collect();
    assert_eq!(titles, ["first", "second", "third"]);
}

#[cfg(feature = "macros")]
#[test]
pub fn branch_report() {
    use er::*;

    #[derive(Er)]
    struct ImportErr;
    #[derive(Er)]
    struct ParseErr;

    let branch = ImportErr.er_add(ParseErr).er_save("input", "data");
    let expected = "|- ParseErr\n`- input [saved]\n     data";
    let report = branch.er_report();
    assert_eq!(report.split_once('\n').unwrap().1, expected);
    assert_eq!(branch.er_snapshot().er_report(), report);

    let line = line!() + 1;
    let tree = ErTree::from(ImportErr)
        .er_save("input", "data")
        .er_add(ParseErr);
    assert_eq!(
        tree.src_location.map(|loc| loc.line()),
        cfg!(feature = "src_locations").then_some(line)
    );
    let parse_line = tree
        .er_sub()
        .filter_map(ErSub::as_branch)
        .next()
        .unwrap()
        .src_location
        .map_or_else(String::new, |loc| format!(" @ {loc}"));
    assert_eq!(
        tree.er_report().split_once('\n').unwrap().1,
        format!("|- input [saved]\n|    data\n`- ParseErr{parse_line}")
    );

    let result = Err::<(), _>(tree);
    let with_saves = format!(
        "|- input [saved]\n|    data\n|- ParseErr{parse_line}\n`- device [saved]\n     disk full"
    );
    let borrowed = result.as_ref().er_save("device", "disk full");
    assert_eq!(
        borrowed
            .er_report()
            .unwrap_err()
            .split_once('\n')
            .unwrap()
            .1,
        with_saves
    );

    let report = result
        .er_save("device", "disk full")
        .er_report()
        .unwrap_err();
    let (_, children) = report.split_once('\n').unwrap();
    assert_eq!(children, with_saves);

    let result: ErResult<(), ImportErr> = Err(ImportErr).er_save("input", "data");
    let borrowed = result.as_ref().er_report().unwrap_err();
    assert_eq!(result.er_split().unwrap_err().1, borrowed);
}

#[cfg(all(feature = "macros", target_has_atomic = "ptr"))]
#[test]
pub fn retained() {
    use er::*;
    use std::fmt::Error;

    let shared = er_new!(Error).er_save("first", "report").er_share();
    let annotated = Err::<(), _>(&shared).er_save("local", "note");
    let outer = er_new!(Error, [annotated, &shared]).er_save("second", "extra");

    let report = outer.er_report();
    assert_eq!(report.matches("first [saved]").count(), 2);
    let titles: Vec<_> = outer
        .er_walk_tree()
        .filter_map(|item| item.as_saved())
        .map(|saved| saved.title.as_str())
        .collect();
    assert_eq!(titles, ["first", "local", "first", "second"]);
    assert_eq!(
        outer
            .er_snapshot()
            .rows
            .iter()
            .filter_map(ErSnapshotRow::as_saved)
            .count(),
        4
    );
}

#[test]
pub fn attachments_follow_their_errors() {
    use er::*;
    use std::fmt::Error;

    let first = ErTree::from(Error).er_save("request", "sent");
    let second = ErTree::from(Error)
        .er_save("request", "sent")
        .er_save("retry", "receiving");
    let tree = ErTree::new(Error, [first, second]);
    let report = tree.er_report();
    let attachments: Vec<_> = report
        .lines()
        .filter(|line| line.ends_with(" [saved]"))
        .collect();

    assert_eq!(
        attachments,
        [
            "|  `- request [saved]",
            "   |- request [saved]",
            "   `- retry [saved]"
        ]
    );
    let snapshot = tree.er_snapshot();
    assert_eq!(
        snapshot
            .rows
            .iter()
            .filter(|row| matches!(
                row,
                ErSnapshotRow::Saved {
                    parent: Some(2),
                    ..
                }
            ))
            .count(),
        2
    );
    assert_eq!(snapshot.er_report(), report);
}

#[test]
fn saved_snapshots_keep_their_rows() {
    use er::*;
    use std::fmt::Error;

    let storage = ErTree::from(Error)
        .er_save("device", "disk full")
        .er_snapshot();
    let worker = ErTree::from(Error)
        .er_save("storage", storage)
        .er_snapshot();
    let app = ErTree::from(Error).er_save("worker", worker).er_snapshot();

    let ErSavedKind::Snapshot(worker) = &app
        .rows
        .iter()
        .find_map(ErSnapshotRow::as_saved)
        .unwrap()
        .kind
    else {
        panic!()
    };
    let ErSavedKind::Snapshot(storage) = &worker
        .rows
        .iter()
        .find_map(ErSnapshotRow::as_saved)
        .unwrap()
        .kind
    else {
        panic!()
    };
    assert_eq!(
        storage
            .rows
            .iter()
            .find_map(ErSnapshotRow::as_saved)
            .unwrap()
            .title,
        "device"
    );
}

#[test]
fn append_to_snapshot() {
    use er::*;
    use std::fmt::Error;

    let child = ErTree::from(Error).er_save("child", "report");
    let snapshot = ErTree::new(Error, [child])
        .er_save("first", "a")
        .er_save("second", "b")
        .er_snapshot();

    let result = Err::<(), _>(snapshot).er_save("third", "c");
    let report = result.as_ref().er_report().unwrap_err();
    assert_eq!(result.er_snapshot().unwrap_err().er_report(), report);
}

#[test]
pub fn nested_attachment_body() {
    use er::*;
    use std::fmt::Error;

    let tree = ErTree::from(Error).er_save(
        "previous",
        "previous\r\n`- inner [saved]\r\n     data\r\n\r\n     after\r\n",
    );

    assert!(tree.er_report().ends_with(
        "`- previous [saved]\n     previous\n     `- inner [saved]\n          data\n\n          after"
    ));
}

#[test]
fn moved_branches_keep_their_attachments() {
    use er::*;
    use std::{fmt, io};

    let first = ErTree::from(io::Error::other("first")).er_save("request", "sent");
    let second = ErTree::from(io::Error::other("second")).er_save("request", "received");
    let mut tree = ErTree::new(fmt::Error, [first, second]);

    tree.sub.swap(0, 1);
    let swapped = tree.er_report();
    let rows: Vec<_> = swapped.lines().collect();
    assert!(rows[1].contains("second"));
    assert_eq!(rows[3], "|       received");
    assert!(rows[4].contains("first"));
    assert_eq!(rows[6], "        sent");

    drop(tree.sub.remove(0));
    let remaining = tree.er_report();
    assert!(remaining.ends_with("   `- request [saved]\n        sent"));
    assert!(!remaining.contains("received"));
}

#[test]
pub fn saved_tree_result() {
    use er::*;
    use std::fmt;

    let child = ErTree::from(fmt::Error).er_save("retry", "could not retry");
    let tree = ErTree::new(fmt::Error, [child]).er_save("request", "sent");
    let result = Err::<(), _>(tree).er_save("response", "received");
    let borrowed = result.as_ref().er_report().unwrap_err();
    let snapshot = result.as_ref().er_snapshot().unwrap_err();

    assert_eq!(snapshot.er_report(), borrowed);
    assert_eq!(borrowed, result.er_report().unwrap_err());
}

#[test]
pub fn saved_snapshot_result() {
    use er::*;
    use std::fmt;

    let snapshot = ErTree::from(fmt::Error).er_snapshot();
    let result = Err::<(), _>(snapshot).er_save("request", "sent");
    assert!(result.er_report().unwrap_err().ends_with("sent"));
}

#[test]
pub fn borrowed_box_and_pair_saves() {
    use er::*;
    use std::fmt;

    let boxed = Err::<(), _>(Box::new(ErTree::from(fmt::Error)));
    let annotated = boxed.as_ref().er_save("request", "GET /config");
    assert!(annotated.er_report().unwrap_err().contains("GET /config"));

    let pair = Err::<(), _>((fmt::Error, String::from("remote report")));
    let annotated = pair.as_ref().er_save("request", "GET /config");
    let report = annotated.er_report().unwrap_err();
    assert!(report.contains("remote report") && report.contains("GET /config"));
}

#[cfg(target_has_atomic = "ptr")]
#[test]
pub fn consuming_snapshot_moves_owned_note() {
    use er::*;
    use std::fmt;

    let body = "x".repeat(256);
    let ptr = body.as_ptr();
    let shared = ErTree::from(fmt::Error).er_share();
    let snapshot = Err::<(), _>(shared)
        .er_save("body", body)
        .er_snapshot()
        .unwrap_err();
    let ErSavedKind::Text(text) = &snapshot
        .rows
        .iter()
        .find_map(ErSnapshotRow::as_saved)
        .unwrap()
        .kind
    else {
        panic!()
    };
    assert_eq!(text.as_ptr(), ptr);
}

#[test]
pub fn test_failure_preserves_wrapper_on_save() {
    use er::*;

    let result: ErTest = Err::<(), _>(std::fmt::Error)
        .er_test()
        .er_save("note", "kept");
    assert!(result.unwrap_err().er_report().contains("kept"));
}

#[test]
fn main_failure_keeps_saved_report() {
    use er::*;

    fn run() -> ErMain {
        Err(ErMainError.into())
    }

    let result: ErMain = run().er_save("phase", "startup");
    assert!(result.unwrap_err().tree.er_report().contains("startup"));
}
