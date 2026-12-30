# The math behind the sound

This guide follows the sound from random numbers to a rocket launch. Each
section says what we want to hear, which formula does it, why it works, and
where to find it in the code. You need school algebra and a little patience.
The parts marked *Why* can be skipped.

**Contents**

- [0. Basics: samples, decibels, frequency](#0-basics-samples-decibels-frequency)
- [1. Noise: the raw material](#1-noise-the-raw-material)
- [2. Pitch: how big is the rocket?](#2-pitch-how-big-is-the-rocket)
- [3. The haystack: the shape of the roar](#3-the-haystack-the-shape-of-the-roar)
- [4. The filter: making that shape](#4-the-filter-making-that-shape)
- [5. Level: from thrust to loudness](#5-level-from-thrust-to-loudness)
- [6. Rumble: bass that heaves](#6-rumble-bass-that-heaves)
- [7. Crackle and shocks: torn waves](#7-crackle-and-shocks-torn-waves)
- [8. Distance: air eats treble](#8-distance-air-eats-treble)
- [9. Movie bass: sub, weight, vibration](#9-movie-bass-sub-weight-vibration)
- [10. Thickness: saturation and compression](#10-thickness-saturation-and-compression)
- [11. Jet and ignition boom](#11-jet-and-ignition-boom)
- [12. Space: reverb](#12-space-reverb)
- [13. The limiter](#13-the-limiter)
- [14. Smooth controls](#14-smooth-controls)
- [15. Keyframes](#15-keyframes)
- [16. The live spectrum](#16-the-live-spectrum)
- [What is real and what is not](#what-is-real-and-what-is-not)

---

## 0. Basics: samples, decibels, frequency

**Samples.** Sound is air pressure going up and down. A computer stores it as a
list of numbers, usually 48,000 for each second. 0 is silence, and ±1 is the
tallest wave a file can hold. The whole project is one question asked 48,000
times a second: *what is the next number?* We write $x[n]$ for sample number $n$
and $f_s$ for the sample rate.

**Frequency** is how many times a wave repeats per second, in hertz (Hz). We hear
roughly 20 Hz to 20,000 Hz. Below about 60 Hz you feel a sound more than you hear
it. Doubling the frequency goes up one **octave**.

**RMS** is the average strength of a sound. Square every sample, take the mean,
then the root:

```math
\text{RMS} = \sqrt{\frac{1}{N}\sum_{n=1}^{N} x[n]^2}
```

The mean of $x^2$, before the root, is the **power**.

**Decibels** compare two strengths. Our ears hear ratios, not differences, so we
use a logarithm:

```math
\text{dB} = 20\log_{10}\frac{\text{amplitude}}{\text{reference}} = 10\log_{10}\frac{\text{power}}{\text{reference}}
```

| Change | Amplitude | Power |
|---|---|---|
| +6 dB | × 2 | × 4 |
| +20 dB | × 10 | × 100 |
| -60 dB | ÷ 1000 | ÷ 1,000,000 |

**Two sounds that are unrelated add their power, not their amplitude.** The peaks
of one don't line up with the peaks of the other. So 33 identical engines are not
33 times as loud in amplitude, but $\sqrt{33} \approx 5.7$ times.

---

## 1. Noise: the raw material

Code: [`noise.rs`](../crates/dsp/src/noise.rs)

Rocket exhaust is turbulence: millions of random swirls. So we start with random
numbers, spread evenly from -1 to 1. No sample tells you anything about the next.
This is **white noise**: it has the same power at every frequency, just as white
light contains every colour.

We need to know exactly how strong it is, so that later layers have a known
level. The power of numbers spread evenly over -1..1 is

```math
\sigma^2 = \int_{-1}^{1} x^2 \cdot \tfrac{1}{2}\,dx = \left[\tfrac{x^3}{6}\right]_{-1}^{1} = \tfrac{1}{3}
```

The $\tfrac12$ is there because the range is 2 wide and all chances must add up
to 1.

The generator is "xorshift64\*": shift and XOR a 64-bit number a few times, then
multiply. The same seed always gives the same noise, so rendering a scene twice
gives the same file.

---

## 2. Pitch: how big is the rocket?

Code: [`engine.rs`](../crates/dsp/src/engine.rs)

Where the jet meets still air, it rolls up into eddies about as wide as the jet
itself. A jet with speed $V$ and width $D$ carries about $V/D$ of them past any
point each second. That gives a frequency:

```math
f_{peak} = St \cdot \frac{V}{D}
```

$St$ is the **Strouhal number**. It has no unit. Small lab jets peak near 0.2.
Rockets are far lower, and this project uses **0.02**.

**Many engines act as one big jet.** Their streams merge, and their areas add up.
A circle's area grows with the square of its width, so

```math
N \cdot D^2 = D_{all}^2 \quad\Rightarrow\quad D_{all} = D\sqrt{N}
```

| Rocket | Engines | $D$ | $D_{all}$ | $V$ | $f_{peak}$ |
|---|---|---|---|---|---|
| Starship | 33 | 1.30 m | 7.5 m | 3200 m/s | 9 Hz |
| Falcon Heavy | 27 | 0.92 m | 4.8 m | 2770 m/s | 12 Hz |
| Falcon 9 | 9 | 0.92 m | 2.8 m | 2770 m/s | 20 Hz |
| Small motor | 1 | 0.25 m | 0.25 m | 2400 m/s | 192 Hz |

This one formula is why fewer or smaller engines sound like a smaller rocket.
Starship's loudest pitch is below human hearing! What you hear is the long
slope above it.

---

## 3. The haystack: the shape of the roar

Code: [`filter.rs`](../crates/dsp/src/filter.rs)

A jet doesn't play one note. Its energy forms a wide hump around $f_{peak}$, which
acousticians call a *haystack*. With $r = f / f_{peak}$, we use

```math
P(r) = \frac{4r^2}{(1+r^2)^2}
```

![The haystack curve for a big and a small rocket](images/haystack.svg)

- **At the peak**, $r = 1$: $P = 4/4 = 1$.
- **Far below**, $r \ll 1$: the bottom is about 1, so $P \approx 4r^2$. Halve the
  frequency and the power drops to a quarter: 6 dB per octave.
- **Far above**, $r \gg 1$: $P \approx 4r^2/r^4 = 4/r^2$. Again 6 dB per octave.

**3 dB or 6 dB?** The formula gives the power *per hertz*. If you measure whole
octaves instead, each octave is twice as wide as the one below, which adds 3 dB.
So an octave meter shows the roar falling by only 3 dB per octave.

**How much of it can we hear?** Everything below 16 Hz is cut, because it only
wastes loudspeaker power. The part that is left is the area under the curve:

```math
\int \frac{4r^2}{(1+r^2)^2}\,dr = 2\left(\arctan r - \frac{r}{1+r^2}\right)
```

The full area, from 0 to infinity, is $2\cdot\frac{\pi}{2} = \pi$. So the part
above a lowest frequency, with $r_0 = f_{low}/f_{peak}$, is

```math
\text{share} = \frac{2}{\pi}\left(\frac{\pi}{2} - \arctan r_0 + \frac{r_0}{1+r_0^2}\right)
```

For Starship, about 58% of the power is above 16 Hz. The code divides by the root
of this share, so the roar we *hear* has the same strength at any pitch.

*Why that integral is right:* differentiate the right side. $\arctan r$ gives
$\frac{1}{1+r^2}$, and $\frac{r}{1+r^2}$ gives $\frac{1-r^2}{(1+r^2)^2}$. Subtract:
$\frac{(1+r^2)-(1-r^2)}{(1+r^2)^2} = \frac{2r^2}{(1+r^2)^2}$. Times 2 is $P(r)$.

---

## 4. The filter: making that shape

Code: [`filter.rs`](../crates/dsp/src/filter.rs)

White noise has equal power everywhere, so if a filter lets through the share
$P(r)$ at every frequency, what comes out has the haystack shape.

Filters are described by a *transfer function* $H(s)$. For a sine wave you fill in
$s = i\,r$, where $i^2 = -1$, and the size of $H$ is how much of that sine gets
through. A band-pass filter is

```math
H(s) = \frac{k\,s}{s^2 + k\,s + 1}
```

$k$ is the damping: small $k$ rings like a bell, large $k$ is wide and dull. With
$k = 2$ the bottom is a perfect square:

```math
H(s) = \frac{2s}{(1+s)^2}
\qquad\Rightarrow\qquad
|H(ir)|^2 = \frac{(2r)^2}{(1+r^2)^2} = P(r)
```

because $|1+ir|^2 = 1 + r^2$. So the haystack is *exactly* a band-pass filter with
$k = 2$. That is why the code is so short.

**From formula to code.** The filter is two integrators (running sums) that feed
each other, called a *state variable filter*. Real time is smooth, but we only
have 48,000 steps a second. That squeezes high frequencies slightly, and a
tangent corrects it:

```math
g = \tan\left(\frac{\pi f}{f_s}\right)
```

Both integrators are then solved together in one step, which gives the three
constants in the code, $a_1 = \frac{1}{1+g(g+k)}$, $a_2 = g a_1$ and
$a_3 = g a_2$. This form stays stable while $f$ is moving, which matters when a
keyframe sweeps the engine size.

The test `filter_matches_the_formula` sends sine waves through the filter and
checks that the result is within 0.3 dB of $P(r)$.

**Making up for the lost level.** A filter at 9 Hz throws away nearly all of the
noise. White noise of power $\sigma^2$ is spread evenly over 0 to $f_s/2$. The
haystack has area $\pi$ in units of $f_{peak}$, so it passes as much as a perfect
box $\pi f_{peak}$ wide:

```math
\text{power out} = \sigma^2 \cdot \frac{\pi f_{peak}}{f_s/2}
\qquad\qquad
\text{gain} = \frac{1}{\sqrt{\text{power out}}}
```

This is `unit_gain` in [`rumble.rs`](../crates/dsp/src/rumble.rs). After it, every
layer has an RMS of 1, so mixing is easy. For any other damping the box is
$\frac{\pi}{2} f k$ wide, which is $\pi f$ when $k = 2$.

---

## 5. Level: from thrust to loudness

Code: [`engine.rs`](../crates/dsp/src/engine.rs)

Sound power follows thrust, and power is pressure squared. A sample is a
pressure, so

```math
p \propto \sqrt{\text{throttle}}
```

A quarter of the throttle gives half the pressure, which is only 6 dB less.

**Size.** At the same distance, real pressure falls with jet width: a small motor
would be 30 dB below Starship, too quiet to work with. We cheat and take the root,
which halves the difference in dB but keeps the order:

```math
\text{bigness} = \min\left(1, \sqrt{\frac{D_{all}}{7.5\text{ m}}}\right)
```

**The mix.** With every layer at a known strength:

```math
\text{out} = 0.1 \cdot \text{bigness} \cdot \sqrt{\text{throttle}} \cdot (\text{roar} + \text{rumble} + \text{crackle} + \text{shocks})
```

The 0.1 leaves 20 dB of room above the average roar for the peaks. The few that
still get too tall are bent, not cut. Above 0.7:

```math
y = 0.7 + 0.3\tanh\left(\frac{x-0.7}{0.3}\right)
```

$\tanh$ starts with a slope of exactly 1, so there is no corner at 0.7, and it
never reaches 1, so neither does the result.

---

## 6. Rumble: bass that heaves

Code: [`rumble.rs`](../crates/dsp/src/rumble.rs)

Steady bass noise is boring. Real rumble rolls. So we take haystack noise at 38 Hz
and turn its volume up and down with a *second*, very slow noise $u$ at 2 Hz:

```math
\text{rumble} = \text{deep} \cdot e^{\,d\,u - d^2} \qquad d = 0.35
```

*Why the exponential?* Loudness is about ratios. $e^{u}$ makes a swell of +1 as
strong as a lull of -1 is weak, and it can never go below zero.

*Why $-d^2$?* Swelling adds power, and we want the RMS to stay 1. For a random
$u$ with a bell-curve spread of 1, the average of $e^{a u}$ is $e^{a^2/2}$. Power
is the square, so $a = 2d$ and the average is $e^{2d^2}$. Multiplying the
amplitude by $e^{-d^2}$ multiplies the power by $e^{-2d^2}$, which cancels it.

---

## 7. Crackle and shocks: torn waves

Code: [`crackle.rs`](../crates/dsp/src/crackle.rs)

Very loud jets don't just roar, they *tear*. Supersonic exhaust makes shock waves:
the pressure jumps up almost at once, then falls away slowly. Blast waves have the
same shape, called the **Friedlander** wave:

```math
p(t) = \left(1 - \frac{t}{T}\right)e^{-t/T}
```

![A sudden jump, then a slow fall below zero and back](images/shock.svg)

It crosses zero at $t = T$ and dips lowest at $t = 2T$, to $-e^{-2} \approx -0.14$.

**The neat part.** Hit the haystack filter with one single kick. What comes out is
found by turning $H(s) = \frac{2s}{(1+s)^2}$ back into a function of time:

```math
h(t) = 2\omega\,(1 - \omega t)\,e^{-\omega t} \qquad \omega = 2\pi f_{peak}
```

That *is* the Friedlander wave, with $T = 1/\omega$. So the same filter makes both
sounds:

- a random number on **every** sample gives the **roar**
- a **rare** kick, always upwards, gives **crackle**

At 12 Hz (Falcon Heavy), $T$ is 13 ms. In a recording of a real launch, the pops
jump up in about 1 ms and take more than 10 ms to fall. That is one wave of the
roar with a torn front.

**When do the kicks come?** Shocks don't know about each other. So in every tiny
moment there is the same small chance of one:

```math
\text{chance per sample} = \frac{\text{shocks per second}}{f_s}
```

This is a **Poisson process**, the same math as raindrops on a roof. It makes
natural clusters and gaps. Small crackle has 70 a second on average, in bursts,
and giant shocks 14.

**How tall?** Mostly small, sometimes huge. If $u$ is evenly random between 0 and
1, then

```math
\text{height} = -\ln(1-u)
```

has exactly that spread, with an average of 1. *Why:* the chance that the height
is above $h$ is the chance that $1-u < e^{-h}$, which is $e^{-h}$. Each step up is
rarer by the same factor.

**How do you measure crackle?** By how lopsided the sound is. Roar goes up and
down equally. Torn waves rise fast and fall slowly. The usual measure is
**skewness**, the average of the *cubed* samples:

```math
S = \frac{\overline{x^3}}{\left(\overline{x^2}\right)^{3/2}}
```

A cube keeps its sign, so ups and downs cancel, unless one side is taller.
Research on military jets found that the skewness of the *slope* of the wave
describes crackle better than that of the wave itself, because it responds to the
sudden jumps ([Gee et al., 2013](https://physics.byu.edu/docs/publication/2120)).

---

## 8. Distance: air eats treble

Code: [`air.rs`](../crates/dsp/src/air.rs)

Far-off rockets are all bass. The simplest filter there is does this. Every
sample, move part of the way towards the input:

```math
y[n] = y[n-1] + a\,(x[n] - y[n-1]) \qquad a = 1 - e^{-2\pi f_c / f_s}
```

Slow waves are followed easily. Fast ones are over before $y$ gets there, so they
average out. What gets through is

```math
|H(f)|^2 = \frac{1}{1 + (f/f_c)^2} \qquad f_c = \frac{1750\text{ Hz}}{\text{distance in km}}
```

![Less treble at 1, 3 and 10 km](images/air.svg)

The 1750 was fitted to measurements of a Falcon Heavy recording. It is not
real air physics, where the loss depends on humidity and temperature and grows
roughly with $f^2$. Read the kilometres as "how far away it feels".

---

## 9. Movie bass: sub, weight, vibration

From here on it is film craft, not physics. With every amount at 0%, you get the
engine from sections 1 to 8 back unchanged.

### Sub: a pure tone

Code: [`sub.rs`](../crates/cinema/src/sub.rs)

Noise spreads its energy; a tone puts it all in one spot. We use a tone at 26 to
36 Hz that climbs with the throttle, and a twin 0.7 Hz higher. For two equal
tones,

```math
\sin a + \sin b = 2\,\sin\left(\frac{a+b}{2}\right)\cos\left(\frac{a-b}{2}\right)
```

The sine is the tone you hear and the slow cosine is its volume. It swells
$|f_a - f_b| = 0.7$ times a second. This is called **beating**.

### Weight: the same roar, one octave lower

Code: [`weight.rs`](../crates/cinema/src/weight.rs)

Take the bass of the engine and flip every second wave upside down. The pattern
now needs *two* waves before it repeats. Twice as long means half the frequency.

![Flipping every second wave doubles the time before it repeats](images/weight.svg)

*Why it really is an octave lower:* flipping is multiplying by a square wave of
+1 and -1 at half the frequency, $f/2$. A square wave is a sum of sines, and its
strongest one is $\frac{4}{\pi}\sin(2\pi\frac{f}{2}t)$. Multiplying two sines gives
their difference and their sum:

```math
\sin A \cdot \sin B = \tfrac12\left[\cos(A-B) - \cos(A+B)\right]
```

The difference is $f - f/2 = f/2$, our new note. The sum is $\frac32 f$, which a
low-pass filter removes together with the buzz from the sharp folds. The flip
happens where the wave crosses zero, so it makes no click.

The test `an_80_hz_tone_gains_a_40_hz_one` checks this.

### Vibration: shaking you can feel

Code: [`quake.rs`](../crates/cinema/src/quake.rs)

Noise through three narrow filters (29, 41 and 57 Hz, $k = 0.22$), each ringing
like a loose metal panel. Its volume then goes up and down 7 to 11 times a
second:

```math
\text{beat} = \tfrac12 - \tfrac12\cos(2\pi\,\text{phase})
```

That is too slow to be a pitch and too fast to count, so it feels like shaking.
Every beat gets a random strength and length, or it would sound like a
helicopter.

### Keeping it under control

All extra bass goes through

```math
y = 0.45\,\tanh\left(\frac{x}{0.45}\right)
```

Small waves pass unchanged; tall ones are rounded off below 0.45. Without it,
every bass wave would hit the limiter, which would turn down the crackle as well.

---

## 10. Thickness: saturation and compression

Code: [`thick.rs`](../crates/cinema/src/thick.rs)

**Saturation** adds warmth by bending the bass with a curve. Near zero,

```math
\tanh(x) = x - \frac{x^3}{3} + \frac{2x^5}{15} - \dots
```

The cube makes new notes, because

```math
\sin^3\theta = \tfrac34\sin\theta - \tfrac14\sin 3\theta
```

So a 40 Hz tone gains 120 Hz, then 200 Hz from the fifth power, and so on. There
is a bonus: hearing 120 and 200 Hz together makes the brain fill in the missing
40 Hz, so small speakers seem to have more bass than they do.

**Parallel compression** makes quiet moments fuller and keeps the punch. First
make a squashed copy. Above a threshold $L_0$ of -26 dB, every 5 dB in gives only
1 dB out:

```math
L_{out} = L_0 + \frac{L_{in} - L_0}{5}
```

In dB that is a straight line. As a multiplier, dB become powers:

```math
\text{gain} = \left(\frac{\text{level}}{\text{threshold}}\right)^{\frac{1}{5} - 1}
```

Then mix that copy *under* the original:

![Quiet sounds are lifted more than loud ones](images/compression.svg)

Quiet sounds are lifted by about 8 dB. At the top the squashed copy is so small
in comparison that the peaks hardly change.

---

## 11. Jet and ignition boom

**Jet** ([`jet.rs`](../crates/cinema/src/jet.rs)). Four sine tones at 1, 1.503,
2.01 and 2.997 times the main pitch. Exact ratios of 1, 1.5, 2, 3 blend into one
organ note; slightly wrong ones clash and sound like metal. The pitch follows the
throttle through a slow filter of 0.7 seconds, because a heavy turbine can't
change speed at once. That glide is what makes it sound like a jet.

**Boom** ([`boom.rs`](../crates/cinema/src/boom.rs)). A tone that falls like a huge
drum:

```math
f(t) = 28 + 82\,e^{-t/0.13} \text{ Hz} \qquad \text{volume} = e^{-t/0.8}
```

It starts at 110 Hz and ends near 28 Hz. When the pitch moves you can't write
$\sin(2\pi f t)$: that would jump about. You have to add up the phase step by
step, which is an integral:

```math
\phi(t) = \int_0^t f(\tau)\,d\tau \qquad\text{in code: phase += freq / sample\_rate}
```

---

## 12. Space: reverb

Code: [`space.rs`](../crates/cinema/src/space.rs)

Reverb is thousands of echoes. Eight delay lines (44 to 109 ms) feed back into
each other, so every trip each echo splits into eight: 8, 64, 512, 4096...

**How long does it last?** We want it to fade by 60 dB, a factor of $10^3$, in 3.5
seconds. A line of $d$ seconds goes round $3.5/d$ times in that period, so each
trip must keep

```math
\text{keep} = 10^{-3d/3.5}
```

**Why doesn't it explode?** Mixing eight lines could add energy every trip. We mix
with a **Hadamard matrix**: only +1 and -1, divided by $\sqrt8$. For two values it
looks like this:

```math
\begin{pmatrix} a' \\ b' \end{pmatrix} = \frac{1}{\sqrt2}\begin{pmatrix} 1 & 1 \\ 1 & -1 \end{pmatrix}\begin{pmatrix} a \\ b \end{pmatrix}
\qquad a'^2 + b'^2 = \frac{(a+b)^2 + (a-b)^2}{2} = a^2 + b^2
```

The energy stays exactly the same, like turning an arrow without stretching it.
So only `keep`, which is below 1, decides how it fades.

---

## 13. The limiter

Code: [`limiter.rs`](../crates/cinema/src/limiter.rs)

Nothing may go above full scale. Cutting the tops off sounds harsh, so we turn the
volume down *before* a tall peak arrives. That needs a look into the future, which
we get by delaying the sound by 5 ms.

1. Each sample needs a gain of $\min(1,\ 0.98/|x|)$.
2. Take the **lowest** gain needed by anything in the next 5 ms. Drop to it at
   once, and recover slowly (0.2 s).
3. Use the **average** of the last 5 ms of those gains, which turns steps into
   ramps.

*Why a peak can never slip through:* by the time it comes out, it has been in view
for the whole 5 ms. Every gain in the average was chosen with that peak in view, so
none is higher than the peak allows, and neither is their average.

The export skips these 5 ms, so the file lines up with the picture.

---

## 14. Smooth controls

Code: [`smooth.rs`](../crates/dsp/src/smooth.rs)

If a slider jumps from 0.2 to 0.8 between two samples, you hear a click. So every
sample we close a fixed fraction of the gap to the target:

```math
v \mathrel{+}= a\,(\text{target} - v) \qquad a = 1 - e^{-1/(T f_s)}
```

The gap that is left after $n$ samples is $(1-a)^n = e^{-n/(T f_s)}$. After $T$
seconds, $n = T f_s$ and $e^{-1} = 37\%$ is left. This is the same formula as the
distance filter in section 8: smoothing a control and removing treble are the same
thing.

---

## 15. Keyframes

Code: [`curve.rs`](../crates/timeline/src/curve.rs)

Between two keyframes $A$ and $D$ we draw a **cubic Bezier** curve. $B$ and $C$ are
the handles you drag:

```math
P(u) = (1-u)^3 A + 3(1-u)^2u\,B + 3(1-u)u^2\,C + u^3 D \qquad 0 \le u \le 1
```

![A curve between two keyframes with its two handles](images/bezier.svg)

The four weights always add up to 1, because they are $\big((1-u)+u\big)^3$ written
out. So $P$ is a weighted average of the four points. The curve leaves $A$ in the
direction of $B$ and arrives at $D$ from the direction of $C$.

**The catch.** Each point has a time *and* a value, and $u$ is neither. To find the
value at 1.2 seconds, we first need the $u$ whose time is 1.2. Time only ever grows
with $u$ (handles are kept from crossing), so we can search by halving: try the
middle, keep the half that contains the answer, repeat. After 30 steps the error is

```math
2^{-30} \approx 0.000000001
```

---

## 16. The live spectrum

Code: [`analysis.rs`](../crates/dsp/src/analysis.rs),
[`spectrum_view.rs`](../crates/app/src/spectrum_view.rs)

The blue bars show how much of each frequency is in the sound. The **Fourier
transform** asks for every frequency: *how much does the sound look like this
wave?* Multiply the sound by the wave and add it all up:

```math
X[k] = \sum_{n=0}^{N-1} w[n]\,x[n]\,e^{-2\pi i k n / N}
```

If the sound contains that wave, the products add up. If not, they cancel.
$e^{i\theta} = \cos\theta + i\sin\theta$ tests a sine and a cosine at once, so the timing
of the wave doesn't matter.

Done directly this takes $N^2$ steps. The **fast** version (FFT) splits the samples
into even and odd ones again and again and reuses the results, which takes
$N \log_2 N$. For 16,384 samples that is about 230,000 steps instead of 268 million.

**The window** $w[n] = \frac12 - \frac12\cos(2\pi n/N)$ fades each block in and out.
Otherwise its cut edges look like clicks, and clicks look like treble.

**The scale.** A sine of height 1 should read 0 dB. Its mean square is
$\frac12$ and that of the window is $\frac38$. The transform multiplies the total
power by $N^2$ (Parseval's theorem), and half of it lands on mirrored negative
frequencies. So we divide by

```math
N^2 \cdot \tfrac12 \cdot \tfrac38 \cdot \tfrac12 = \tfrac{3}{32}N^2
```

**Low notes need patience.** To tell two frequencies apart, you must listen until
one has done a whole wave more than the other: $1/(f_2 - f_1)$ seconds. Telling
30 Hz from 33 Hz takes a third of a second. No math gets around that, so the bass
bars move more slowly than your ear expects.

---

## What is real and what is not

| Based on physics | Tuned by measuring recordings | Film craft |
|---|---|---|
| Pitch from size and speed | Strength and number of shocks | Sub, weight, vibration |
| Haystack spectrum | Treble loss with distance | Thickness, jet, boom, reverb |
| Shape of a shock wave | Balance of roar, rumble, crackle | Loudness of small rockets |
| Loudness from thrust | | |

The recordings were YouTube videos ([step 2](step-2.md), [step 4](step-4.md)).
Their sound is compressed, and we don't know the microphones or the editing. This is
a tool for film sound, not a scientific simulation.

**Further reading on crackle**

- K. L. Gee et al., [*On the Evolution of Crackle in Jet Noise from
  High-Performance Engines*](https://physics.byu.edu/docs/publication/2120),
  AIAA 2013-2190
- S. H. Swift and K. L. Gee, [*Reanalysis of crackle perception data using logistic
  and logarithmic fits and sound quality metrics*](https://doi.org/10.1121/2.0001957),
  Proc. Mtgs. Acoust. 50, 040009 (2022)
