//! The rhythm of Kiln's patched eframe on Wayland (vendor/eframe/src/frame_ahead.rs): one frame ahead, never more.
use eframe::frame_ahead::Pace;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_micros(6060);

fn ms(ms: f64) -> Duration {
    Duration::from_secs_f64(ms / 1000.0)
}

/// Frames begun in a second when each takes `work` and the compositor asks for the next one `answer` after it was
/// handed over, as `run.rs` goes about it. A hidden window is one with no answer at all.
fn frames(work: Duration, answer: Option<Duration>) -> usize {
    let start = Instant::now();
    let end = start + Duration::from_secs(1);
    let mut begun = 1;
    let mut pace = Pace::asked(start, REFRESH);
    let mut free = start + work;
    let mut asks = answer.map(|a| free + a);
    loop {
        // What comes first once the last frame is done: the compositor's answer or the time to go ahead.
        let ask = asks.map(|t| t.max(free));
        let ahead = pace.next_ahead().map(|t| t.max(free));
        let answered = match (ask, ahead) {
            (Some(ask), Some(ahead)) => ask <= ahead,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => return begun,
        };
        let now = if answered { ask.unwrap() } else { ahead.unwrap() };
        let began = if answered { pace.answered(now).unwrap_or(now) } else { now };
        if began >= end {
            return begun;
        }
        begun += 1;
        free = began + work;
        if answered {
            pace = Pace::asked(began, REFRESH);
            asks = answer.map(|a| free + a);
        } else {
            pace = Pace::went_ahead(began, REFRESH);
        }
    }
}

#[test]
fn a_late_compositor_no_longer_halves_the_frames() {
    // Measured on a 165 Hz screen: 2.4 ms of work, asked again 9.4 ms later. One at a time that is 82 frames.
    let n = frames(ms(2.4), Some(ms(9.4)));
    assert!((155..=175).contains(&n), "{n} frames");
}

#[test]
fn slow_frames_do_not_wait_on_top_of_their_work() {
    let n = frames(ms(14.0), Some(ms(9.4)));
    assert!(n >= 70, "{n} frames of 14 ms in a second");
}

#[test]
fn a_compositor_that_answers_in_time_sets_the_rhythm() {
    let start = Instant::now();
    let mut pace = Pace::asked(start, REFRESH);
    assert!(pace.next_ahead().unwrap() > start + REFRESH);
    assert_eq!(pace.answered(start + REFRESH), None);
}

#[test]
fn a_hidden_window_paints_one_extra_frame_and_stops() {
    assert_eq!(frames(ms(2.4), None), 2);
}

#[test]
fn an_answer_right_after_a_frame_ahead_waits_for_the_next_refresh() {
    let start = Instant::now();
    let mut pace = Pace::went_ahead(start, REFRESH);
    assert_eq!(pace.answered(start + ms(1.0)), Some(start + REFRESH));
    // The pen moving in between does not start it sooner.
    assert_eq!(pace.answered(start + ms(2.0)), Some(start + REFRESH));
    assert_eq!(pace.answered(start + REFRESH), None);
}
