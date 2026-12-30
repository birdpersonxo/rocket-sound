//! One animated value, drawn as a curve through keyframes.
//!
//! Between two keys we use a cubic Bezier: four points A, B, C, D.
//! A and D are the keys. B and C are the handles you drag in the editor.
//! As u goes from 0 to 1, this slides from A to D, pulled towards B then C:
//!
//! ```text
//! P(u) = (1-u)³·A + 3(1-u)²u·B + 3(1-u)u²·C + u³·D
//! ```

/// A point in the editor: x is seconds, y is the value.
pub type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub time: f64,
    pub value: f64,
    /// Handles, as an offset (seconds, value) from the key.
    /// `handle_in` points left (seconds <= 0), `handle_out` right (>= 0).
    pub handle_in: Point,
    pub handle_out: Point,
}

impl Key {
    /// A key with flat handles, which eases in and out.
    pub fn smooth(time: f64, value: f64, handle_seconds: f64) -> Self {
        Self {
            time,
            value,
            handle_in: (-handle_seconds, 0.0),
            handle_out: (handle_seconds, 0.0),
        }
    }
}

/// Keys, always sorted by time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    keys: Vec<Key>,
}

impl Curve {
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    pub fn remove(&mut self, index: usize) {
        self.keys.remove(index);
    }

    /// Adds a key. Replaces one that is already there (within 1 ms).
    /// Returns its index.
    pub fn insert(&mut self, key: Key) -> usize {
        self.keys.retain(|k| (k.time - key.time).abs() > 0.001);
        let index = self.keys.partition_point(|k| k.time < key.time);
        self.keys.insert(index, key);
        index
    }

    /// Makes the curve pass through `value` at `time`: moves the key that is
    /// there, or adds a smooth one.
    pub fn set_value_at(&mut self, time: f64, value: f64) {
        match self.keys.iter_mut().find(|k| (k.time - time).abs() <= 0.001) {
            Some(key) => key.value = value,
            None => {
                self.insert(Key::smooth(time, value, 0.3));
            }
        }
    }

    /// Removes every key between two times.
    pub fn remove_between(&mut self, from: f64, to: f64) {
        self.keys.retain(|k| k.time < from || k.time > to);
    }

    /// Changes a key. It can't be dragged past its neighbours, so the order
    /// (and `index`) stays the same.
    pub fn set(&mut self, index: usize, mut key: Key) {
        let gap = 0.002;
        let min = if index > 0 { self.keys[index - 1].time + gap } else { 0.0 };
        let max = self.keys.get(index + 1).map_or(f64::MAX, |k| k.time - gap);
        key.time = key.time.min(max).max(min);
        key.handle_in.0 = key.handle_in.0.min(0.0);
        key.handle_out.0 = key.handle_out.0.max(0.0);
        self.keys[index] = key;
    }

    /// The value at a moment in time, or None if there are no keys.
    /// Before the first key and after the last one, the value holds.
    pub fn value_at(&self, time: f64) -> Option<f64> {
        let next = self.keys.partition_point(|k| k.time <= time);
        if next == 0 {
            return self.keys.first().map(|k| k.value);
        }
        if next == self.keys.len() {
            return self.keys.last().map(|k| k.value);
        }
        let [a, b, c, d] = bezier_points(&self.keys[next - 1], &self.keys[next]);

        // We know the time (x) but the formula wants u. x only ever grows with
        // u, so halve the search range until we have it: 30 halvings narrow it
        // to about one part in a billion.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..30 {
            let u = (low + high) / 2.0;
            if bezier(a.0, b.0, c.0, d.0, u) < time {
                low = u;
            } else {
                high = u;
            }
        }
        Some(bezier(a.1, b.1, c.1, d.1, (low + high) / 2.0))
    }
}

pub fn bezier(a: f64, b: f64, c: f64, d: f64, u: f64) -> f64 {
    let v = 1.0 - u;
    v * v * v * a + 3.0 * v * v * u * b + 3.0 * v * u * u * c + u * u * u * d
}

/// The four Bezier points between two keys. A handle longer than the gap would
/// make the curve loop back in time, so it is shortened (keeping its slope).
pub fn bezier_points(left: &Key, right: &Key) -> [Point; 4] {
    let gap = right.time - left.time;
    let shorten = |h: Point| {
        let s = if h.0.abs() > gap { gap / h.0.abs() } else { 1.0 };
        (h.0 * s, h.1 * s)
    };
    let out = shorten(left.handle_out);
    let into = shorten(right.handle_in);
    [
        (left.time, left.value),
        (left.time + out.0, left.value + out.1),
        (right.time + into.0, right.value + into.1),
        (right.time, right.value),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(handle: f64) -> Curve {
        let mut c = Curve::default();
        c.insert(Key::smooth(3.0, 1.0, handle));
        c.insert(Key::smooth(1.0, 0.0, handle));
        c
    }

    #[test]
    fn holds_outside_and_passes_through_keys() {
        let c = ramp(0.5);
        assert_eq!(Curve::default().value_at(1.0), None);
        assert_eq!(c.value_at(0.0), Some(0.0));
        assert_eq!(c.value_at(9.0), Some(1.0));
        assert!(c.value_at(1.0).unwrap().abs() < 1e-6);
        // Symmetric handles: halfway in time is halfway in value.
        assert!((c.value_at(2.0).unwrap() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn never_goes_backwards_even_with_huge_handles() {
        for handle in [0.0, 0.5, 2.0, 50.0] {
            let c = ramp(handle);
            let mut last = 0.0;
            for i in 0..=2000 {
                let v = c.value_at(1.0 + i as f64 / 1000.0).unwrap();
                assert!(v >= last - 1e-6, "handle {handle}: {v} after {last}");
                last = v;
            }
        }
    }

    #[test]
    fn dragging_a_key_stops_at_its_neighbour() {
        let mut c = ramp(0.5);
        let mut key = c.keys()[0];
        key.time = 99.0;
        c.set(0, key);
        assert!(c.keys()[0].time < c.keys()[1].time);
        key.time = -5.0;
        c.set(0, key);
        assert_eq!(c.keys()[0].time, 0.0);
    }
}
