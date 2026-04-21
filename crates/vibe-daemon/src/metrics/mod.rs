//! Metrics computation helpers. Pure functions — no state, easy to test.
//! Ring buffer manipulation and rate-limit parsing live here.

pub mod status_poll;

use std::collections::VecDeque;
use vibe_core::TokenSample;

/// Evict samples older than `window_ms` from the front of the ring.
/// Also caps ring at 60 entries (1 per second for 60s window).
pub fn evict_old_samples(ring: &mut VecDeque<TokenSample>, now_ms: u64, window_ms: u64) {
    while ring
        .front()
        .is_some_and(|s| now_ms.saturating_sub(s.t_ms) > window_ms)
    {
        ring.pop_front();
    }
    // Safety cap: never keep more than 60 samples regardless of timing
    while ring.len() > 60 {
        ring.pop_front();
    }
}

/// Compute tokens/min from the ring buffer.
/// Sums output_tokens across all samples (rolling 60s window assumed already evicted).
/// Returns 0 if ring is empty.
pub fn compute_tokens_per_min(ring: &VecDeque<TokenSample>) -> u32 {
    ring.iter().map(|s| s.output).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(t_ms: u64, output: u32) -> TokenSample {
        TokenSample {
            t_ms,
            input: 0,
            output,
            cache_creation: 0,
            cache_read: 0,
        }
    }

    #[test]
    fn compute_tokens_per_min_empty_ring() {
        let ring = VecDeque::new();
        assert_eq!(compute_tokens_per_min(&ring), 0);
    }

    #[test]
    fn compute_tokens_per_min_sums_output() {
        let mut ring = VecDeque::new();
        ring.push_back(sample(1000, 50));
        ring.push_back(sample(2000, 75));
        ring.push_back(sample(3000, 25));
        assert_eq!(compute_tokens_per_min(&ring), 150);
    }

    #[test]
    fn evict_removes_old_samples() {
        let mut ring = VecDeque::new();
        ring.push_back(sample(0, 100)); // old: 61s ago
        ring.push_back(sample(30_000, 50)); // old: 31s ago (outside 30s but test uses 60s)
        ring.push_back(sample(59_000, 25)); // recent: 1s ago
        ring.push_back(sample(60_000, 10)); // recent: now

        let now_ms = 61_000u64;
        evict_old_samples(&mut ring, now_ms, 60_000);

        // t=0 is > 60s ago: evicted. t=30_000 is 31s ago: kept.
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.front().unwrap().t_ms, 30_000);
    }

    #[test]
    fn evict_clears_entire_ring_when_all_old() {
        let mut ring = VecDeque::new();
        ring.push_back(sample(0, 10));
        ring.push_back(sample(1000, 20));

        evict_old_samples(&mut ring, 120_000, 60_000);
        assert!(ring.is_empty());
    }

    #[test]
    fn evict_caps_at_60_samples() {
        let mut ring = VecDeque::new();
        // Push 70 samples, all recent (within 60s window)
        for i in 0u64..70 {
            ring.push_back(sample(60_000 + i * 10, 1));
        }
        evict_old_samples(&mut ring, 60_000 + 70 * 10, 60_000);
        assert!(
            ring.len() <= 60,
            "ring must be capped at 60: got {}",
            ring.len()
        );
    }
}
