//! Hybrid logical clock used to order edits across devices (last-writer-wins).
//!
//! Text form `ms13-ctr4-dev8`: 13-digit Unix milliseconds, 4 hex digits of
//! counter, 8 characters of device id. Plain string comparison orders it.

/// The smallest clock value; used before the first write.
pub const ZERO: &str = "0000000000000-0000-00000000";

fn parse(hlc: &str) -> (u64, u32) {
    let mut parts = hlc.split('-');
    let ms = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let counter = parts
        .next()
        .and_then(|p| u32::from_str_radix(p, 16).ok())
        .unwrap_or(0);
    (ms, counter)
}

fn format(ms: u64, counter: u32, dev8: &str) -> String {
    format!("{ms:013}-{counter:04x}-{dev8}")
}

/// Next clock value for a local write. It is always greater than `last`, even
/// if the wall clock went backwards.
pub fn next(last: &str, now_ms: u64, dev8: &str) -> String {
    let (last_ms, last_counter) = parse(last);
    if now_ms > last_ms {
        format(now_ms, 0, dev8)
    } else if last_counter < 0xffff {
        format(last_ms, last_counter + 1, dev8)
    } else {
        format(last_ms + 1, 0, dev8)
    }
}

/// The later of two clock values (used when a remote change is applied).
pub fn max<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b > a {
        b
    } else {
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_writes_always_move_forward() {
        let a = next(ZERO, 1_700_000_000_000, "abcdef01");
        assert_eq!(a, "1700000000000-0000-abcdef01");
        let b = next(&a, 1_700_000_000_000, "abcdef01"); // same millisecond
        let c = next(&b, 1_600_000_000_000, "abcdef01"); // clock went back
        let d = next(&c, 1_700_000_000_005, "abcdef01");
        assert!(a < b && b < c && c < d);
        assert_eq!(c, "1700000000000-0002-abcdef01");
    }

    #[test]
    fn counter_overflow_moves_to_the_next_millisecond() {
        let full = "1700000000000-ffff-abcdef01";
        assert_eq!(next(full, 1, "abcdef01"), "1700000000001-0000-abcdef01");
    }

    #[test]
    fn max_picks_the_later_value() {
        let a = "1700000000000-0001-aaaaaaaa";
        let b = "1700000000000-0001-bbbbbbbb";
        assert_eq!(max(a, b), b);
        assert_eq!(max(b, a), b);
    }
}
