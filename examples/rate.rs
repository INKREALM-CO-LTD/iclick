//! Measures the rhythm of the real click thread: `cargo run --release --example rate`.
//! Nothing goes to Windows. A "click" only writes down its time, so the person can go on working or playing.

use iclick::core::{Button, Click};
use iclick::input::{self, CORE};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static CLICKS: Mutex<Vec<Instant>> = Mutex::new(Vec::new());

fn note(_: Click, down: bool) {
    if down {
        CLICKS.lock().unwrap().push(Instant::now());
    }
}

/// Holds the button for 3 seconds. Gives the gaps in ms, sorted, and the clicks after the release.
fn run(min: u32, max: u32, auto: bool) -> (Vec<f64>, usize) {
    CORE.set_range(min, max);
    CORE.set_auto(auto);
    CORE.set_on(true);
    CLICKS.lock().unwrap().clear();
    if !auto {
        CORE.person_button(Button::Left, true);
    }
    input::wake();
    std::thread::sleep(Duration::from_secs(3));
    if auto {
        CORE.set_on(false);
    } else {
        CORE.person_button(Button::Left, false);
    }
    input::wake();
    let released = Instant::now();
    std::thread::sleep(Duration::from_millis(300));
    let clicks = CLICKS.lock().unwrap();
    let mut gaps: Vec<f64> = clicks.windows(2).map(|p| (p[1] - p[0]).as_secs_f64() * 1000.0).collect();
    gaps.sort_by(f64::total_cmp);
    (gaps, clicks.iter().filter(|t| **t > released).count())
}

fn main() {
    input::start_clicks(note).expect("click thread");
    let mut failed = false;
    for (min, max, auto) in [(8, 12, false), (20, 20, false), (40, 40, false), (99, 99, false), (20, 20, true)] {
        let (gaps, late) = run(min, max, auto);
        let wanted = 2.0 / (1.0 / min as f64 + 1.0 / max as f64);
        let measured = gaps.len() as f64 * 1000.0 / gaps.iter().sum::<f64>();
        // A range is random: 3 seconds of it are less even than a fixed speed.
        let allowed = if min == max { 0.03 } else { 0.08 };
        let ok = (measured / wanted - 1.0).abs() <= allowed && late == 0;
        failed |= !ok;
        println!(
            "{} {min}-{max} {}: wanted {wanted:.1}/s, measured {measured:.1}/s, gap median {:.1} ms, shortest {:.1}, longest {:.1}, clicks after the stop: {late}",
            if ok { "ok  " } else { "FAIL" },
            if auto { "without holding" } else { "held" },
            gaps[gaps.len() / 2],
            gaps[0],
            gaps[gaps.len() - 1],
        );
    }
    std::process::exit(failed as i32);
}
