#[cfg(feature = "macros")]
use crate::{
    ErAddParts, ErAddReady, ErAddRest, ErAggregateAdd, ErBailBranches, ErBailRoot, ErBailTree,
    ErNew, ErNewFields, ErNewPass, ErReadyTree, ErReportError, ErTree, IntoErTree,
};
use crate::{
    ErBuildFrom, ErDefaults, ErFieldInput, ErFields, ErFieldsFor, ErForm, ErFromFields,
    ErIntoError, ErMake, ErOptionField, ErReady, ErSomeValue, ErValFields, ErValueForm, ErVia,
    ErWhole, ErWholeOption, ErWithFields, ErWithMutFields,
};

#[cfg(feature = "macros")]
use crate::{ErBranch, ErSrcLocation, ErSub};
#[cfg(feature = "macros")]
use alloc::vec::Vec;
use core::error::Error;
use core::fmt;
use core::mem::needs_drop;
#[cfg(feature = "macros")]
use core::{marker::PhantomData, mem::take};

#[cfg(feature = "macros")]
impl<T, E> ErBailTree<T> for ErTree<E>
where
    Self: Into<T>,
{
    #[track_caller]
    fn finish(self, _: PhantomData<T>) -> T {
        self.into()
    }
}
#[cfg(feature = "macros")]
impl<P: ErReadyTree, T> ErBailBranches<ErBailRoot<P, ErReady>, T, ErReady> for u8
where
    ErTree<P::Top>: Into<T>,
{
    type Top = P::Top;

    #[track_caller]
    fn prepare(self, root: ErBailRoot<P, ErReady>) -> (PhantomData<T>, ErTree<Self::Top>) {
        let tree = root.0.into_ready_tree();
        (PhantomData, tree)
    }
}
#[cfg(feature = "macros")]
impl<T, P, E, Form> ErBailBranches<ErBailRoot<P, ErFields>, T, (E, Form)> for u8
where
    ErTree<E>: Into<T>,
    ErNew<P>: ErNewFields<E, Form>,
{
    type Top = E;

    #[track_caller]
    fn prepare(self, root: ErBailRoot<P, ErFields>) -> (PhantomData<T>, ErTree<E>) {
        let tree = ErNewFields::__er_finish(ErNew(root.0));
        (PhantomData, tree)
    }
}
#[cfg(feature = "macros")]
impl<P> ErNewPass<P> for ErNew<P> {
    fn __er_bail_root(self) -> ErBailRoot<P, ErFields> {
        ErBailRoot(self.0, PhantomData)
    }
}

#[cfg(feature = "macros")]
impl ErAddReady<()> for ErNew<ErBranch> {
    type Output = ErBranch;

    fn __er_add_ready(self) -> ErBranch {
        self.0
    }
}
#[cfg(feature = "macros")]
impl<E> ErAddReady<()> for ErNew<ErTree<E>> {
    type Output = ErTree<E>;

    fn __er_add_ready(self) -> ErTree<E> {
        self.0
    }
}
#[cfg(feature = "macros")]
#[diagnostic::do_not_recommend]
impl<E: ErReportError<Input>, Input> ErAddReady<Input> for ErNew<E> {
    type Output = ErTree<E>;

    fn __er_add_ready(self) -> ErTree<E> {
        ErTree::from_top(self.0)
    }
}
#[cfg(feature = "macros")]
impl<E> ErAddParts for ErTree<E> {
    type Rest = (E, Option<ErSrcLocation>);

    #[inline(always)]
    fn split(self) -> (Vec<ErSub>, Self::Rest) {
        (self.sub, (self.top, self.src_location))
    }
}
#[cfg(feature = "macros")]
impl<E> ErAddRest for (E, Option<ErSrcLocation>) {
    type Whole = ErTree<E>;

    #[inline(always)]
    fn join(self, sub: Vec<ErSub>) -> ErTree<E> {
        let (top, src_location) = self;
        ErTree {
            top,
            src_location,
            sub,
        }
    }
}
#[cfg(feature = "macros")]
impl ErAddParts for ErBranch {
    type Rest = Self;

    fn split(mut self) -> (Vec<ErSub>, Self) {
        (take(&mut self.sub), self)
    }
}
#[cfg(feature = "macros")]
impl ErAddRest for ErBranch {
    type Whole = Self;

    fn join(mut self, sub: Vec<ErSub>) -> Self {
        self.sub = sub;
        self
    }
}
#[cfg(feature = "macros")]
impl<T: IntoErTree> ErNew<T> {
    #[track_caller]
    pub fn __er_tree(self) -> ErNew<ErTree<T::Error>> {
        ErNew(self.0.into_er_tree())
    }
}
#[cfg(feature = "macros")]
impl ErNew<ErBranch> {
    #[track_caller]
    pub fn __er_add_items<I, Mode>(
        mut self,
        tag: impl ErAggregateAdd<I, Mode>,
        items: I,
    ) -> ErBranch {
        tag.add(&mut self.0.sub, items);
        self.0
    }
}
#[cfg(feature = "macros")]
impl<E> ErNew<ErTree<E>> {
    #[track_caller]
    pub fn __er_add_items<I, Mode>(
        mut self,
        tag: impl ErAggregateAdd<I, Mode>,
        items: I,
    ) -> ErTree<E> {
        tag.add(&mut self.0.sub, items);
        self.0
    }
}
#[cfg(feature = "macros")]
impl<F: FnOnce() -> E, E> ErNew<F> {
    #[track_caller]
    pub fn __er_factory(self) -> ErNew<E> {
        ErNew((self.0)())
    }
}
#[cfg(feature = "macros")]
impl<P: ErReadyTree> ErNew<P> {
    #[track_caller]
    pub fn __er_finish(self) -> ErTree<P::Top> {
        self.0.into_ready_tree()
    }

    pub fn __er_bail_root(self) -> ErBailRoot<P, ErReady> {
        ErBailRoot(self.0, PhantomData)
    }
}
#[cfg(feature = "macros")]
impl<E: Error + 'static> ErReadyTree for E {
    type Top = E;

    #[track_caller]
    fn into_ready_tree(self) -> ErTree<E> {
        ErTree::from(self)
    }
}
#[cfg(feature = "macros")]
impl<E> ErReadyTree for ErTree<E> {
    type Top = E;

    fn into_ready_tree(self) -> ErTree<E> {
        self
    }
}
#[cfg(feature = "macros")]
impl<E, P, Form: ErValueForm> ErNewFields<E, Form> for ErNew<P>
where
    E: Error + ErFromFields<P, Form> + 'static,
{
    #[track_caller]
    fn __er_finish(self) -> ErTree<E> {
        ErTree::from(E::er_from_fields(self.0))
    }
}
#[cfg(feature = "macros")]
impl<E, F, P, Mode> ErNewFields<E, (ErReady, Mode)> for ErNew<F>
where
    F: FnOnce(()) -> P + ErMake<E, Mode>,
    E: Error + 'static,
{
    #[inline]
    #[track_caller]
    fn __er_finish(self) -> ErTree<E> {
        ErTree::from_top(self.0.er_make())
    }
}

impl ErForm for ErFields {}
impl<const GIVEN: usize> ErForm for ErDefaults<GIVEN> {}
impl<Form: ErForm, Modes> ErForm for ErVia<Form, Modes> {}
impl ErForm for ErWhole {}
impl ErValueForm for ErFields {}
impl<const GIVEN: usize> ErValueForm for ErDefaults<GIVEN> {}
impl<Form: ErValueForm, Modes> ErValueForm for ErVia<Form, Modes> {}

impl<T, U: Into<T>> ErOptionField<T, ErSomeValue> for U {
    #[inline]
    fn er_option(self) -> Option<T> {
        Some(self.into())
    }
}
impl<T> ErOptionField<T, ErWholeOption> for Option<T> {
    #[inline]
    fn er_option(self) -> Option<T> {
        self
    }
}

#[diagnostic::do_not_recommend]
impl<A, P, Form: ErValueForm> ErBuildFrom<P, Form> for A
where
    A: ErFromFields<P, Form>,
{
    #[inline]
    #[track_caller]
    fn er_build_from(fields: P) -> A {
        A::er_from_fields(fields)
    }
}
impl<A> ErBuildFrom<A, ErWhole> for A {
    #[inline]
    fn er_build_from(error: A) -> A {
        error
    }
}

// Only here for the compile error, otherwise rustc lists every error in your crate that takes fields.
#[diagnostic::on_unimplemented(
    message = "return your error's fields in order",
    label = "like `(path, 85)` or `MyErr::new(path, 85)`"
)]
trait FieldHint<A, Form> {}

#[diagnostic::do_not_recommend]
impl<A, P, Form> FieldHint<A, Form> for ErFieldInput<P> where Self: ErFieldsFor<A, Form> {}
#[diagnostic::do_not_recommend]
impl<A, Mode> FieldHint<A, Mode> for () {}

impl<A, P, Form: ErForm> ErIntoError<A, Form> for P
where
    A: ErBuildFrom<P, Form>,
    ErFieldInput<P>: FieldHint<A, Form>,
{
    #[inline]
    #[track_caller]
    fn er_into_error(self) -> A {
        A::er_build_from(self)
    }
}

// With the field lookup directly on `.er()`, rustc gives up on `.er(|()| fields)` before it has seen your return type.
trait MakeInput<A, Mode> {
    type Hint;

    #[track_caller]
    fn make(self) -> A;
}
impl<A: Error, F: FnOnce() -> A> MakeInput<A, ErReady> for F {
    type Hint = ();

    #[inline]
    #[track_caller]
    fn make(self) -> A {
        self()
    }
}
impl<A, P, F: FnOnce(()) -> P, Form: ErForm> MakeInput<A, Form> for F
where
    A: ErBuildFrom<P, Form>,
{
    type Hint = ErFieldInput<P>;

    #[inline]
    #[track_caller]
    fn make(self) -> A {
        A::er_build_from(self(()))
    }
}

// Point mismatches at ErMake instead of a missing Copy inside a tuple.
#[diagnostic::do_not_recommend]
impl<A, P: Copy + fmt::Debug, Form: ErValueForm> MakeInput<A, (Form,)> for P
where
    A: ErFromFields<P, Form>,
{
    type Hint = ();

    #[inline]
    #[track_caller]
    fn make(self) -> A {
        A::er_from_fields(self)
    }
}

impl<A, F, Mode> ErMake<A, Mode> for F
where
    F: MakeInput<A, Mode>,
    F::Hint: FieldHint<A, Mode>,
{
    const COLD: bool = needs_drop::<A>();

    #[inline]
    #[track_caller]
    fn er_make(self) -> A {
        self.make()
    }
}

impl<E: ?Sized, Fields, F: FnOnce(&E) -> Fields> ErWithFields<E> for F {
    type Fields = Fields;
}
impl<E: ?Sized, Fields, F: FnOnce(&mut E) -> Fields> ErWithMutFields<E> for F {
    type Fields = Fields;
}
impl<E, Fields, F: FnOnce(E) -> Fields> ErValFields<E> for F {
    type Fields = Fields;
}
