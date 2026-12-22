use core::num::ParseIntError;
use er::*;

#[derive(Er)]
pub struct InnerErr;

#[derive(Er)]
#[er(wrap)]
pub struct HandlerErr;

pub fn parse_wrapped(input: &str) -> Result<u16, HandlerErrWrap> {
    let port: u16 = input.parse().er(())?;
    Ok(port)
}

#[test]
pub fn conversions() {
    let error = ErTree::new(HandlerErr, [ErTree::new(InnerErr, [InnerErr])]);

    fn propagate(result: Result<(), HandlerErrWrap>) -> ErResult<(), HandlerErr> {
        result?;
        Ok(())
    }

    let recovered = propagate(Err(HandlerErrWrap::from(error))).unwrap_err();
    assert_eq!(recovered.er_find_all::<InnerErr>().count(), 2);
}

#[test]
pub fn wrapped_results() {
    assert_eq!(parse_wrapped("85").er_report().unwrap(), 85);

    let error = parse_wrapped("bad").unwrap_err();
    assert!(error.er_contains::<ParseIntError>());
}

#[test]
pub fn saved_wrap() {
    let result = parse_wrapped("bad").er_save("request", "opening preferences");
    let (_, report): (HandlerErr, _) = result.er_split().unwrap_err();
    assert!(report.contains("opening preferences"));
}

#[test]
pub fn fresh_conversions() {
    let wrapped: HandlerErrWrap = HandlerErr::new().into();
    assert!(wrapped.tree.sub.is_empty());

    fn from_result() -> Result<(), HandlerErrWrap> {
        Err::<(), _>(HandlerErr::new())?;
        Ok(())
    }

    assert!(from_result().unwrap_err().tree.sub.is_empty());

    fn from_branch() -> Result<(), HandlerErrWrap> {
        Err::<(), _>(HandlerErr.er_add(InnerErr))?;
        Ok(())
    }

    assert!(from_branch().unwrap_err().er_contains::<InnerErr>());
}

#[derive(Er)]
#[er(wrap(output = top))]
pub struct TopOutputErr;
#[test]
pub fn top_output() {
    let wrapped = TopOutputErrWrap::from(ErTree::new(TopOutputErr, [InnerErr]));
    assert_eq!(wrapped.to_string(), "TopOutputErr");

    let result = Err::<(), _>(Box::new(wrapped));
    let tree = result.er(HandlerErr::new).unwrap_err();
    assert!(tree.er_contains::<InnerErr>());
}

#[derive(Er)]
#[er(wrap(output = report))]
pub struct ReportOutputErr;
#[test]
pub fn report_output() {
    let wrapped = ReportOutputErrWrap::from(ErTree::new(ReportOutputErr, [InnerErr]));
    assert!(wrapped.to_string().contains("InnerErr"));
}

#[derive(Er)]
#[er(wrap(output = report, std_error))]
pub struct StandardErr<T>(pub T);

#[derive(Er)]
pub struct RequestErr {
    pub input: String,
}

#[test]
pub fn saved_std_error() {
    let failed = || {
        Err::<(), _>(StandardErrWrap::from(ErTree::new(
            StandardErr(85),
            [InnerErr],
        )))
    };
    let (_wrapped, _): (StandardErrWrap<i32>, _) = failed()
        .er_save("request", "opening preferences")
        .er_split()
        .unwrap_err();

    let tree = failed()
        .er_tree()
        .er_save("request", "opening preferences")
        .unwrap_err();
    assert!(tree.er_contains::<InnerErr>());
    let (_inner, report): (StandardErr<i32>, _) = tree.er_split();
    assert!(report.contains("opening preferences"));
}

#[test]
pub fn std_error() {
    let tree = ErTree::new(StandardErr::new(85u8), [InnerErr]);
    let expected = tree.er_report().to_string();
    let wrapped = StandardErrWrap::from(tree);
    assert_eq!(wrapped.to_string(), expected);

    let tree: ErTree<RequestErr> = Err::<(), _>(Box::new(wrapped))
        .er_tree()
        .er_with(|err| err.0.to_string())
        .unwrap_err();
    assert_eq!(tree.top.input, "85");
    assert!(tree.er_contains::<InnerErr>());

    let wrapped = || StandardErrWrap::from(ErTree::new(StandardErr::new(85u8), [InnerErr]));
    let branch = ErTree::from(RequestErr::new("send")).er_add(wrapped().er_tree());
    assert!(
        branch
            .er_sub()
            .find_map(ErSub::as_branch)
            .unwrap()
            .er_contains::<InnerErr>()
    );

    let failed = (|| -> ErTest { er_bail!(wrapped()) })().unwrap_err();
    assert!(failed.er_contains::<InnerErr>());

    let saved = Err::<(), _>(wrapped()).er_tree().er_save("request", "sent");
    let combined: ErResult<_, HandlerErr> = er_all!((), [saved]);
    assert!(combined.unwrap_err().er_contains::<InnerErr>());

    let branch = wrapped().into_er_tree().er_add(RequestErr::new("send"));
    let combined: ErResult<_, HandlerErr> = er_all!((), [Err::<(), _>(branch)]);
    assert!(combined.unwrap_err().er_contains::<RequestErr>());

    let shared: ErSharedTree<StandardErr<u8>> = wrapped().er_share();
    assert!(shared.er_contains::<InnerErr>());

    let outer = Err::<(), _>(wrapped()).er(HandlerErr::new).unwrap_err();
    assert!(outer.er_contains::<StandardErrWrap<u8>>());

    let _: ErResult<(), RequestErr> = Err::<(), _>(wrapped()).er_tree().er(|_| "port");
    let tree: ErTree<HandlerErr> = Box::new(wrapped()).er_tree().er(HandlerErr::new);
    assert!(tree.er_contains::<InnerErr>());
    let _ = Err::<(), _>(wrapped()).er_snapshot();

    let mut called = false;
    let _ = Ok::<_, StandardErrWrap<u8>>(7)
        .er_tree()
        .er_with::<HandlerErr>(|_| called = true);
    assert!(!called);
}

#[derive(Er)]
#[er(wrap(output = top, std_error))]
pub struct ForeignErr;
#[test]
pub fn std_error_sibling() {
    let wrapped = ForeignErrWrap::from(ErTree::new(ForeignErr, [InnerErr]));
    let tree = ErTree::new(HandlerErr, [wrapped]).er_add(InnerErr);

    assert_eq!(tree.er_report().matches("InnerErr").count(), 2);
}

#[derive(Er)]
#[er(wrap(name = GenericWrap, output = report))]
pub struct GenericErr<T> {
    pub value: T,
}
#[test]
pub fn generic_wrap() {
    pub fn roundtrip<T>(tree: ErTree<GenericErr<T>>) -> ErTree<GenericErr<T>> {
        GenericWrap::from(tree).into_er_tree()
    }

    let error = ErTree::from(GenericErr { value: 7u8 });
    let wrapped = GenericWrap::from(roundtrip(error));

    let result: Result<(), GenericWrap<u8>> = Err(wrapped);
    let tree = result
        .er_with::<RequestErr>(|err| err.value.to_string())
        .unwrap_err();
    assert_eq!(tree.top.input, "7");

    let wrapped = GenericWrap::from(ErTree::new(GenericErr::new(8u8), [InnerErr]));
    let tree = wrapped.er_with_tree::<RequestErr>(|tree| tree.top.value.to_string());
    assert_eq!(tree.top.input, "8");
}

#[derive(Er)]
#[er(wrap(output = top))]
pub struct BorrowedErr<'a> {
    pub text: &'a str,
}
#[test]
pub fn borrowed_top() {
    let text = String::from("borrowed");
    let tree = ErTree {
        top: BorrowedErr::new(&text),
        src_location: None,
        sub: ErSubs::default(),
    };
    let wrapped = BorrowedErrWrap::from(tree);

    let tree: ErTree<BorrowedErr<'_>> = wrapped.into();
    assert_eq!(tree.top.text, text);
}

#[test]
pub fn wrap_preserves_self_and_deref_mut() {
    let mut wrapped: HandlerErrWrap = HandlerErr::new().into();
    wrapped.sub.push(ErSub::Branch(ErBranch::new(InnerErr)));

    let wrapped: HandlerErrWrap = wrapped.er_save("req", "GET").er_add(InnerErr);
    assert_eq!(wrapped.er_sub().count(), 3);

    let result: Result<(), HandlerErrWrap> =
        Err::<(), HandlerErrWrap>(HandlerErr::new().into()).er_save("req", "POST");
    assert!(result.unwrap_err().er_report().contains("POST"));
}
