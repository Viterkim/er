use crate::ErSaved;
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
use crate::ErSharedTree;
use crate::aggregate::ErAggregateItems;
use crate::impls::result::{context, context_with, context_with_mut, context_with_tree};
use crate::impls::saved::{ErSaveFailure, ReportText, append_saved_slices, save_on};
use crate::internal::{
    ErAllItem, ErForm, ErInput, ErInputMut, ErIntoError, ErReportError, ErTestInput, ErTreeContext,
    ErValFields, ErWithFields, ErWithMutFields,
};
use crate::{ErBranch, ErFindAll, ErResult, ErSnapshot, ErTree, impls::tree::with_source};
use crate::{ErMake, ErSaveInput, ErSaveRef, ErSrcLocation, ErTest};
use alloc::string::String;
use core::convert::identity;
use core::error::Error;
use core::fmt;
use core::mem::needs_drop;
use core::task::Poll;

/// Add a new top error above an error or a tree.
pub trait ErErrorContextExt<Mode, Input = ()>: ErInput<Input> + Sized {
    /// Wrap this error with your error on top, keeping everything below it.
    // rustc reads these too, `io_error.er_tree()` tells you there's an `er` method.
    #[doc(alias = "er_tree")]
    #[doc(alias = "into_er_tree")]
    #[inline]
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErTree<A>
    where
        A: Error + 'static,
    {
        if const { needs_drop::<A>() || <Self as ErInput<Input>>::UNLOCKS } {
            context(error, self)
        } else {
            // No boxing here, keeps `.er()` tiny.
            with_source(error.er_make(), self)
        }
    }
}

/// Build context using the old error.
pub trait ErErrorExt<Input = ()>: IntoErBranch<Input> + Sized {
    /// Build the new top from this error. For an `(Error, String)` pair you get the error in the closure and the report is kept.
    ///
    /// `er_bail!(device.er_with(|err| err.code));`
    #[inline]
    #[track_caller]
    fn er_with<A>(
        self,
        fields: impl ErWithFields<Self::Error, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static,
    {
        if const { needs_drop::<A>() } {
            context_with(fields, self)
        } else {
            with_source(fields(self.er_error()).er_into_error(), self)
        }
    }

    /// Like `.er_with()`, but borrows `&mut` so you can `.take()` fields out of the error without cloning.
    #[inline]
    #[track_caller]
    fn er_with_mut<A>(
        mut self,
        fields: impl ErWithMutFields<Self::Error, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        Self: ErInputMut<Input>,
        A: Error + 'static,
    {
        if const { needs_drop::<A>() } {
            context_with_mut(fields, self)
        } else {
            let error = fields(self.er_input_error_mut()).er_into_error();
            with_source(error, self)
        }
    }
}

/// Print, save or share a plain error and its native sources.
pub trait ErErrorPresentationExt<Input = ()> {
    /// You can pass the whole Result to add another failure below this error. An Ok is skipped.
    ///
    /// `er_bail!(ImportErr::rejected(path).er_add(fs::remove_file(temp)));`
    #[track_caller]
    fn er_add<Mode, Kind>(
        self,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> ErTree<Self>
    where
        Self: Sized,
    {
        ErTree::from_top(self).er_add(items)
    }

    /// Share this error as an `ErSharedTree` so multiple places can keep it.
    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    #[track_caller]
    fn er_share(self) -> ErSharedTree<Self>
    where
        Self: ErReportError<Input> + Sized,
    {
        ErTree::from_top(self).er_share()
    }

    /// The whole report as text.
    #[must_use]
    fn er_report(&self) -> String
    where
        Self: 'static;

    /// Write the report to a buffer. The writer can return `fmt::Error` to stop early.
    fn er_write_report(&self, writer: &mut (impl fmt::Write + ?Sized)) -> fmt::Result
    where
        Self: 'static;

    /// Save the messages and source structure.
    fn er_snapshot(&self) -> ErSnapshot
    where
        Self: 'static;
}

/// Add context to a Result or turn None into an error.
pub trait ErContextExt<Mode, Input = ()> {
    type Ok;
    // The `ErInput` bound is on the method, on the impl rustc drops our text when the error borrows something.
    type Err;

    /// On Err or None, add your error on top and keep any original errors underneath.
    ///
    /// ```rust,ignore
    /// input.parse::<u16>().er(())?; // Empty struct
    /// fs::read(path).er(path)?; // One field
    /// connect(host, port).er((host, port))?; // More fields
    /// upload(path).er(|_| (path, user.name()))?; // Compute fields on failure
    /// fs::read(path).er(|| LoadErr::open(path))?; // Return the whole error
    /// ```
    ///
    /// You can pass `Copy` values directly. A `&Path` fills a `PathBuf` or an `Option<PathBuf>` and only converts on failure.
    /// For owned values or lookups you can use a closure.
    ///
    /// Don't name the error type, `?` and your return type already pick it.
    /// Inside an `er_all!` list each item can have its own error type, so you can name it there with `.er::<ReadFileErr>(path)`.
    ///
    /// A `Box<dyn Error>` that isn't both `Send` and `Sync` is kept as text (`er-unsync` keeps the box), so `.er_find()` can't find what was in it.
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> ErResult<Self::Ok, A>
    where
        A: Error + 'static,
        Self::Err: ErInput<Input>;
}

/// Add context to the error from a poll method or a fallible stream.
pub trait ErPollExt<Mode, Input = ()> {
    /// An `ErResult` for a single operation, or an `Option<ErResult<..>>` for a stream.
    type Ready<A>;
    type Err;

    /// Like [`Result::er`](ErContextExt::er). `Pending` passes through, and
    /// `Ready(None)` still means the stream has ended.
    ///
    /// ```rust,ignore
    /// socket.poll_write(cx, buf).er(peer)
    /// packets.poll_next(cx).er(peer)
    /// ```
    #[track_caller]
    fn er<A>(self, error: impl ErMake<A, Mode>) -> Poll<Self::Ready<A>>
    where
        A: Error + 'static,
        Self::Err: ErInput<Input>;
}

/// Merge two layers of Result or Option into one, so a single context covers both.
pub trait ErFlatExt<Input = ()> {
    /// `Result<T, ErBranch>` for two Results, [`ErFlat<T>`](crate::ErFlat) when one layer is an Option.
    type Flat;

    /// Whichever layer failed goes under the error you add next. Each call flattens one layer, so three layers take two calls.
    ///
    /// ```rust,ignore
    /// tokio::spawn(sync(peer)).await.er_flat().er((peer, "sync"))?;
    /// db.get(id).await.er_flat().er((id, "load user"))?; // Result<Option<Row>, DbErr>
    /// packets.next().await.er_flat().er(peer)?; // Option<Result<Packet, IoErr>>
    /// timeout(limit, spawn(work)).await.er_flat().er_flat().er(peer)?;
    /// ```
    #[track_caller]
    fn er_flat(self) -> Self::Flat;
}

/// Other ways to work with a Result's error.
pub trait ErResultExt<Input = ()> {
    type Ok;
    type Err;

    /// Build the new top from the old error. On an ErResult you get its typed top in the closure.
    /// For an `(Error, String)` pair you get the error in the closure and Er saves the report.
    /// Return fields or the finished error.
    #[inline]
    #[track_caller]
    fn er_with<A>(
        self,
        fields: impl ErWithFields<
            <Self::Err as ErInput<Input>>::Error,
            Fields: ErIntoError<A, impl ErForm>,
        >,
    ) -> ErResult<Self::Ok, A>
    where
        Self: Sized,
        A: Error + 'static,
        Self::Err: ErInput<Input>,
    {
        match self.er_result_input() {
            Ok(value) => Ok(value),
            Err(source) if const { !needs_drop::<A>() } => {
                let error = fields(source.er_input_error()).er_into_error();
                Err(with_source(error, source))
            }
            Err(source) => Err(context_with(fields, source)),
        }
    }

    /// Like `.er_with()`, but borrows `&mut` so you can `.take()` fields out of the old error without cloning.
    #[inline]
    #[track_caller]
    fn er_with_mut<A>(
        self,
        fields: impl ErWithMutFields<
            <Self::Err as IntoErBranch<Input>>::Error,
            Fields: ErIntoError<A, impl ErForm>,
        >,
    ) -> ErResult<Self::Ok, A>
    where
        Self: Sized,
        A: Error + 'static,
        Self::Err: ErInputMut<Input>,
    {
        match self.er_result_input() {
            Ok(value) => Ok(value),
            Err(mut source) if const { !needs_drop::<A>() } => {
                let error = fields(source.er_input_error_mut()).er_into_error();
                Err(with_source(error, source))
            }
            Err(source) => Err(context_with_mut(fields, source)),
        }
    }

    /// Like `.er_with()`, but you get the tree in the closure on an ErResult.
    #[inline]
    #[track_caller]
    fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<Self::Err, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErResult<Self::Ok, A>
    where
        Self: Sized,
        A: Error + 'static,
        Self::Err: ErInput<Input>,
    {
        match self.er_result_input() {
            Ok(value) => Ok(value),
            Err(source) if const { !needs_drop::<A>() } => {
                let error = fields(&source).er_into_error();
                Err(with_source(error, source))
            }
            Err(source) => Err(context_with_tree(fields, source)),
        }
    }

    /// Like `.er_save()`, with the report borrowed from inside the error.
    ///
    /// `client.send(request).er_save_with("server", |err| &err.report).er(id)?;`
    #[track_caller]
    fn er_save_with<S: ErSaveRef + ?Sized, Mode>(
        self,
        title: impl Into<String>,
        saved: impl FnOnce(&<Self::Err as IntoErBranch<Input>>::Error) -> &S,
    ) -> Result<Self::Ok, <Self::Err as ErSaveFailure<Mode>>::Output>
    where
        Self: Sized,
        Self::Err: IntoErBranch<Input> + ErSaveFailure<Mode>,
    {
        match self.er_result_input() {
            Ok(value) => Ok(value),
            Err(error) => Err(save_on(error, title, saved)),
        }
    }

    #[doc(hidden)]
    fn er_result_input(self) -> Result<Self::Ok, Self::Err>;
}

/// Take a Result's error by value.
#[diagnostic::on_unimplemented(
    message = "use a `Result` here, not `{Self}`",
    label = "pass the Result before calling `.err()`"
)]
pub trait ErValueExt {
    type Ok;
    type Err;

    /// Fix up a foreign error before it goes in the tree, like one that borrows your input, er can't keep that.
    /// Unlike `map_err` it won't compile on an `ErResult`, so you can't lose the tree by accident.
    ///
    /// ```rust,ignore
    /// ArrayString::<16>::try_from(name).er_fix(CapacityError::simplify).er(name.len())?; // The error borrows name
    /// client.get(url).send().await.er_fix(reqwest::Error::without_url).er(path)?;
    ///
    /// // The fixed error is still there for .er_with() to look at
    /// let response = request.send().await.er_fix(reqwest::Error::without_url)
    ///     .er_with(|err| (path, if err.is_timeout() { Outcome::Retry } else { Outcome::Failed }))?;
    /// ```
    #[inline]
    fn er_fix<E>(self, fix: impl FnOnce(Self::Err) -> E) -> Result<Self::Ok, E>
    where
        Self: Sized,
        Self::Err: fmt::Display, // Keeps trees out, they have no Display
    {
        match self.er_value_input() {
            Ok(value) => Ok(value),
            Err(error) => Err(fix(error)),
        }
    }

    /// For stuff that isn't an error, like `Err(85)`. You get the value, return fields or your finished error.
    ///
    /// ! WARNING ! This drops the old error, including any tree or report it carried.
    /// Use `.er()` or `.er_with()` to keep it.
    ///
    /// ```rust,ignore
    /// device_status().er_val(|v| v)?;
    /// ```
    #[inline]
    #[track_caller]
    fn er_val<A>(
        self,
        fields: impl ErValFields<Self::Err, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErResult<Self::Ok, A>
    where
        Self: Sized,
        A: Error + 'static,
    {
        match self.er_value_input() {
            Ok(value) => Ok(value),
            Err(value) => Err(ErTree::from_top(fields(value).er_into_error())),
        }
    }

    #[doc(hidden)]
    fn er_value_input(self) -> Result<Self::Ok, Self::Err>;
}

/// Collect successful values and add context to failures.
pub trait ErIteratorExt<Mode, Input = ()>: Sized {
    type Ok;
    type Err;

    /// Stop at the first error.
    #[track_caller]
    fn er_collect_until_err<C, A>(self, error: impl ErMake<A, Mode>) -> ErResult<C, A>
    where
        C: FromIterator<Self::Ok>, // Got `!`? Put `let _: Vec<_> =` in front
        A: Error + 'static,
        Self::Err: ErInput<Input>;

    /// Go through the whole iterator and keep every error, dropping the oks if anything fails.
    #[track_caller]
    fn er_collect_all<C, A>(self, error: impl ErMake<A, Mode>) -> ErResult<C, A>
    where
        C: FromIterator<Self::Ok>, // Got `!`? Put `let _: Vec<_> =` in front
        A: Error + 'static,
        Self::Err: ErInput<Input>;
}

/// For `.join()` and `catch_unwind`.
pub trait ErPanicExt<Mode> {
    type Ok;

    /// Like `.er()`, with the panic below your error.
    ///
    /// `reader.join().er_panic(name)?;`
    #[track_caller]
    fn er_panic<A>(self, error: impl ErMake<A, Mode>) -> ErResult<Self::Ok, A>
    where
        A: Error + 'static;
}

/// For when you only have the panic itself, like in a `match` or a panic hook.
pub trait ErPanicTextExt {
    /// `er_bail!(name, [panic.er_panic_text(), closed])` or `info.payload().er_panic_text()`
    fn er_panic_text(&self) -> String;
}

/// Print, unwrap, split or share a Result holding a tree, a Wrap or an error with saved reports.
pub trait ErPresentationExt<Kind = ()> {
    type Ok;
    type Err;

    /// Get the normal Er result back.
    #[track_caller]
    fn er_tree(self) -> ErResult<Self::Ok, Self::Err>;

    /// Use another line than where you called `.er()`, like your caller's in async code.
    ///
    /// `send(request).await.er(name).er_at(caller)?;`
    #[track_caller]
    fn er_at(self, location: ErSrcLocation) -> ErResult<Self::Ok, Self::Err>
    where
        Self: Sized,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_at(location)),
        }
    }

    /// The whole report as text, leaves Ok alone. Use `.er_split()` if your caller still needs to match on the error.
    ///
    /// `let report: Option<String> = save(path).er_report().err();`
    #[track_caller]
    fn er_report<Input>(self) -> Result<Self::Ok, String>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_report()),
        }
    }

    /// Save the failed tree as messages, leaves Ok alone.
    #[track_caller]
    fn er_snapshot<Input>(self) -> Result<Self::Ok, ErSnapshot>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_snapshot()),
        }
    }

    /// Return the top error with its whole report. Leaves Ok alone.
    ///
    /// In a function returning `Result<T, (MyErr, String)>` you can just do `fs::read(path).er(path)?`.
    /// The `?` already splits the tree for you.
    #[track_caller]
    fn er_split<Input>(self) -> Result<Self::Ok, (Self::Err, String)>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        self.er_split_with(identity)
    }

    /// On Err, give the top error and its report to the closure. Leaves Ok alone.
    #[track_caller]
    fn er_split_with<A, Input>(
        self,
        into: impl FnOnce((Self::Err, String)) -> A,
    ) -> Result<Self::Ok, A>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_split_with(into)),
        }
    }

    /// Share the failed tree so you can clone it and attach it below other errors. Leaves Ok alone.
    #[cfg(any(er_unsync, target_has_atomic = "ptr"))]
    #[track_caller]
    fn er_share(self) -> Result<Self::Ok, ErSharedTree<Self::Err>>
    where
        Self: Sized,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_share()),
        }
    }

    /// Get the Ok value, or panic with the whole report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_unwrap<Input>(self) -> Self::Ok
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        self.er_report().map_err(ReportText).unwrap()
    }

    /// Get the Ok value, or panic with your message and the whole report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_expect<Input>(self, message: &str) -> Self::Ok
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        self.er_report().map_err(ReportText).expect(message)
    }
}

/// Print or unwrap a Result holding a snapshot, or a library's `(Error, String)`.
pub trait ErSnapshotPresentationExt<Input = ()> {
    type Ok;

    /// The whole saved report as text, leaves Ok alone.
    fn er_report(self) -> Result<Self::Ok, String>;

    /// Get the saved entries back, leaves Ok alone.
    fn er_snapshot(self) -> Result<Self::Ok, ErSnapshot>;

    /// Get the Ok value, or panic with the whole saved report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_unwrap(self) -> Self::Ok
    where
        Self: Sized,
    {
        self.er_report().map_err(ReportText).unwrap()
    }

    /// Get the Ok value, or panic with your message and the whole saved report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_expect(self, message: &str) -> Self::Ok
    where
        Self: Sized,
    {
        self.er_report().map_err(ReportText).expect(message)
    }
}

/// Keep a library's error and report together when several places need the same failure.
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
pub trait ErShareReportExt<Input = ()> {
    type Shared;

    #[track_caller]
    fn er_share(self) -> Self::Shared;
}

/// Add context using a shared tree or a reference to it.
#[cfg(any(er_unsync, target_has_atomic = "ptr"))]
pub trait ErSharedTreeRefExt<E, Input = ()> {
    /// Build a new top from the whole shared tree and keep that tree as its cause.
    #[track_caller]
    fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<ErSharedTree<E>, Fields: ErIntoError<A, impl ErForm>>,
    ) -> ErTree<A>
    where
        A: Error + 'static;
}

/// Find concrete errors in a tree whose top is a boxed error.
pub trait ErBoxedTreeExt {
    /// Returns the first match, including the boxed top and native sources.
    fn er_find<T: Error + 'static>(&self) -> Option<&T>;

    /// Finds all the instances of an error type.
    fn er_find_all<T: Error + 'static>(&self) -> ErFindAll<'_, T>;

    /// True if this type is anywhere in the tree or its native sources.
    fn er_contains<T: Error + 'static>(&self) -> bool {
        self.er_find::<T>().is_some()
    }
}

/// Print or unwrap a Result that borrows a tree.
pub trait ErBorrowedPresentationExt<'a> {
    type Ok;
    type Err: 'a;

    /// Get the borrowed tree back, leaves Ok alone.
    fn er_tree(self) -> Result<Self::Ok, &'a ErTree<Self::Err>>;

    /// The whole report as text, leaves Ok alone.
    fn er_report<Input>(self) -> Result<Self::Ok, String>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_report()),
        }
    }

    /// Save the failed tree as messages, leaves Ok alone.
    fn er_snapshot<Input>(self) -> Result<Self::Ok, ErSnapshot>
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        match self.er_tree() {
            Ok(value) => Ok(value),
            Err(tree) => Err(tree.er_snapshot()),
        }
    }

    /// Get the Ok value, or panic with the whole report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_unwrap<Input>(self) -> Self::Ok
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        self.er_report().map_err(ReportText).unwrap()
    }

    /// Get the Ok value, or panic with your message and the whole report.
    ///
    /// # Panics
    /// Panics if the result is Err.
    #[track_caller]
    fn er_expect<Input>(self, message: &str) -> Self::Ok
    where
        Self: Sized,
        Self::Err: ErReportError<Input>,
    {
        self.er_report().map_err(ReportText).expect(message)
    }
}

/// Anything that can become a snapshot, a snapshot itself or a library's `(Error, String)`.
pub trait IntoErSnapshot<Input = ()> {
    /// Take the saved entries out. Borrowed snapshots copy their entries.
    fn into_er_snapshot(self) -> ErSnapshot;

    /// The report as text. A library's `(Error, String)` already has one, so you get that.
    #[doc(hidden)]
    fn into_er_report_text(self) -> String
    where
        Self: Sized,
    {
        self.into_er_snapshot().er_report()
    }

    #[doc(hidden)]
    fn into_er_report_with_saved(self, saved: &[&[ErSaved]]) -> String
    where
        Self: Sized,
    {
        append_saved_slices(self.into_er_report_text(), saved)
    }
}

/// Turn an Option or Result into `ErTest`.
pub trait ErTestExt<Input = ()> {
    type Ok;
    type Err;

    /// `None` fails with "Option was None" and this line.
    /// When you call another test helper, a plain `?` keeps its line and `.er_test()?` adds this one too.
    #[track_caller]
    fn er_test(self) -> ErTest<Self::Ok>
    where
        Self::Err: ErTestInput<Input>;
}

/// Turns an error or tree into a branch.
#[cfg_attr(
    not(er_unsync),
    diagnostic::on_unimplemented(
        message = "`{Self}` should own its data and be `Send + Sync` to go below another error",
        label = "if the top error holds an `Rc`, use `Arc` or er-unsync",
        note = "for a generic `E`, write `E: Error + Send + Sync + 'static`"
    )
)]
#[cfg_attr(
    er_unsync,
    diagnostic::on_unimplemented(
        message = "`{Self}` should own its data to go below another error",
        label = "use owned data, like a `String` instead of a `&str`",
        note = "for a generic `E`, write `E: Error + 'static`"
    )
)]
pub trait IntoErBranch<Input = ()> {
    #[doc(hidden)]
    const PLAIN: bool = false;
    #[doc(hidden)]
    const UNLOCKS: bool = false;
    type Error: ?Sized;

    /// Borrow the error, or the top if this is a tree.
    fn er_error(&self) -> &Self::Error;

    /// Move the error and its saved reports into a subtree.
    #[track_caller]
    fn into_er_branch(self) -> ErBranch;
}

/// Get the tree out of a tree or a Wrap.
pub trait IntoErTree {
    type Error;

    /// Take the tree out, keeping its errors and saved reports.
    #[track_caller]
    fn into_er_tree(self) -> ErTree<Self::Error>;

    /// Pull the tree out of a Wrap. Use it before `.er()` on a `std_error` one, or `.er_find()` finds the Wrap but not your error in it.
    #[track_caller]
    fn er_tree(self) -> ErTree<Self::Error>
    where
        Self: Sized,
    {
        self.into_er_tree()
    }

    /// Build the new top from fields taken from the old top.
    #[track_caller]
    fn er_with<A>(
        self,
        fields: impl ErWithFields<Self::Error, Fields: ErTreeContext<Self::Error, A, impl Sized>>,
    ) -> ErTree<A>
    where
        Self: Sized,
        A: Error + 'static,
    {
        self.into_er_tree().er_with(fields)
    }

    /// Like `.er_with()`, but borrows `&mut` so you can `.take()` fields out of the old top.
    #[track_caller]
    fn er_with_mut<A>(
        self,
        fields: impl ErWithMutFields<Self::Error, Fields: ErTreeContext<Self::Error, A, impl Sized>>,
    ) -> ErTree<A>
    where
        Self: Sized,
        A: Error + 'static,
    {
        self.into_er_tree().er_with_mut(fields)
    }

    /// Like `.er_with()`, but you get the whole tree in the closure.
    #[track_caller]
    fn er_with_tree<A>(
        self,
        fields: impl ErWithFields<
            ErTree<Self::Error>,
            Fields: ErTreeContext<Self::Error, A, impl Sized>,
        >,
    ) -> ErTree<A>
    where
        Self: Sized,
        A: Error + 'static,
    {
        self.into_er_tree().er_with_tree(fields)
    }

    /// Add an error or several failures below the current top. Successful Results are skipped.
    #[track_caller]
    fn er_add<Mode, Kind>(
        self,
        items: impl ErAggregateItems<Kind, Item: ErAllItem<Mode>>,
    ) -> ErTree<Self::Error>
    where
        Self: Sized,
    {
        self.into_er_tree().er_add(items)
    }

    /// Take the top error and its whole report out of the tree.
    #[must_use]
    #[track_caller]
    fn er_split<Input>(self) -> (Self::Error, String)
    where
        Self: Sized,
        Self::Error: ErReportError<Input>,
    {
        self.into_er_tree().er_split()
    }

    /// Give the top error and its report to the closure.
    #[track_caller]
    fn er_split_with<A, Input>(self, into: impl FnOnce((Self::Error, String)) -> A) -> A
    where
        Self: Sized,
        Self::Error: ErReportError<Input>,
    {
        self.into_er_tree().er_split_with(into)
    }
}

/// Save a report on a plain error, which makes it a tree.
pub trait ErSaveExt<Mode = ()>: Sized {
    type Output;

    /// `er_bail!(SyncErr::server(code).er_save("server", report))`
    #[track_caller]
    fn er_save(self, title: impl Into<String>, saved: impl ErSaveInput) -> Self::Output;
}

/// Save a report on a failed Result.
pub trait ErResultSaveExt<Mode = ()>: Sized {
    type Output;
    type Ok;

    /// Save a report from somewhere else, a snapshot or a stack trace. A closure, or a function like
    /// `Backtrace::force_capture`, only runs on failure. Put your own data like a path or status in fields on your error.
    ///
    /// `load(id).er(id).er_save("server", &response_report)?;`
    #[track_caller]
    fn er_save(
        self,
        title: impl Into<String>,
        saved: impl ErSaveInput,
    ) -> Result<Self::Ok, Self::Output>;
}
