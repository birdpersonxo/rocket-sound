//! Saves a timeline as plain text, and reads it back. You can open the file in
//! Notepad:
//!
//! ```text
//! rocket sound project 1
//! duration 14
//! engine_count 33
//! key throttle 0.5 0 -0.36 0 0.36 0
//! ```
//!
//! The numbers after `key` are: time, value, left handle (seconds, value),
//! right handle (seconds, value).

use crate::{Key, Setting, Timeline};
use std::fmt::Write;

const FIRST_LINE: &str = "rocket sound project 1";

pub fn to_text(timeline: &Timeline) -> String {
    let mut text = format!("{FIRST_LINE}\nduration {}\n", timeline.duration);
    for setting in Setting::all() {
        let id = setting.id();
        writeln!(text, "{id} {}", setting.get(&timeline.base)).unwrap();
        for k in timeline.curve(setting).keys() {
            let ((a, b), (c, d)) = (k.handle_in, k.handle_out);
            writeln!(text, "key {id} {} {} {a} {b} {c} {d}", k.time, k.value).unwrap();
        }
    }
    text
}

/// Settings that are missing from the file keep the value of an empty scene,
/// so older projects still open after we add new settings.
pub fn from_text(text: &str) -> Result<Timeline, String> {
    let mut lines = text.lines().enumerate();
    if lines.next().is_none_or(|(_, line)| line.trim() != FIRST_LINE) {
        return Err("This is not a rocket sound project".into());
    }
    let mut timeline = Timeline::empty();
    for (i, line) in lines {
        read_line(line, &mut timeline).ok_or_else(|| format!("Can't read line {}: {line}", i + 1))?;
    }
    Ok(timeline)
}

/// None if there is anything wrong with the line.
fn read_line(line: &str, timeline: &mut Timeline) -> Option<()> {
    let mut words = line.split_whitespace();
    let Some(first) = words.next() else { return Some(()) }; // an empty line
    let name = if first == "key" { words.next()? } else { first };
    let numbers = words
        .map(|word| word.parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<Vec<f64>>>()?;

    if first == "duration" {
        let [seconds] = numbers[..] else { return None };
        timeline.duration = Some(seconds).filter(|s| (1.0..=600.0).contains(s))?;
        return Some(());
    }
    let setting = Setting::all().find(|s| s.id() == name)?;
    match numbers[..] {
        [value] if first != "key" => setting.set(&mut timeline.base, value),
        [time, value, a, b, c, d] if first == "key" && time >= 0.0 && a <= 0.0 && c >= 0.0 => {
            let key = Key { time, value, handle_in: (a, b), handle_out: (c, d) };
            timeline.curve_mut(setting).insert(key);
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_exactly_the_same() {
        for timeline in [Timeline::default(), Timeline::empty(), Timeline::falcon_heavy_flight()] {
            assert_eq!(from_text(&to_text(&timeline)).unwrap(), timeline);
        }
    }

    #[test]
    fn refuses_broken_files_with_a_clear_message() {
        assert!(from_text("hello").is_err());
        for bad in ["throttle", "throttle NaN", "warp 9", "duration -4", "key throttle 1 2", "key throttle 1 1 5 0 1 0"] {
            let error = from_text(&format!("{FIRST_LINE}\n{bad}")).unwrap_err();
            assert_eq!(error, format!("Can't read line 2: {bad}"));
        }
    }
}
