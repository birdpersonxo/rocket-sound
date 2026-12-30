# Step 5: new scene, export and the picture

**New scene:** engine off, no keyframes, no effects. Undo brings the old one back.

**Export** (`crates/export`)
Saves a stereo WAV at 96 kHz, 32-bit float. It uses the same player as live
playback. The limiter makes the sound 5 ms late, so the export skips those 5 ms
and the file lines up with your picture. Listening volume is not included.

**The picture** (`crates/visual`)
It knows nothing about the other crates: it gets a `Scene` full of numbers and
draws it with flat vector shapes. `shapes.rs` has the drawing tools, `ship.rs`
the rocket, and `dial.rs` is the round instrument.

| In the picture | Comes from |
|---|---|
| Glow, exhaust length, thick dial segments | Throttle |
| Red outlines racing outwards | Shocks |
| Small flashing squares | Crackle |
| Shaking | Rumble or bass, whichever is stronger |
| Width of the exhaust | Jet size |
| Speed of the chevrons | Exhaust speed |
| Dots in the dial | Engine count, lit by the throttle |
| Fine lines in the dial | Loudness right now |
| Hexagons T, P, F | Position in the timeline, throttle, pitch |

The pitch goes round the dial by factors of ten: 1 Hz at the top, then 10 Hz
a third of the way round and 100 Hz at two thirds, because we hear pitch in
steps of "times something", not "plus something".

Hide it with the Picture checkbox, or leave it out completely:

    cargo run -p rocket_app --no-default-features

To save pictures of it without opening the app:

    cargo run -p rocket_visual --example snapshot -- some-folder
