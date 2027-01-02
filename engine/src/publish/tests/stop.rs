//! Stops a publish partway, as if Ferry was closed at that moment.
use crate::R;
use std::{
    cell::{Cell, RefCell},
    io,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

thread_local! {
    /// How many more changes to let through. Nothing, if it's never stopped.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
    static OTHER: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static NO_LOCK: Cell<bool> = const { Cell::new(false) };
}
pub(crate) fn step() -> R<()> {
    match LEFT.get() {
        Some(0) => match OTHER.take() {
            Some(other) => {
                LEFT.set(None);
                other();
                Ok(())
            }
            None => Err("Stopped here".into()),
        },
        left => {
            LEFT.set(left.map(|n| n - 1));
            Ok(())
        }
    }
}
pub(crate) fn lock() -> io::Result<()> {
    if NO_LOCK.get() { Err(io::ErrorKind::Unsupported.into()) } else { Ok(()) }
}
/// Does something else when it's made this many changes, as if another computer got there first.
pub(super) fn meanwhile<T>(n: usize, other: impl FnOnce() + 'static, run: impl FnOnce() -> T) -> T {
    LEFT.set(Some(n));
    OTHER.set(Some(Box::new(other)));
    let done = run();
    LEFT.set(None);
    OTHER.set(None);
    done
}
/// Runs this for every place there is to stop, a few at a time. `all` is how many changes there are if nothing stops it.
pub(super) fn everywhere(all: usize, run: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let some = || {
        while let Some(n) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|n| *n <= all) {
            run(n);
        }
    };
    thread::scope(|threads| (0..8).for_each(|_| drop(threads.spawn(some))));
}
/// How many changes it makes if nothing stops it.
pub(super) fn count<T>(run: impl FnOnce() -> T) -> usize {
    LEFT.set(Some(usize::MAX));
    run();
    usize::MAX - LEFT.take().unwrap()
}
/// Lets this many changes through while it runs, and then none.
pub(super) fn after<T>(n: usize, run: impl FnOnce() -> T) -> T {
    LEFT.set(Some(n));
    let done = run();
    LEFT.set(None);
    done
}
pub(super) fn without_a_lock<T>(run: impl FnOnce() -> T) -> T {
    NO_LOCK.set(true);
    let done = run();
    NO_LOCK.set(false);
    done
}
