//! Bounded parallel work with deterministic, ordered output.
use std::{sync::mpsc::sync_channel, thread};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Workers(u8);

impl Default for Workers {
    fn default() -> Self {
        Self(1)
    }
}

impl Workers {
    pub(crate) fn count(self) -> usize {
        usize::from(self.0)
    }

    // For tables that must stay resident, fill independent slots in
    // completion order and read them back by index after joining.
    pub(crate) fn table<T: Send + Sync>(
        self,
        count: usize,
        compute: impl Fn(usize) -> T + Sync,
    ) -> Result<Vec<T>, String> {
        use std::sync::OnceLock;
        if self.0 == 1 || count < 2 {
            return Ok((0..count).map(compute).collect());
        }
        let slots: Vec<_> = (0..count).map(|_| OnceLock::new()).collect();
        self.for_each(count, |i| {
            slots[i].get_or_init(|| compute(i));
        })?;
        Ok(slots
            .into_iter()
            .map(|slot| slot.into_inner().unwrap())
            .collect())
    }

    // Take the next unclaimed index as soon as a worker finishes. Jobs
    // may wait for lower indices, so never assign work out of order.
    pub(crate) fn for_each(
        self,
        count: usize,
        compute: impl Fn(usize) + Sync,
    ) -> Result<(), String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let n = usize::from(self.0).min(count);
        if n < 2 {
            (0..count).for_each(compute);
            return Ok(());
        }
        let next = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..n {
                thread::Builder::new()
                    .spawn_scoped(scope, || {
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            if i >= count {
                                break;
                            }
                            compute(i);
                        }
                    })
                    .map_err(|e| format!("cannot start compiler worker: {e}"))?;
            }
            Ok(())
        })
    }

    pub fn new(count: usize) -> Result<Self, String> {
        if !(1..=16).contains(&count) {
            return Err("expected -threads count from 1 to 16".into());
        }
        Ok(Self(count as u8))
    }

    // Each worker can queue `ahead` results while computing one more.
    // Dropping receivers on an error wakes blocked senders before joining.
    pub(crate) fn ordered<T: Send>(
        self,
        count: usize,
        ahead: usize,
        compute: impl Fn(usize) -> Result<T, String> + Sync,
        mut publish: impl FnMut(usize, T) -> Result<(), String>,
    ) -> Result<(), String> {
        let n = usize::from(self.0).min(count);
        if n < 2 {
            for i in 0..count {
                publish(i, compute(i)?)?;
            }
            return Ok(());
        }
        thread::scope(|scope| {
            let mut receivers = Vec::with_capacity(n);
            for worker in 0..n {
                let (send, recv) = sync_channel(ahead);
                let compute = &compute;
                thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        for i in (worker..count).step_by(n) {
                            if send.send(compute(i)).is_err() {
                                break;
                            }
                        }
                    })
                    .map_err(|e| format!("cannot start compiler worker: {e}"))?;
                receivers.push(recv);
            }
            for i in 0..count {
                let result = receivers[i % n]
                    .recv()
                    .map_err(|_| "compiler worker stopped")??;
                publish(i, result)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_keeps_job_indices_across_worker_counts() {
        for n in [1, 4, 16] {
            for count in [0, 1, 17, 257] {
                let jobs = Workers::new(n).unwrap().table(count, |i| i).unwrap();
                assert!(jobs.into_iter().eq(0..count));
            }
        }
    }

    #[test]
    fn stops_on_first_ordered_error() {
        let mut seen = Vec::new();
        let err = Workers::new(4)
            .unwrap()
            .ordered(
                100,
                3,
                |i| if i >= 6 { Err(i.to_string()) } else { Ok(i) },
                |_, i| {
                    seen.push(i);
                    Ok(())
                },
            )
            .unwrap_err();
        assert_eq!(err, "6");
        assert_eq!(seen, [0, 1, 2, 3, 4, 5]);
    }
}
