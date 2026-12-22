use compile_tests::{BoundaryErr, BoundaryErrWrap};
use er::*;

#[derive(Er)]
#[er(wrap(output = top, std_error))]
pub struct ResponseErr;

impl compile_tests::BoundaryError for ResponseErrWrap {
    fn status_code(&self) -> u16 {
        400
    }
}

#[derive(Er)]
#[er(wrap(name = __ErBranchRoot, output = report))]
pub struct LocalErr(pub std::rc::Rc<u8>);

#[allow(non_camel_case_types)]
pub trait __er_alloc {}
impl __er_alloc for u8 {}

#[derive(Er)]
#[er(wrap(output = top, std_error))]
pub struct GenericResponse<T: __er_alloc, const N: usize>(pub T);

#[derive(Er)]
#[er(wrap(output = top, std_error))]
pub struct BorrowedResponse<'__er_view> {
    pub text: &'__er_view str,
}

pub fn main() {
    let text = String::from("borrowed");
    let tree = ErTree {
        top: BorrowedResponse { text: &text },
        sub: ErSubs::default(),

        src_location: None,
    };
    let wrapped = BorrowedResponseWrap::from(tree);

    let _ = wrapped.to_string();

    let wrapped = GenericResponseWrap::from(ErTree::new(
        GenericResponse::<_, 85>::new(7u8),
        [core::fmt::Error],
    ));
    assert_eq!(wrapped.to_string(), "GenericResponse(7)");
    let _ = wrapped.er_snapshot();

    let local = __ErBranchRoot::from(LocalErr::new(std::rc::Rc::new(7)));
    assert!(local.er_report().to_string().contains("LocalErr(7)"));

    // Wrap from another crate, its tree is still public.
    let wrapped = BoundaryErrWrap::from(ErTree::from(BoundaryErr));

    let _ = wrapped.er_report();

    let recovered = wrapped.tree;
    assert!(recovered.er_find::<BoundaryErr>().is_some());

    let wrapped = ResponseErrWrap::from(ErTree::new(ResponseErr, [core::fmt::Error]));
    let foreign: &dyn compile_tests::BoundaryError = &wrapped;
    let _ = foreign.status_code();
    assert_eq!(foreign.to_string(), "ResponseErr");
    assert!(foreign.source().is_some_and(|below| below.is::<ErSubsSource>()));
    assert!(wrapped.er_report().contains("formatting"));
    let result = Err::<(), _>(wrapped).er_tree().er(BoundaryErr::new);
    assert!(result.is_err_and(|tree| tree.er_contains::<core::fmt::Error>()));
}
