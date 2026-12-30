# Step 6: heavier bass, projects and a live spectrum

    engine + boom + bass -> thick --+--> space --> limiter --> left, right
                            jet ----+
    bass = sub + weight + vibration

| Control | What it does | The math |
|---|---|---|
| Weight (`weight.rs`) | Adds the roar one octave lower | Flip every second wave upside down: it now repeats half as often, so half the frequency |
| Vibration (`quake.rs`) | Rough shaking you feel | Noise through three narrow filters, turned up and down 7 to 11 times a second. Every beat differs, or it would sound like a helicopter |

All extra bass goes through `0.45 * tanh(bass / 0.45)`. Small waves pass
unchanged, tall ones are rounded off. Without it, every bass wave would make the
limiter turn the crackle down.

**Hearing it:** most laptop speakers and small monitors play almost nothing
below 60 Hz. Use a subwoofer or good headphones.

**Projects** (`crates/timeline/src/project.rs`) are plain text, so you can read
them in Notepad.

**Live spectrum** (`spectrum_view.rs`): the blue bars are an FFT of the last
third of a second. It asks for every frequency: "how much does the sound look
like this wave?" To tell 30 Hz from 33 Hz you must listen for about
1 / (33 - 30) s, which is why it can't be instant for low notes.
