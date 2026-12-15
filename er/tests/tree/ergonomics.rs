use er::*;
use std::cell::Cell;

#[derive(Er)]
pub struct AppErr;
pub fn plain_result() -> Result<(), AppErr> {
    Err(AppErr)
}

pub fn converted() -> ErResult<(), AppErr> {
    plain_result()?;

    Ok(())
}

#[test]
pub fn question_mark() {
    assert!(converted().unwrap_err().sub.is_empty());
}

#[test]
pub fn bail() {
    let _ = (|| -> ErResult<(), AppErr> { er_bail!(AppErr,) })();
    let _ = (|| -> ErResult<(), AppErr> { er_bail!() })();
    let _ = (|| -> ErTest { er_bail!(AppErr) })();

    let tree = Box::new(ErTree::new(AppErr, [SubErr(7)]));
    let result = (|| -> ErResult<(), AppErr> { er_bail!(tree) })();
    assert_eq!(result.unwrap_err().er_find::<SubErr>().unwrap().0, 7);
}

#[test]
pub fn bail_with_sub_errors() {
    let bail = || {
        let context = |_| ();
        er_bail!(context, [SubErr(7), std::fmt::Error]);
    };
    let result: ErResult<(), AppErr> = bail();
    assert_eq!(result.unwrap_err().er_find::<SubErr>().unwrap().0, 7);

    let failures = vec![SubErr(85)];
    let result = (|| -> ErTest { er_bail!("import failed", failures) })();
    let failure = result.unwrap_err();
    assert_eq!(
        failure
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .error
            .to_string(),
        "import failed"
    );
    assert!(
        failure
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .error
            .is::<SubErr>()
    );

    let result = (|| -> ErMain { er_bail!((), [SubErr(7)]) })();
    assert!(
        result
            .unwrap_err()
            .tree
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .error
            .is::<SubErr>()
    );
}

#[test]
#[allow(non_upper_case_globals)]
fn add_iterable_with_constants() {
    const top: u8 = 1;
    const items: u8 = 2;
    const root: u8 = 3;

    let tree = er_add!(SubErr(top), vec![SubErr(items), SubErr(root)]);
    assert_eq!(tree.er_find_all::<SubErr>().count(), 3);
}

#[test]
pub fn keep_tree_location() {
    let line = line!() + 1;
    let make = || AppErr.er_add(SubErr(7));
    let expected = cfg!(feature = "src_locations").then_some(line);
    let result = || -> ErResult<(), AppErr> { er_bail!(make()) };
    assert_eq!(
        result().unwrap_err().src_location.map(|loc| loc.line()),
        expected
    );
    assert_eq!(er_new!(make()).src_location.map(|loc| loc.line()), expected);

    let branch = ErBranch::new(AppErr)
        .er_save("note", "text")
        .er_add(SubErr(7));
    let tree = er_new!(BoundaryErr, [er_add!(branch, [SubErr(8)])]);
    assert_eq!(
        tree.er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .src_location,
        None
    );
}

#[test]
pub fn extend_branch_at_root() {
    let branch = AppErr.er_add(SubErr(7));
    let tree = er_add!(branch, [SubErr(8)]);
    let children: Vec<_> = tree.er_find_all::<SubErr>().map(|err| err.0).collect();
    assert_eq!(children, [7, 8]);
}

#[test]
pub fn borrowed_factory_fields() {
    #[derive(Er)]
    struct NameErr(String);

    let mut name = String::from("kat");
    let error: ErTree<NameErr> = er_new!(|| {
        name.push('t');
        name.as_str()
    });
    assert_eq!(error.top.0, "katt");

    let result = (|| -> ErResult<(), NameErr> {
        er_bail!(
            || {
                name.push('e');
                name.as_str()
            },
            [SubErr(7)]
        );
    })();
    assert_eq!(result.unwrap_err().top.0, "katte");

    let result: ErResult<_, NameErr> = er_all!(
        |_| {
            name.push('n');
            name.as_str()
        },
        [SubErr(7)]
    );
    assert_eq!(result.unwrap_err().top.0, "katten");
}

#[test]
pub fn bail_with_shared_top() {
    let shared = ErTree::new(AppErr, [SubErr(7)]).er_share();
    let branch = (&shared).into_er_branch();
    assert!(branch.er_error().is::<AppErr>());

    let failure = (|| -> ErTest { er_bail!(branch, [std::fmt::Error]) })().unwrap_err();
    let first = failure.er_sub().find_map(ErSub::as_branch).unwrap();
    assert!(
        first
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .error
            .is::<SubErr>()
    );
    assert!(
        failure
            .er_sub()
            .filter_map(ErSub::as_branch)
            .nth(1)
            .unwrap()
            .error
            .is::<std::fmt::Error>()
    );
}

#[derive(Er)]
pub struct SubErr(pub u8);
#[test]
pub fn er_val() -> ErTest {
    fn convert(input: Result<u8, u8>, calls: &Cell<usize>) -> ErResult<u8, SubErr> {
        input.er_val(|v| {
            calls.set(calls.get() + 1);
            v
        })
    }

    let calls = Cell::new(0);
    convert(Ok(7), &calls)?;
    assert_eq!(calls.get(), 0);
    assert_eq!(convert(Err(7), &calls).unwrap_err().top.0, 7);

    let first = Err::<(), _>(7u8)
        .er_val(PresetErr::invalid)
        .er_save("port", "busy");
    let second = Err::<(), _>(SubErr(8)).er_with(|err| PresetErr::invalid(err.0));
    let error = er_add!(er_new!(AppErr::new), [first, second]);
    assert_eq!(error.er_find_all::<PresetErr>().count(), 2);

    let error = Err::<(), _>(String::from("foreign"))
        .er_val::<std::io::Error>(std::io::Error::other)
        .unwrap_err();
    assert_eq!(error.top.to_string(), "foreign");

    let tree = ErTree::new(SubErr(8), [std::fmt::Error]);
    let error = Err::<(), _>(tree)
        .er_val::<SubErr>(|tree| tree.top.0)
        .unwrap_err();
    assert!(error.sub.is_empty());

    Ok(())
}

#[derive(Er)]
pub struct LocalErr {
    pub attempts: Cell<u8>,
    pub label: std::rc::Rc<str>,
}
pub fn local_error() -> LocalErr {
    LocalErr::new(Cell::new(7), "local")
}

#[derive(Default, Er)]
pub struct FactoryErr;
impl From<FactoryErr> for String {
    fn from(error: FactoryErr) -> Self {
        error.to_string()
    }
}

#[derive(Er)]
pub enum PresetErr {
    Invalid(u8),
}

#[derive(Er)]
pub struct BoundaryErr;

fn boundary<T, E>(result: Result<T, E>) -> ErResult<T, BoundaryErr>
where
    E: IntoErBranch,
{
    result.er(())
}

#[test]
pub fn context_spellings() {
    let _ = Err::<(), _>(std::fmt::Error).er(FactoryErr::new);
    let _ = Err::<(), _>(std::fmt::Error).er(FactoryErr::default);

    let input = 7;
    let _ = Err::<(), _>(std::fmt::Error).er(|| PresetErr::invalid(input));

    assert!(boundary(Err::<(), _>(std::fmt::Error).er(FactoryErr::new)).is_err());
}

#[test]
pub fn local_roots() {
    let root = er_new!(local_error());
    assert!(root.er_report().to_string().contains("local"));

    let missing: Option<()> = None;
    let _ = missing.er::<LocalErr>(local_error);

    let status: Result<(), u8> = Err(7);
    let _: ErResult<(), LocalErr> = status.er_val(|v| (Cell::new(v), "mapped"));

    let result: Result<(), SubErr> = Err(SubErr(1));
    let _ = result.er::<LocalErr>(local_error);
    let _ = SubErr(2).er::<LocalErr>(local_error);
    let _ = ErTree::new(local_error(), [SubErr(3)]);

    let result: Result<(), SubErr> = Err(SubErr(5));
    let _: ErResult<_, LocalErr> = er_all!(local_error, [result]);
}

#[derive(Er)]
pub struct ParentErr(pub u8);
impl From<u8> for ParentErr {
    fn from(value: u8) -> Self {
        Self(value)
    }
}

#[test]
pub fn raw_context() {
    let error = SubErr(1).er(AppErr::new);
    assert_eq!(error.er_find::<SubErr>().unwrap().0, 1);

    let error: ErTree<ParentErr> = SubErr(2).er(|_| 7u8);
    assert_eq!(error.top.0, 7);

    let _ = SubErr(3).er::<ParentErr>(|_| 8u8);
    let _ = SubErr(5).er::<LocalErr>(|_| (Cell::new(6), "raw"));
    let _ = SubErr(4).er(|| ParentErr::new(9));
}

#[test]
pub fn er_with() {
    fn convert<T>(input: Result<T, SubErr>, calls: &Cell<usize>) -> ErResult<T, ParentErr> {
        let value = input.er_with(|err| {
            calls.set(calls.get() + 1);
            err.0
        })?;
        Ok(value)
    }

    let calls = Cell::new(0);
    let _ = convert(Ok::<u8, _>(7), &calls);
    assert_eq!(calls.get(), 0);

    let error = convert(Err::<(), _>(SubErr(1)), &calls).unwrap_err();
    assert_eq!(error.top.0, 1);
    assert_eq!(error.er_find::<SubErr>().unwrap().0, 1);

    let _ = SubErr(2).er_with::<ParentErr>(|err| err.0);
    let error = ErTree::from(SubErr(3)).er_with::<ParentErr>(|err| err.0);
    let error = Err::<(), _>(error)
        .er_with::<ParentErr>(|err| err.0 + 1)
        .unwrap_err();
    assert_eq!(error.er_find_all::<ParentErr>().count(), 2);

    let _: ErTree<ParentErr> = error.er_with(|err| ParentErr(err.0 + 1));

    let pair = (SubErr(4), String::from("device did not answer"));
    let error: ErTree<ParentErr> = pair.er_with(|err| err.0).er_save("retry", "same result");
    assert_eq!(error.top.0, 4);
    let report = error.er_report();
    assert!(report.contains("device did not answer"));
    assert!(report.contains("same result"));
}

#[test]
pub fn er_with_mut() {
    struct Recovery(u32);

    #[derive(Er)]
    #[er(wrap)]
    struct InnerErr {
        #[er(fmt_skip)]
        recovery: Option<Recovery>,
    }

    #[derive(Er)]
    #[er(wrap(output = report, std_error))]
    struct StdInnerErr {
        #[er(fmt_skip)]
        recovery: Option<Recovery>,
    }

    #[derive(Er)]
    struct OuterErr {
        #[er(fmt_skip)]
        recovery: Option<Recovery>,
    }

    let tree: ErResult<(), InnerErr> = Err(er_new!(InnerErr::new(Recovery(1))));
    let tree: ErResult<(), OuterErr> = tree.er_with_mut(|err| err.recovery.take());
    assert_eq!(tree.unwrap_err().top.recovery.unwrap().0, 1);

    let plain: ErTree<OuterErr> = InnerErr::new(Recovery(2)).er_with_mut(|err| err.recovery.take());
    assert_eq!(plain.top.recovery.unwrap().0, 2);

    let pair = (InnerErr::new(Recovery(3)), String::from("report"));
    let pair: ErTree<OuterErr> = pair.er_with_mut(|err| err.recovery.take());
    assert_eq!(pair.top.recovery.unwrap().0, 3);

    let saved: ErResult<(), OuterErr> = Err(InnerErr::new(Recovery(4)))
        .er_save("extra", "kept")
        .er_with_mut(|err| err.recovery.take());
    assert_eq!(saved.unwrap_err().top.recovery.unwrap().0, 4);

    let wrap: Result<(), InnerErrWrap> = Err(InnerErr::new(Recovery(5)).into());
    let wrap: ErResult<(), OuterErr> = wrap.er_with_mut(|err| err.recovery.take());
    assert_eq!(wrap.unwrap_err().top.recovery.unwrap().0, 5);

    let std_wrap: StdInnerErrWrap = StdInnerErr::new(Recovery(6)).into();
    let std_wrap: ErTree<OuterErr> = std_wrap.er_with_mut(|err| err.recovery.take());
    assert_eq!(std_wrap.top.recovery.unwrap().0, 6);
}

#[test]
pub fn er_with_tree() {
    let calls = Cell::new(0);
    let ok: ErResult<u8, ParentErr> = Ok(7);
    let _: ErResult<u8, ParentErr> = ok.er_with_tree(|tree| {
        calls.set(calls.get() + 1);
        tree.top.0
    });
    assert_eq!(calls.get(), 0);

    let tree = SubErr(3).er::<ParentErr>(|_| 7u8);
    let tree: ErTree<ParentErr> =
        tree.er_with_tree(|tree| ParentErr(tree.top.0 + tree.er_find::<SubErr>().unwrap().0));
    assert_eq!(tree.top.0, 10);

    let tree = Err::<(), _>(tree)
        .er_with_tree::<ParentErr>(|tree| tree.er_find::<SubErr>().unwrap().0)
        .unwrap_err();
    assert_eq!(tree.er_find_all::<ParentErr>().count(), 3);
}

#[test]
pub fn er_main() {
    #[derive(Er)]
    enum MainCaseErr {
        Missing,
    }

    let pair = (|| -> ErMain {
        let result: Result<(), (SubErr, String)> = Err((SubErr(85), String::from("saved detail")));
        result.er(())?;
        Ok(())
    })()
    .unwrap_err();
    let printed = format!("{pair:?}");
    assert!(!printed.contains("MainError"));
    assert!(printed.contains("SubErr(85)"));
    assert!(printed.contains("saved detail"));

    let missing = (|| -> ErMain {
        None::<u8>.er(())?;
        Ok(())
    })()
    .unwrap_err();
    assert!(format!("{missing:?}").contains("MainError"));

    let all = (|| -> ErMain {
        er_all!((), [Err::<(), _>(SubErr(1)), Err::<(), _>(SubErr(2))])?;
        Ok(())
    })()
    .unwrap_err();
    assert_eq!(all.tree.er_find_all::<SubErr>().count(), 2);

    let bailed = (|| -> ErMain { er_bail!(ErMainError) })().unwrap_err();
    assert!(format!("{bailed:?}").contains("MainError"));

    let unit_bail = (|| -> ErMain { er_bail!(()) })().unwrap_err();
    assert!(format!("{unit_bail:?}").contains("MainError"));

    let custom = (|| -> ErMain<(), MainCaseErr> { er_bail!(MainCaseErr::Missing) })().unwrap_err();
    assert!(matches!(custom.tree.top, MainCaseErr::Missing));
    assert!(format!("{custom:?}").contains("Missing"));

    let custom_tree = (|| -> ErMain<(), MainCaseErr> {
        Err::<(), _>(SubErr(9)).er(|| MainCaseErr::Missing)?;
        Ok(())
    })()
    .unwrap_err();
    assert!(custom_tree.tree.er_contains::<SubErr>());
}

#[cfg(feature = "macros")]
#[test]
pub fn bail_pair_with_custom_from() {
    #[derive(Er)]
    struct CustomPairErr;

    impl From<CustomPairErr> for (CustomPairErr, String) {
        fn from(error: CustomPairErr) -> Self {
            (error, String::from("custom report"))
        }
    }

    fn bail_value() -> Result<(), (CustomPairErr, String)> {
        er_bail!(CustomPairErr);
    }
    fn bail_closure() -> Result<(), (CustomPairErr, String)> {
        er_bail!(|| CustomPairErr);
    }
    fn bail_fn() -> Result<(), (CustomPairErr, String)> {
        er_bail!(CustomPairErr::new);
    }
    fn use_from() -> Result<(), (CustomPairErr, String)> {
        Err(CustomPairErr.into())
    }

    for report in [
        bail_value().unwrap_err().1,
        bail_closure().unwrap_err().1,
        bail_fn().unwrap_err().1,
    ] {
        assert!(report.starts_with("CustomPairErr"));
        assert_ne!(report, "custom report");
    }
    assert_eq!(use_from().unwrap_err().1, "custom report");
}

#[test]
pub fn bail_and_new_append_to_tree() {
    #[derive(Er)]
    #[er(wrap(name = WrappedApp))]
    struct WrapApp;

    let line = line!() + 1;
    let start = || er_new!(AppErr).er_save("note", "earlier");
    let expected = cfg!(feature = "src_locations").then_some(line);

    let bailed = (|| -> ErResult<(), AppErr> { er_bail!(start(), [SubErr(7)]) })().unwrap_err();
    assert_eq!(bailed.src_location.map(|loc| loc.line()), expected);
    assert!(matches!(bailed.sub.first(), Some(ErSub::Saved(_))));
    assert!(matches!(bailed.sub.get(1), Some(ErSub::Branch(_))));

    let built = er_new!(start(), [SubErr(7)]);
    assert_eq!(built.src_location.map(|loc| loc.line()), expected);
    assert!(matches!(built.sub.first(), Some(ErSub::Saved(_))));
    assert!(matches!(built.sub.get(1), Some(ErSub::Branch(_))));

    let boxed =
        (|| -> ErResult<(), AppErr> { er_bail!(Box::new(start()), [SubErr(7)]) })().unwrap_err();
    assert_eq!(boxed.src_location.map(|loc| loc.line()), expected);
    assert!(boxed.er_contains::<SubErr>());

    let wrapped = (|| -> Result<(), WrappedApp> {
        let wrap: WrappedApp = er_new!(WrapApp).into();
        er_bail!(wrap, [SubErr(7)]);
    })()
    .unwrap_err();
    assert!(wrapped.tree.er_contains::<SubErr>());
}

#[test]
pub fn panic_field() {
    #[derive(Er)]
    struct WorkerErr {
        name: String,
        panic: ErPanic,
    }

    let from_str: Result<(), Box<dyn std::any::Any + Send>> = Err(Box::new("boom"));
    let error = from_str
        .er_val::<WorkerErr>(|panic| ("reader", panic))
        .unwrap_err();
    assert_eq!(error.top.panic.message.as_deref(), Some("boom"));
    assert_eq!(error.top.panic.to_string(), "Panic(\"boom\")");
    assert_eq!(format!("{:?}", error.top.panic), "Panic(\"boom\")");

    let from_string: Box<dyn std::any::Any + Send> = Box::new(String::from("owned"));
    assert_eq!(
        ErPanic::from(&from_string).message.as_deref(),
        Some("owned")
    );
    assert_eq!(ErPanic::from(from_string).message.as_deref(), Some("owned"));

    let non_text: Box<dyn std::any::Any + Send> = Box::new(85u8);
    let silent = ErPanic::from(non_text);
    assert_eq!(silent.message, None);
    assert_eq!(silent.to_string(), "Panic");
}

#[test]
pub fn custom_branch_line_flat_shared_and_boxed_root() {
    struct Custom(SubErr);
    impl IntoErBranch for Custom {
        type Error = SubErr;

        fn er_error(&self) -> &SubErr {
            &self.0
        }

        fn into_er_branch(self) -> ErBranch {
            ErBranch::new(self.0)
        }
    }

    let bare: ErTree<AppErr> = Custom(SubErr(9)).er(|| AppErr);
    assert_eq!(bare.er_find::<SubErr>().unwrap().0, 9);

    let line_tree = ErTree::from(AppErr);
    let flattened = line_tree
        .try_for_each_line(|_| Err::<(), _>(ErTree::from(SubErr(4))))
        .er_flat()
        .er::<AppErr>(|| AppErr)
        .unwrap_err();
    assert_eq!(flattened.er_find::<SubErr>().unwrap().0, 4);

    let line_opt: Result<Option<u8>, ErLineError<std::fmt::Error>> = Ok(Some(1));
    let _: ErFlat<u8> = line_opt.er_flat();
    let line_nested: Result<Result<u8, std::fmt::Error>, ErLineError<std::fmt::Error>> = Ok(Ok(1));
    let _: Result<u8, ErBranch> = line_nested.er_flat();

    struct NoDisplay;
    assert_eq!(
        ErLineError::<NoDisplay>::Format(std::fmt::Error).to_string(),
        "could not format the error report"
    );

    let boxed: ErBoxError = Box::new(SubErr(3));
    let boxed_tree = ErTree::from_top(boxed);
    assert!(boxed_tree.er_report().contains("SubErr(3)"));

    let main_fail: ErMain = Err(ErTree::from(ErMainError).into());
    assert!(main_fail.er_test().is_err());

    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    {
        let shared = ErTree::new(AppErr, [SubErr(6)])
            .er_save("note", "hi")
            .er_share();
        let outer = ErTree::new(BoundaryErr, [&shared]);
        let branch = outer.er_sub().find_map(ErSub::as_branch).unwrap();
        assert!(branch.error.is_shared());
        assert!(branch.error.downcast_ref::<AppErr>().is_some());
        assert_eq!(branch.er_sub().count(), 2);
        assert_eq!(branch.er_walk_tree().count(), 3);

        let text: ErShared<str> = "path".into();
        assert_eq!(&*text, "path");
        let empty_str: ErShared<str> = Default::default();
        assert_eq!(&*empty_str, "");
        let slice: ErShared<[u32]> = (&[1u32, 2][..]).into();
        assert_eq!(&*slice, &[1, 2]);
        let empty_slice: ErShared<[u32]> = Default::default();
        assert!(empty_slice.is_empty());
        #[cfg(feature = "std")]
        {
            #[derive(Er)]
            struct DefaultPathErr {
                #[er(default)]
                path: ErShared<std::path::Path>,
            }

            let path: ErShared<std::path::Path> = "config.toml".into();
            assert_eq!(&*path, std::path::Path::new("config.toml"));
            let empty_path: ErShared<std::path::Path> = Default::default();
            assert_eq!(&*empty_path, std::path::Path::new(""));
            let defaulted: ErResult<(), DefaultPathErr> = Err(std::fmt::Error).er(());
            assert_eq!(&*defaulted.unwrap_err().top.path, std::path::Path::new(""));

            let mutex = std::sync::Mutex::new(0);
            let poisoned: ErTree<std::io::Error> =
                std::sync::PoisonError::new(mutex.lock().unwrap())
                    .er_with(|source| std::io::Error::other(format!("mutex: {source}")));
            assert!(mutex.try_lock().is_ok());
            assert!(poisoned.er_report().contains("mutex:"));

            let lock = std::sync::RwLock::new(0);
            let read_poisoned: ErTree<std::io::Error> =
                std::sync::PoisonError::new(lock.read().unwrap())
                    .er_with(|source| std::io::Error::other(format!("read: {source}")));
            assert!(lock.try_write().is_ok());
            assert!(read_poisoned.er_report().contains("read:"));

            let write_poisoned: ErTree<std::io::Error> =
                std::sync::PoisonError::new(lock.write().unwrap())
                    .er_with(|source| std::io::Error::other(format!("write: {source}")));
            assert!(lock.try_write().is_ok());
            assert!(write_poisoned.er_report().contains("write:"));
        }
    }
}

#[cfg(feature = "std")]
#[test]
fn poison_releases_the_lock_before_context() {
    use std::{
        panic::catch_unwind,
        sync::{Mutex, PoisonError, TryLockError},
    };

    let mutex = Mutex::new(());
    let _ = catch_unwind(|| {
        let _guard = mutex.lock().unwrap();
        panic!("poison");
    });

    let context = || {
        assert!(matches!(mutex.try_lock(), Err(TryLockError::Poisoned(_))));
        AppErr
    };
    let tree = mutex.lock().er(context).unwrap_err();
    assert!(tree.er_contains::<PoisonError<()>>());
    drop(mutex.lock().unwrap_err().er(context));

    let saved = mutex
        .lock()
        .er_val(|_| PoisonError::new(()))
        .er_save("phase", "startup");
    assert!(matches!(mutex.try_lock(), Err(TryLockError::Poisoned(_))));
    drop(saved);

    // Dropping partial collected values and remaining iterator items must unlock before context runs.
    #[derive(Debug)]
    struct Reacquire<'a>(&'a Mutex<()>);
    impl Drop for Reacquire<'_> {
        fn drop(&mut self) {
            assert!(matches!(self.0.try_lock(), Err(TryLockError::Poisoned(_))));
        }
    }
    let other = Mutex::new(());
    let mut held = Some(other.lock().unwrap());
    let mut step = 0u8;
    let mutex_ref = &mutex;
    let _ = std::iter::from_fn(move || {
        step += 1;
        match step {
            1 => Some(Ok(Reacquire(mutex_ref))),
            2 => Some(mutex_ref.lock().map(|_| Reacquire(mutex_ref))),
            // Never polled by er_collect_until_err, so `held` only drops when `remaining` is dropped.
            _ => {
                drop(held.take());
                None
            }
        }
    })
    .er_collect_until_err::<Vec<_>, _>(|| {
        assert!(matches!(mutex.try_lock(), Err(TryLockError::Poisoned(_))));
        assert!(other.try_lock().is_ok());
        AppErr
    })
    .unwrap_err();

    let _ = [
        Ok(Reacquire(&mutex)),
        mutex.lock().map(|_| Reacquire(&mutex)),
    ]
    .into_iter()
    .er_collect_all::<Vec<_>, _>(context)
    .unwrap_err();

    // BTreeMap drops duplicate values inside FromIterator when the iterator stops.
    let _ = [
        Ok((0u8, Reacquire(&mutex))),
        Ok((0u8, Reacquire(&mutex))),
        mutex.lock().map(|_| (1u8, Reacquire(&mutex))),
    ]
    .into_iter()
    .er_collect_until_err::<std::collections::BTreeMap<_, _>, _>(context)
    .unwrap_err();
}

#[cfg(feature = "std")]
#[test]
fn er_add_drops_root_temporaries_before_items() {
    let lock = std::sync::Mutex::new(std::fmt::Error);
    let added = er_add!(*lock.lock().unwrap(), {
        let _guard = lock.try_lock().unwrap();
        vec![std::fmt::Error]
    });
    assert_eq!(added.sub.len(), 1);

    // `$results` can still borrow a temporary lock guard across the iterator.
    let failures = std::sync::Mutex::new(vec![std::fmt::Error]);
    let added = er_add!(std::fmt::Error, failures.lock().unwrap().iter().copied());
    assert_eq!(added.sub.len(), 1);
}
