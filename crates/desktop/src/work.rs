//! Work off the UI thread. Scans, database loads, Growth queries, Best XI solves and downloads run
//! on their own thread and report back as messages, so the window never waits.
//!
//! ```ignore
//! // One result:
//! work::blocking(move || datasets::load(&scans, &req)).map(Message::Loaded)
//! // Progress, then a result:
//! work::streaming(move |send| { for p in .. { send(Event::Progress(p)) } send(Event::Done(..)) }).map(Message::Scan)
//! ```

use iced::Task;
use iced::futures::channel::mpsc;

/// Run `f` on a new thread; the task yields its result.
pub fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    let (tx, rx) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            let _ = tx.unbounded_send(f());
        })
        .expect("could not start a worker thread");
    Task::stream(rx)
}

/// Run `f` on a new thread; every value it sends is yielded by the task, which ends when `f`
/// returns.
pub fn streaming<T: Send + 'static>(f: impl FnOnce(&(dyn Fn(T) + Sync)) + Send + 'static) -> Task<T> {
    let (tx, rx) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            let send = move |v: T| {
                let _ = tx.unbounded_send(v);
            };
            f(&send);
        })
        .expect("could not start a worker thread");
    Task::stream(rx)
}
