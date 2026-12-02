use super::Message;
use er::*;

#[test]
pub fn same_as_live() {
    for message in [
        "85",
        "first\nsecond\n",
        "first\r\n\nsecond",
        "",
        "\n",
        "fake `- branch @ file:85",
    ] {
        let sub = ErTree::new(Message::new(message), [Message::new("last")]);
        let sibling = ErTree::from(Message::new("sibling"));
        let tree = ErTree::new(Message::new(message), [sub, sibling]);
        let snapshot = tree.er_snapshot();
        let mut renumbered = snapshot.clone();
        for row in &mut renumbered.rows {
            let ErSnapshotRow::Error(entry) = row else {
                continue;
            };
            entry.index += 85;
            entry.parent = entry.parent.map(|parent| parent + 85);
        }

        let report = snapshot.er_report();
        assert_eq!(report, tree.er_report());
        assert_eq!(renumbered.er_report(), report);
    }
}

#[test]
pub fn results() {
    let snapshot = ErTree::new(Message::new("top\nline"), [Message::new("sub")]).er_snapshot();
    let expected = snapshot.er_report();

    assert_eq!(Err::<(), _>(&snapshot).er_report().unwrap_err(), expected);
    assert_eq!(Err::<(), _>(snapshot).er_report().unwrap_err(), expected);
}

#[test]
pub fn top() {
    let snapshot = ErTree::new(Message::new("top"), [Message::new("sub")]).er_snapshot();

    assert_eq!(snapshot.top(), "top");
}

#[test]
pub fn unwrap_messages() {
    fn panic_message(panic: Box<dyn std::any::Any + Send>) -> String {
        *panic.downcast::<String>().unwrap()
    }

    let snapshot = ErTree::new(Message::new("top\nline"), [Message::new("sub")]).er_snapshot();
    let expected = snapshot.er_report();
    let panic =
        std::panic::catch_unwind(|| Err::<(), _>(snapshot).er_expect("saved failure")).unwrap_err();
    let message = panic_message(panic);

    assert!(message.contains("saved failure"));
    assert!(message.contains(&expected));
}

#[test]
pub fn lines() {
    let snapshot = ErTree::new(Message::new("top"), [Message::new("sub")]).er_snapshot();
    let mut lines = Vec::new();
    assert!(
        snapshot
            .for_each_line(|l| lines.push(l.to_string()))
            .is_ok()
    );
    assert_eq!(lines.join("\n"), snapshot.er_report());

    let failure = String::from("stop");
    let mut calls = 0;
    let result = snapshot.try_for_each_line(|_| {
        calls += 1;
        Err(&failure)
    });
    assert_eq!(result, Err(ErLineError::Callback(&failure)));
    assert_eq!(calls, 1);
}

#[test]
pub fn invalid_depth() {
    let mut snapshot = ErTree::new(Message::new("top"), [Message::new("sub")]).er_snapshot();

    for depth in [0, usize::MAX] {
        let ErSnapshotRow::Error(entry) = &mut snapshot.rows[1] else {
            panic!()
        };
        entry.depth = depth;
        assert_eq!(snapshot.er_report(), "ER_INVALID_SNAPSHOT");
        let mut output = String::new();
        assert_eq!(
            er::er_internal::render::report::write_entries(
                &mut output,
                snapshot.rows.iter().filter_map(ErSnapshotRow::as_error),
            ),
            Err(std::fmt::Error)
        );
    }
}

#[test]
pub fn removed_parent() {
    let first = ErTree::from(Message::new("first"));
    let second = ErTree::from(Message::new("second")).er_save("note", "second's note");
    let mut snapshot = ErTree::new(Message::new("root"), [first, second]).er_snapshot();

    snapshot.rows.remove(2);
    assert_eq!(snapshot.er_report(), "ER_INVALID_SNAPSHOT");
}

#[test]
pub fn saved_rows_have_no_children() {
    let mut snapshot = ErTree::from(Message::new("root"))
        .er_save("note", "body")
        .er_snapshot();
    let children = ErTree::from(Message::new("root"))
        .er_add(Message::new("child"))
        .er_save("child", "body")
        .er_snapshot();

    for mut child in children.rows.into_iter().skip(1) {
        match &mut child {
            ErSnapshotRow::Error(entry) => entry.depth = 2,
            ErSnapshotRow::Saved { depth, .. } => *depth = 2,
        }
        snapshot.rows.push(child);
        assert_eq!(snapshot.er_report(), "ER_INVALID_SNAPSHOT");
        snapshot.rows.pop();
    }
}

#[test]
pub fn deep_locations() {
    let grandchild = ErTree::new(Message::new("unlocated"), [Message::new("grandchild")]);
    let first = ErTree::new(Message::new("first"), [Message::new("same")]);
    let second = ErTree::new(Message::new("second"), [grandchild]);
    let parent =
        ErTree::new(Message::new("unlocated"), [first, second]).er(|| Message::new("unlocated"));
    let mut snapshot = ErTree::new(Message::new("unlocated"), [parent]).er_snapshot();

    for row in &mut snapshot.rows {
        let ErSnapshotRow::Error(entry) = row else {
            continue;
        };
        entry.src_location = (entry.message != "unlocated").then(|| ErSnapshotLocation {
            file: "here.rs".into(),
            line: 1,
            column: 1,
        });
    }

    let report = snapshot.er_report();
    let located: Vec<_> = report
        .lines()
        .filter_map(|line| {
            line.split_once(" @ ")
                .map(|(prefix, _)| prefix.split_whitespace().last().unwrap())
        })
        .collect();
    assert_eq!(located, ["first", "second", "grandchild"]);
}
