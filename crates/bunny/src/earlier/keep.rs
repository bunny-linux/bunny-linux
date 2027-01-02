//! Which earlier versions to keep as they age. Backups on another drive go by
//! the same rule ([`crate::backup::thin`]).
//!
//! Everything from the last day (the service takes one an hour, and one
//! taken by hand stays too), then one a day for a month, then one a week.
//! In each day or week the newest one stays: it's the state of your files
//! at the end of that time. Days and weeks are counted in UTC,
//! like the versions' names, so the answer doesn't change when the clock
//! changes for summer time.

const HOUR: i64 = 3_600;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;
/// Up to this age, every one stays.
const ALL_FOR: i64 = DAY;
/// Up to this age, one a day; after it, one a week.
const DAILY_FOR: i64 = 30 * DAY;

/// The stretch of time an earlier version stands for at its age.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Slot {
    /// Less than a day old: a slot of its own.
    Recent(i64),
    Day(i64),
    Week(i64),
}

fn slot(taken: i64, now: i64) -> Slot {
    let age = now - taken;
    if age < ALL_FOR {
        Slot::Recent(taken)
    } else if age < DAILY_FOR {
        Slot::Day(taken.div_euclid(DAY))
    } else {
        Slot::Week(taken.div_euclid(WEEK))
    }
}

/// The versions (taken at these times, seconds since 1970) that can go:
/// none from the last day, then all but the newest in each day or week.
/// The newest of all is always kept.
pub fn to_remove(taken: &[i64], now: i64) -> Vec<i64> {
    let mut newest_first = taken.to_vec();
    newest_first.sort_unstable_by(|a, b| b.cmp(a));
    let mut seen = std::collections::HashSet::new();
    let mut remove = Vec::new();
    for time in newest_first {
        // `insert` is false when this slot already has a newer version.
        if !seen.insert(slot(time, now)) {
            remove.push(time);
        }
    }
    remove
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_000_000;

    #[test]
    fn the_last_day_keeps_every_one() {
        let hourly: Vec<i64> = (0..24).map(|h| NOW - h * HOUR).collect();
        assert!(to_remove(&hourly, NOW).is_empty());
    }

    #[test]
    fn one_taken_by_hand_in_the_same_hour_stays_for_a_day() {
        let taken = [NOW - 600, NOW - 60];
        assert!(to_remove(&taken, NOW).is_empty());
        // Two days later, they're in the same day: the newer stays.
        assert_eq!(to_remove(&taken, NOW + 2 * DAY), vec![NOW - 600]);
    }

    #[test]
    fn after_a_day_one_a_day_and_after_a_month_one_a_week() {
        // Every hour for 90 days.
        let taken: Vec<i64> = (0..90 * 24).map(|h| NOW - h * HOUR).collect();
        let gone = to_remove(&taken, NOW);
        let kept: Vec<i64> = taken.into_iter().filter(|t| !gone.contains(t)).collect();
        let last_day = kept.iter().filter(|t| NOW - **t < DAY).count();
        let month = kept
            .iter()
            .filter(|t| (DAY..DAILY_FOR).contains(&(NOW - **t)))
            .count();
        let older = kept.iter().filter(|t| NOW - **t >= DAILY_FOR).count();
        assert_eq!(last_day, 24);
        // 29 days, give or take the one the day line cuts in two.
        assert!((29..=30).contains(&month), "{month}");
        // 60 days at one a week: 9 or 10 weeks, one of them cut in two.
        assert!((9..=10).contains(&older), "{older}");
    }

    #[test]
    fn the_newest_always_stays() {
        let taken = [NOW - 400 * DAY];
        assert!(to_remove(&taken, NOW).is_empty());
    }

    #[test]
    fn what_is_kept_stays_kept_as_it_ages() {
        // Thinning again an hour later never takes away one it kept
        // because it was the newest of its day: only ones it has since
        // been replaced by.
        let taken: Vec<i64> = (0..40 * 24).map(|h| NOW - h * HOUR).collect();
        let gone = to_remove(&taken, NOW);
        let kept: Vec<i64> = taken.into_iter().filter(|t| !gone.contains(t)).collect();
        let later = to_remove(&kept, NOW + HOUR);
        // At most the one that just passed a day old, and a day that just
        // passed a month old, can go.
        assert!(later.len() <= 2, "{later:?}");
    }
}
