# Step 3: making it cinematic

    engine + sub + boom -> thick --+--> space --> limiter --> left, right
                            jet ---+

This is taste, not physics. It lives in its own crate (`crates/cinema`), and
with every amount at 0 you get the realistic engine back.

| Control | What it does | The math |
|---|---|---|
| Sub bass (`sub.rs`) | A very low tone, 26-36 Hz | Two sines 0.7 Hz apart swell in and out 0.7 times a second |
| Thickness (`thick.rs`) | Warm and dense | tanh(x) = x - x^3/3 + ... adds overtones; then a squashed copy is mixed underneath (parallel compression) |
| Jet (`jet.rs`) | Whine and howl | Sines at slightly "wrong" ratios sound metallic; noise through a very narrow filter howls. Pitch follows the throttle late, like a heavy turbine |
| Ignition boom (`boom.rs`) | The hit when it lights | A tone falling from 110 to 28 Hz, fading as e^(-t/T) |
| Space (`space.rs`) | Reverb | Eight delays feeding each other; each trip keeps 10^(-3 * delay / decay time) |

The limiter (`limiter.rs`) looks 5 ms ahead and eases the volume down before a
tall peak, so nothing clips.

`cargo run -p rocket_cinema --example measure_cinema` prints what each control
does to the loudness of the sub, bass, middle and high range.
