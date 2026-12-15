use er::*;
use std::marker::PhantomData;

#[derive(Er)]
#[er(wrap)]
pub struct Parent;

#[derive(Er)]
pub struct Collision;
impl Collision {
    pub fn into_er_branch(self) {
        panic!("caller method selected")
    }
}

#[test]
pub fn method_collision() {
    let result: Result<(), Collision> = Err(Collision);
    let tree: ErTree<Parent> = er_all!((), [result]).unwrap_err();

    assert!(tree.er_contains::<Collision>());

    struct __ErAllItem;
    impl __ErAllItem {
        fn result() -> Result<(), Collision> {
            Err(Collision)
        }
    }
    macro_rules! make_result {
        () => {
            __ErAllItem::result()
        };
    }

    let tree: ErTree<Parent> = er_all!((), [make_result!()]).unwrap_err();
    assert!(tree.er_contains::<Collision>());
}

pub trait Relates<T> {}
pub use Relates as __ErBranchRoot;
pub struct Token;

#[derive(Er)]
#[er(wrap(output = report))]
pub struct Bound<T: __ErBranchRoot<Self>> {
    #[er(fmt_skip)]
    pub marker: PhantomData<T>,
}
impl Relates<Bound<Token>> for Token {}

#[derive(Er)]
#[er(wrap(output = top))]
pub struct WhereBound<T>
where
    T: __ErBranchRoot<Self>,
{
    #[er(fmt_censor)]
    pub marker: PhantomData<T>,
}
impl Relates<WhereBound<Token>> for Token {}

#[test]
pub fn self_bounds() {
    let wrapped = BoundWrap::from(Bound::<Token> {
        marker: PhantomData,
    });

    assert!(wrapped.to_string().starts_with("Bound"));

    let wrapped = WhereBoundWrap::from(WhereBound::<Token> {
        marker: PhantomData,
    });

    assert!(wrapped.to_string().contains("*CENSORED*"));
}
