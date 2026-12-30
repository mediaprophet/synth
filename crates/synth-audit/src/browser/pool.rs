// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Bounded, joined worker pool used for CDP `Fetch.requestPaused` handlers and
//! static HTTP server connections so traffic spikes never spawn unbounded OS threads.

use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};

type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct WorkerPool {
    tx: Option<mpsc::SyncSender<Job>>,
    workers: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    /// Create a worker pool with `worker_count` threads and a bounded job queue.
    pub fn new(name_prefix: &str, worker_count: usize, queue_capacity: usize) -> Self {
        let count = worker_count.max(1);
        let cap = queue_capacity.max(count);
        let (tx, rx) = mpsc::sync_channel::<Job>(cap);
        let rx = Arc::new(Mutex::new(rx));
        let mut workers = Vec::with_capacity(count);
        for idx in 0..count {
            let rx_c = Arc::clone(&rx);
            let name = format!("{name_prefix}-{idx}");
            let handle = thread::Builder::new()
                .name(name)
                .spawn(move || loop {
                    let job = {
                        let Ok(guard) = rx_c.lock() else {
                            break;
                        };
                        guard.recv()
                    };
                    match job {
                        Ok(f) => f(),
                        Err(_) => break,
                    }
                })
                .expect("failed to spawn worker pool thread");
            workers.push(handle);
        }
        Self {
            tx: Some(tx),
            workers,
        }
    }

    /// Submit a job, blocking if the bounded queue is full. Returns `false` if shut down.
    pub fn execute<F>(&self, job: F) -> bool
    where
        F: FnOnce() + Send + 'static,
    {
        match &self.tx {
            Some(tx) => tx.send(Box::new(job)).is_ok(),
            None => false,
        }
    }

    /// Try submitting a job without blocking. Returns `false` if full or shut down.
    pub fn try_execute<F>(&self, job: F) -> bool
    where
        F: FnOnce() + Send + 'static,
    {
        match &self.tx {
            Some(tx) => tx.try_send(Box::new(job)).is_ok(),
            None => false,
        }
    }

    /// Drop the sender so workers exit after finishing queued work, then join all threads.
    pub fn shutdown(&mut self) {
        self.tx.take();
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn worker_pool_processes_200_jobs_with_bounded_threads_and_joins() {
        let mut pool = WorkerPool::new("test-pool", 8, 64);
        let done = Arc::new(AtomicUsize::new(0));
        for _ in 0..200 {
            let d = Arc::clone(&done);
            assert!(pool.execute(move || {
                d.fetch_add(1, Ordering::Relaxed);
            }));
        }
        pool.shutdown();
        assert_eq!(done.load(Ordering::Relaxed), 200);
        assert!(!pool.execute(|| {}));
    }
}
