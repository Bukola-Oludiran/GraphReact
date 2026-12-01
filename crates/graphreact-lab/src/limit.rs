//! The limit on calls in flight.
//!
//! One number for a kernel, set by the host, counted over every node and
//! every adapter that is given the same [`InFlight`]. A call that finds
//! no place free waits for one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many calls may be out at once, shared by whatever is given a
/// clone of it.
#[derive(Debug, Clone)]
pub struct InFlight {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    limit: usize,
    places: Arc<Semaphore>,
    now: AtomicUsize,
    most: AtomicUsize,
}

impl InFlight {
    /// At most `limit` calls at once. Less than one is taken as one.
    #[must_use]
    pub fn new(limit: usize) -> Self {
        let limit = limit.max(1);
        Self {
            inner: Arc::new(Inner {
                limit,
                places: Arc::new(Semaphore::new(limit)),
                now: AtomicUsize::new(0),
                most: AtomicUsize::new(0),
            }),
        }
    }

    #[must_use]
    pub fn limit(&self) -> usize {
        self.inner.limit
    }

    /// How many calls hold a place this moment.
    #[must_use]
    pub fn now(&self) -> usize {
        self.inner.now.load(Ordering::SeqCst)
    }

    /// The most calls that have held a place at once.
    #[must_use]
    pub fn most_at_once(&self) -> usize {
        self.inner.most.load(Ordering::SeqCst)
    }

    /// Wait for a place and take it. The place is given back when the
    /// value is dropped, however the call ends.
    pub async fn place(&self) -> Place {
        let permit = Arc::clone(&self.inner.places)
            .acquire_owned()
            .await
            .expect("the places are never closed");
        let now = self.inner.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.inner.most.fetch_max(now, Ordering::SeqCst);
        Place {
            inner: Arc::clone(&self.inner),
            _permit: permit,
        }
    }
}

/// One place among the calls in flight.
#[derive(Debug)]
pub struct Place {
    inner: Arc<Inner>,
    _permit: OwnedSemaphorePermit,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.inner.now.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_limit_below_one_is_one() {
        assert_eq!(InFlight::new(0).limit(), 1);
        assert_eq!(InFlight::new(3).limit(), 3);
    }

    #[tokio::test]
    async fn no_more_than_the_limit_hold_a_place_and_the_rest_wait() {
        let limit = InFlight::new(2);
        let first = limit.place().await;
        let _second = limit.place().await;
        assert_eq!(limit.now(), 2);
        // A third waits.
        let waiting = tokio::spawn({
            let limit = limit.clone();
            async move { limit.place().await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!waiting.is_finished());
        assert_eq!(limit.now(), 2);
        // Giving a place back lets it in.
        drop(first);
        let third = tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .expect("the waiting call was let in")
            .unwrap();
        assert_eq!(limit.now(), 2);
        assert_eq!(limit.most_at_once(), 2);
        drop(third);
        assert_eq!(limit.now(), 1);
    }

    #[tokio::test]
    async fn a_call_that_stops_waiting_takes_no_place() {
        let limit = InFlight::new(1);
        let held = limit.place().await;
        let waiting = tokio::spawn({
            let limit = limit.clone();
            async move { limit.place().await }
        });
        tokio::time::sleep(Duration::from_millis(20)).await;
        waiting.abort();
        let _ = waiting.await;
        drop(held);
        // The place the aborted call was waiting for is free.
        let _again = tokio::time::timeout(Duration::from_secs(5), limit.place())
            .await
            .expect("a place is free");
        assert_eq!(limit.now(), 1);
        assert_eq!(limit.most_at_once(), 1);
    }
}
