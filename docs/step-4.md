# Step 4: the Falcon Heavy sound

Tuned to youtube.com/watch?v=ImoQqNyRL8Y, 3:46 to 4:32.

**What the recording showed**
- The loudest part is around 30 Hz and below, and treble falls away fast.
- About 12-15 pops a second. Averaged together, they look like this: pressure
  jumps up in about 1 ms, then takes more than 10 ms to fall.
- That long fall is the length of one wave of the roar itself. So the deep
  crackle is not a separate sound: it is the roar's own waves with torn fronts.

**Shocks** (`crates/dsp/src/crackle.rs`)
Rare kicks through the haystack filter, like crackle, but at the pitch of the
roar: f = 0.02 * V / size = 12 Hz for Falcon Heavy. Many of these overlap with the
roar and tear it open.

**Distance** (`crates/dsp/src/air.rs`)
Air soaks up treble. The simplest low-pass filter does it: every sample, move
part of the way towards the input. Its cutoff is 1750 Hz / distance in km. That
number was fitted to the recording, not taken from physics, so read the
km as "how far it feels".

**Compare it yourself**

    cargo run -p rocket_timeline --example compare_falcon_heavy

Ours keeps taller peaks than the recording (crest). The video's sound was probably
squashed for YouTube. For film mixing the extra room is useful; raise Thickness
if you want it flatter.
