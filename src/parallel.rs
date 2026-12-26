use std::any::Any;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Type-erased closure entry point stored in `Shared` for the duration of one job.
///
/// SAFETY: callers must pass the same `F` pointer that was erased by
/// `WorkerPool::execute_with_workers`; the pool keeps `F` alive until every
/// worker has acknowledged completion.
type JobFn = unsafe fn(*const (), usize);

#[repr(align(64))]
struct CachePadded<T>(T);

struct ParkState {
    main_thread: std::thread::Thread,
}

struct Shared {
    generation: CachePadded<AtomicU64>,
    remaining: CachePadded<AtomicUsize>,
    parked: CachePadded<AtomicUsize>,
    job_func: AtomicUsize,
    job_ctx: AtomicUsize,
    job_workers: AtomicUsize,
    has_panic: AtomicBool,
    shutdown: AtomicBool,
    panic_payload: Mutex<Option<Box<dyn Any + Send>>>,
    park: Mutex<ParkState>,
    work: Condvar,
}

pub struct WorkerPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    total: usize,
    // Each generation borrows one stack closure until the barrier completes.
    // Sharing this pool between submitters could overwrite that live pointer.
    // Cell makes the handle Send but not Sync, while Shared stays thread-safe.
    submitter: std::cell::Cell<thread::ThreadId>,
}

// How many pause/spin iterations a worker busy-waits for the next job before
// parking on the condvar. Frame pipelines submit several short jobs back to
// back, so keeping workers warm avoids paying OS wakeup latency per barrier.
const WORKER_SPIN_ITERS: u32 = 4096;
const MAIN_SPIN_ITERS: u32 = 4096;
const PARK_TIMEOUT: Duration = Duration::from_millis(2);

impl WorkerPool {
    pub fn new(total: usize) -> Self {
        let total = total.max(1);
        let shared = Arc::new(Shared {
            generation: CachePadded(AtomicU64::new(0)),
            remaining: CachePadded(AtomicUsize::new(0)),
            parked: CachePadded(AtomicUsize::new(0)),
            job_func: AtomicUsize::new(0),
            job_ctx: AtomicUsize::new(0),
            job_workers: AtomicUsize::new(0),
            has_panic: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            panic_payload: Mutex::new(None),
            park: Mutex::new(ParkState {
                main_thread: thread::current(),
            }),
            work: Condvar::new(),
        });
        let mut workers = Vec::with_capacity(total.saturating_sub(1));
        for worker_index in 1..total {
            let shared = Arc::clone(&shared);
            workers.push(
                thread::Builder::new()
                    .name(format!("octopus-worker-{worker_index}"))
                    .spawn(move || worker_main(shared, worker_index))
                    .expect("failed to spawn render worker"),
            );
        }
        Self {
            shared,
            workers,
            total,
            submitter: std::cell::Cell::new(thread::current().id()),
        }
    }

    pub fn execute<F>(&self, task: F)
    where
        F: Fn(usize) + Sync,
    {
        self.execute_with_workers(self.total, task);
    }

    pub fn execute_with_workers<F>(&self, workers: usize, task: F)
    where
        F: Fn(usize) + Sync,
    {
        let workers = workers.clamp(1, self.total);
        if self.total == 1 || workers == 1 {
            task(0);
            return;
        }
        let current = thread::current();
        if self.submitter.replace(current.id()) != current.id() {
            let mut park = self.shared.park.lock().unwrap_or_else(|e| e.into_inner());
            park.main_thread = current;
        }
        let job = Job {
            func: invoke::<F>,
            ctx: (&task as *const F).cast(),
        };
        self.shared
            .job_func
            .store(job.func as usize, Ordering::Relaxed);
        self.shared
            .job_ctx
            .store(job.ctx as usize, Ordering::Relaxed);
        self.shared.job_workers.store(workers, Ordering::Relaxed);
        self.shared
            .remaining
            .0
            .store(self.total - 1, Ordering::Relaxed);
        self.shared.has_panic.store(false, Ordering::Relaxed);
        self.shared.generation.0.fetch_add(1, Ordering::SeqCst);
        if self.shared.parked.0.load(Ordering::SeqCst) > 0 {
            let _guard = self.shared.park.lock().unwrap_or_else(|e| e.into_inner());
            self.shared.work.notify_all();
        }

        let main_result = catch_unwind(AssertUnwindSafe(|| task(0)));
        let mut spins = 0u32;
        while self.shared.remaining.0.load(Ordering::Acquire) != 0 {
            if spins < MAIN_SPIN_ITERS {
                std::hint::spin_loop();
                spins += 1;
            } else {
                thread::park_timeout(PARK_TIMEOUT);
            }
        }
        let worker_panic = if self.shared.has_panic.load(Ordering::Acquire) {
            self.shared
                .panic_payload
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
        } else {
            None
        };

        if let Err(payload) = main_result {
            resume_unwind(payload);
        }
        if let Some(payload) = worker_panic {
            resume_unwind(payload);
        }
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        let guard = self.shared.park.lock().unwrap_or_else(|e| e.into_inner());
        self.shared.work.notify_all();
        drop(guard);
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[derive(Clone, Copy)]
struct Job {
    func: JobFn,
    ctx: *const (),
}

/// # Safety
///
/// `ctx` must point to a live `F` for the whole duration of the job. The pool
/// guarantees this by blocking in `execute_with_workers` until `remaining`
/// reaches zero, and only publishes `ctx` before incrementing `generation`.
unsafe fn invoke<F: Fn(usize) + Sync>(ctx: *const (), worker_index: usize) {
    // SAFETY: the caller (worker_main via the erased JobFn) upholds the
    // lifetime guarantee documented above, and F: Sync allows shared access
    // from all participating worker threads.
    let task = unsafe { &*ctx.cast::<F>() };
    task(worker_index);
}

fn wait_for_job(shared: &Shared, seen: &mut u64, park_immediately: bool) -> Option<u64> {
    let mut spins = if park_immediately {
        WORKER_SPIN_ITERS
    } else {
        0
    };
    loop {
        if shared.shutdown.load(Ordering::Acquire) {
            return None;
        }
        let generation = shared.generation.0.load(Ordering::Acquire);
        if generation != *seen {
            *seen = generation;
            return Some(generation);
        }
        if spins < WORKER_SPIN_ITERS {
            std::hint::spin_loop();
            spins += 1;
            continue;
        }
        let mut guard = shared.park.lock().unwrap_or_else(|e| e.into_inner());
        shared.parked.0.fetch_add(1, Ordering::SeqCst);
        while shared.generation.0.load(Ordering::SeqCst) == *seen
            && !shared.shutdown.load(Ordering::SeqCst)
        {
            guard = shared.work.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        shared.parked.0.fetch_sub(1, Ordering::SeqCst);
        drop(guard);
        spins = 0;
    }
}

fn worker_main(shared: Arc<Shared>, worker_index: usize) {
    let mut seen = 0u64;
    let mut park_immediately = false;
    while let Some(generation) = wait_for_job(&shared, &mut seen, park_immediately) {
        let func = shared.job_func.load(Ordering::Relaxed);
        let ctx = shared.job_ctx.load(Ordering::Relaxed);
        let workers = shared.job_workers.load(Ordering::Relaxed);
        let active = worker_index < workers;
        if active {
            // SAFETY: `func`/`ctx` were stored by execute_with_workers before
            // its SeqCst generation publish, which this worker observed with
            // Acquire ordering. `func` is the monomorphized `invoke::<F>` for
            // the same F as `ctx`, and the main thread cannot return from
            // execute_with_workers (dropping F) until this worker decrements
            // `remaining` below after the call returns or unwinds.
            let result = catch_unwind(AssertUnwindSafe(|| unsafe {
                let func: JobFn = std::mem::transmute::<usize, JobFn>(func);
                func(ctx as *const (), worker_index);
            }));
            if let Err(payload) = result {
                if !shared.has_panic.swap(true, Ordering::AcqRel) {
                    *shared
                        .panic_payload
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(payload);
                }
            }
        }
        // Publish completion only after `seen` is updated so a new generation
        // published immediately after the barrier is never mistaken for this one.
        seen = generation;
        let before = shared.remaining.0.fetch_sub(1, Ordering::AcqRel);
        if before == 1 {
            let main_thread = shared
                .park
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .main_thread
                .clone();
            main_thread.unpark();
        }
        park_immediately = !active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn every_worker_runs_each_job_once() {
        let pool = WorkerPool::new(4);
        let calls = AtomicUsize::new(0);
        let seen = AtomicUsize::new(0);
        for _ in 0..8 {
            pool.execute(|index| {
                calls.fetch_add(1, Ordering::Relaxed);
                seen.fetch_or(1 << index, Ordering::Relaxed);
            });
            assert_eq!(calls.load(Ordering::Relaxed), 4);
            assert_eq!(seen.load(Ordering::Relaxed), 0b1111);
            calls.store(0, Ordering::Relaxed);
            seen.store(0, Ordering::Relaxed);
        }
    }

    #[test]
    fn worker_panics_propagate_and_pool_recovers() {
        let pool = WorkerPool::new(4);
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
            pool.execute(|index| {
                if index == 2 {
                    panic!("boom");
                }
            });
        }));
        assert!(result.is_err());
        let seen = AtomicUsize::new(0);
        pool.execute(|index| {
            seen.fetch_or(1 << index, Ordering::Relaxed);
        });
        assert_eq!(seen.load(Ordering::Relaxed), 0b1111);
    }

    #[test]
    fn parked_workers_wake_for_later_jobs() {
        let pool = WorkerPool::new(4);
        let seen = AtomicUsize::new(0);
        pool.execute(|index| {
            seen.fetch_or(1 << index, Ordering::Relaxed);
        });
        assert_eq!(seen.load(Ordering::Relaxed), 0b1111);
        std::thread::sleep(Duration::from_millis(20));
        seen.store(0, Ordering::Relaxed);
        pool.execute(|index| {
            seen.fetch_or(1 << index, Ordering::Relaxed);
        });
        assert_eq!(seen.load(Ordering::Relaxed), 0b1111);
    }

    #[test]
    fn stress_barriers_publish_every_worker_write() {
        let threads = 8;
        let pool = WorkerPool::new(threads);
        let slots: Vec<AtomicUsize> = (0..threads).map(|_| AtomicUsize::new(0)).collect();
        for round in 1..=2000usize {
            pool.execute(|index| {
                for _ in 0..32 {
                    std::hint::spin_loop();
                }
                slots[index].store(round * threads + index, Ordering::Release);
            });
            for (index, slot) in slots.iter().enumerate() {
                assert_eq!(
                    slot.load(Ordering::Acquire),
                    round * threads + index,
                    "round {round} worker {index}"
                );
            }
        }
    }

    #[test]
    fn limited_jobs_run_selected_workers_and_stay_synchronised() {
        let pool = WorkerPool::new(8);
        for _ in 0..32 {
            let seen = AtomicUsize::new(0);
            pool.execute_with_workers(4, |index| {
                seen.fetch_or(1 << index, Ordering::Relaxed);
            });
            assert_eq!(seen.load(Ordering::Relaxed), 0b1111);
        }
        let seen = AtomicUsize::new(0);
        pool.execute(|index| {
            seen.fetch_or(1 << index, Ordering::Relaxed);
        });
        assert_eq!(seen.load(Ordering::Relaxed), 0b1111_1111);
    }
}
