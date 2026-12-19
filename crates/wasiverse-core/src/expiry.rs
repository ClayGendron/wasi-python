#![forbid(unsafe_code)]
//! The process's one timer for sessions: the queue of open sessions by the moment each is due to
//! end by its idle time or lifetime, and the thread that ends each at that moment.
//!
//! The thread starts when the first session is queued and leaves when none is left. Both happen
//! under the queue's lock: the thread sees the queue empty, clears its flag and returns under the
//! lock, and a queuing call that finds the flag clear sets it and starts a thread, so the two
//! cannot both decide that no thread is needed.
//!
//! The thread holds nothing alive and frees outside every lock. For each entry due it takes the
//! entry off and lets the queue's lock go; it holds a session only by a weak reference, and a
//! session that is gone is skipped. It only tries a session's lock, never waits for it: a session
//! whose lock is held is queued again a second later. Under that lock the machine either ends the
//! session and hands back what it held, or says when it is due; the thread drops what it was
//! handed once the lock is let go. It never runs the program's code or the caller's.
//!
//! A forked child never touches a queue: the parent's thread may have held its lock at the fork.
//! Every path first compares the process id with the queue's own, which reads no lock.

use crate::platform::current_pid;
use crate::process::process;
use crate::session::{Expired, SharedSession};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, Weak};
use std::time::{Duration, Instant};

/// How long a session whose lock was held waits before the timer looks at it again.
pub const RETRY_HELD: Duration = Duration::from_secs(1);

/// The sessions a timer watches, by the moment each is due.
pub struct Expiry {
    /// The process the queue serves; in any other process, a forked child, it is never touched.
    pid: u32,
    /// A queue a test sweeps by hand: no thread is started for it.
    manual: bool,
    next_number: AtomicU64,
    state: Mutex<Queue>,
    wake: Condvar,
}

#[derive(Default)]
struct Queue {
    by_due: BTreeMap<(Instant, u64), Weak<SharedSession>>,
    due_of: HashMap<u64, Instant>,
    /// A thread is running for this queue.
    running: bool,
    /// The process that started the running thread.
    thread_pid: u32,
}

impl Queue {
    fn remove(&mut self, number: u64) {
        if let Some(due) = self.due_of.remove(&number) {
            self.by_due.remove(&(due, number));
        }
    }

    fn insert(&mut self, number: u64, due: Instant, session: Weak<SharedSession>) {
        self.remove(number);
        self.by_due.insert((due, number), session);
        self.due_of.insert(number, due);
    }

    /// The first entry due at `now`, taken off the queue.
    fn take_due(&mut self, now: Instant) -> Option<(u64, Weak<SharedSession>)> {
        let (&(due, number), _) = self.by_due.first_key_value()?;
        if due > now {
            return None;
        }
        let session = self.by_due.remove(&(due, number))?;
        self.due_of.remove(&number);
        Some((number, session))
    }
}

impl Expiry {
    fn with_pid(pid: u32, manual: bool) -> Self {
        Self {
            pid,
            manual,
            next_number: AtomicU64::new(1),
            state: Mutex::new(Queue::default()),
            wake: Condvar::new(),
        }
    }

    /// The process's queue, whose thread starts at its first session.
    pub(crate) fn for_process() -> Arc<Self> {
        Arc::new(Self::with_pid(current_pid(), false))
    }

    /// A queue of the caller's own that no thread watches: the caller sweeps it with
    /// [`Expiry::sweep`] at moments of its choosing.
    pub fn manual() -> Arc<Self> {
        Arc::new(Self::with_pid(current_pid(), true))
    }

    /// A number no other session of this queue has.
    pub(crate) fn next_number(&self) -> u64 {
        self.next_number.fetch_add(1, Ordering::Relaxed)
    }

    /// Whether this process may touch the queue: never in a forked child.
    fn serves_this_process(&self) -> bool {
        self.pid == current_pid() && process().check_not_forked().is_ok()
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queue session `number` at `due`, in place of any earlier entry of it, and start the
    /// thread if none is running. Returns why a thread could not start; the caller warns of it
    /// once it holds no lock, and its sessions then end at their next use.
    pub(crate) fn queue(
        self: &Arc<Self>,
        number: u64,
        due: Instant,
        session: Weak<SharedSession>,
    ) -> Result<(), String> {
        if !self.serves_this_process() {
            return Ok(());
        }
        let mut queue = self.lock();
        queue.insert(number, due, session);
        self.wake.notify_all();
        let pid = current_pid();
        if self.manual || (queue.running && queue.thread_pid == pid) {
            return Ok(());
        }
        let timer = Arc::clone(self);
        let started = std::thread::Builder::new()
            .name("wasiverse-session-timer".to_string())
            .spawn(move || timer.run());
        match started {
            Ok(_) => {
                queue.running = true;
                queue.thread_pid = pid;
                Ok(())
            }
            Err(e) => Err(format!(
                "the session timer could not start ({e}); an idle session ends at its next use"
            )),
        }
    }

    /// Take session `number` off the queue.
    pub(crate) fn dequeue(&self, number: u64) {
        if self.serves_this_process() {
            self.lock().remove(number);
        }
    }

    /// When session `number` is queued to be looked at, or `None` when it is not queued.
    pub fn due_of(&self, number: u64) -> Option<Instant> {
        if !self.serves_this_process() {
            return None;
        }
        self.lock().due_of.get(&number).copied()
    }

    /// How many sessions are queued.
    pub fn len(&self) -> usize {
        if !self.serves_this_process() {
            return 0;
        }
        self.lock().by_due.len()
    }

    /// Whether no session is queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Look at every session due at `now`, as the thread does, and return how many ended.
    pub fn sweep(self: &Arc<Self>, now: Instant) -> usize {
        if !self.serves_this_process() {
            return 0;
        }
        let mut ended = 0;
        loop {
            let Some((number, session)) = self.lock().take_due(now) else {
                return ended;
            };
            ended += usize::from(self.look_at(number, session, now));
        }
    }

    /// The thread: end each session at its due time, and leave once none is queued.
    fn run(self: Arc<Self>) {
        let _running = Running(&self);
        let mut queue = self.lock();
        loop {
            let now = Instant::now();
            if let Some((number, session)) = queue.take_due(now) {
                drop(queue);
                self.look_at(number, session, now);
                queue = self.lock();
                continue;
            }
            let Some(&(due, _)) = queue.by_due.keys().next() else {
                queue.running = false;
                return;
            };
            let wait = due.saturating_duration_since(now);
            queue = self
                .wake
                .wait_timeout(queue, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Look at one session taken off the queue, holding no lock of the queue's. Returns whether
    /// it ended.
    fn look_at(self: &Arc<Self>, number: u64, session: Weak<SharedSession>, now: Instant) -> bool {
        let Some(shared) = session.upgrade() else {
            return false;
        };
        let expired = match shared.machine.try_lock() {
            Ok(mut machine) => shared.expire(&mut machine, now),
            Err(TryLockError::Poisoned(poisoned)) => shared.expire(&mut poisoned.into_inner(), now),
            Err(TryLockError::WouldBlock) => {
                let _ = self.queue(number, now + RETRY_HELD, session);
                return false;
            }
        };
        match expired {
            Expired::Ended(released) => {
                shared.free(released);
                true
            }
            Expired::NotYet(due) => {
                let _ = self.queue(number, due, session);
                false
            }
            Expired::Off => false,
        }
    }
}

/// Held by the thread while it runs. A thread that panics clears the flag as it unwinds, so the
/// next queuing call starts another, and warns once no lock is held.
struct Running<'a>(&'a Expiry);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        self.0.lock().running = false;
        process().emit_warning(
            "session",
            "the session timer stopped on a panic; the next session queued starts it again",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_thread_that_panics_clears_the_running_flag() {
        let queue = Arc::new(Expiry::with_pid(current_pid(), true));
        queue.lock().running = true;
        let held = Arc::clone(&queue);
        let died = std::thread::spawn(move || {
            let _running = Running(&held);
            panic!("a panic in the timer's thread");
        })
        .join();
        assert!(died.is_err());
        assert!(
            !queue.lock().running,
            "the next queuing call starts a thread"
        );
    }

    #[test]
    fn a_queue_of_another_process_starts_no_thread_and_takes_no_lock() {
        let other = Arc::new(Expiry::with_pid(current_pid().wrapping_add(1), false));
        let held = other.state.lock().unwrap();
        let (done, seen) = mpsc::channel();
        let queue = Arc::clone(&other);
        std::thread::spawn(move || {
            let due = Instant::now();
            let queued = queue.queue(1, due, Weak::new());
            queue.dequeue(1);
            let swept = queue.sweep(due);
            let _ = done.send((queued, swept, queue.due_of(1), queue.len()));
        });
        // The backstop fails the test by name: a call that took the lock would wait here.
        let answered = seen.recv_timeout(Duration::from_secs(60));
        assert_eq!(
            answered,
            Ok((Ok(()), 0, None, 0)),
            "every call returns while this test holds the queue's lock"
        );
        assert!(!held.running, "no thread was started");
        assert!(held.by_due.is_empty());
    }
}
