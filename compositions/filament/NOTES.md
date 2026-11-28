# Filament

An original piece: a two-bar synthesizer motif that becomes a sequence, a
groove, a dancefloor arrangement, an orchestral movement and a tutti.
114 BPM, 4/4, 248 bars, 8:50 with its tail. F major, D minor for the
orchestra, G major for the finale.

Its model is architectural only (a long form that grows by layering, an
electronic rhythm that survives the orchestra's arrival). No melody,
bassline, rhythm or arrangement is taken from an existing recording.

## Structure

| Bars | Time | Section | What happens |
|---|---|---|---|
| 1–36 | 0:00 | **I. Filament** | A pad opens from a closed filter. The motif alone, two bars of sound and two of silence, answered by glass. A one-note pulse (C, common to every chord) appears; then a heartbeat kick, hats, a riser, and two beats of silence. |
| 37–80 | 1:16 | **II. The machine** | Four on the floor and a sequenced bass, eighths then walking sixteenths. The motif is stuttered into sixteenths, then displaced by an eighth, then harmonised in thirds. Arpeggios, tuned electronic percussion, a 3-against-4 glass line. Build on the dominant. |
| 81–128 | 2:48 | **III. The dancefloor** | Full kit, a melodic octave bass, clavinet comping, piano pushes, synth-brass stabs. A new eight-bar dance theme that quotes the motif's 3+3+2 rhythm. A thinner middle eight in call and response, the theme again in thirds, then a break: timpani roll and cymbal. |
| 129–192 | 4:30 | **IV. The orchestra** | Celli sing a theme built from the motif's contour at quarter speed; violins take it over a viola counter-line and pizzicato celli. Spiccato strings and a horn call, answered by the synth. Tremolo strings, low-brass hits, trumpet figures against a synth counter-melody. Subito piano, D minor turns to D major, a sixteen-bar crescendo on the dominant of G, two tutti chords, silence. |
| 193–248 | 6:44 | **V. Synthesis** | The motif a tone higher on lead, violins and trumpets over the full groove. Climax: the dance theme on trumpets and lead under a rising violin line. The arrangement comes apart layer by layer back to the opening pulse. Coda: the motif, which always stopped on the ninth, walks up to the tonic; a held G add9, a plucked low G. |

Harmony, one chord per bar:

- I–II: `Fmaj9 · Dm9 · Bbmaj9 · C9sus–C7`, two bars each, with two variants that walk the bass.
- III: `Bbmaj7 C Am7 Dm7 Gm7 C7 Fmaj7 F7/A` (the last bar turns to `A7/C#` to reach the middle eight).
- IV: `Dm Bbmaj7 F C/E Dm Bbmaj7 Gm7 A7`, then rising progressions, then `Dsus–D` and eight bars of `D9sus–D7`.
- V: I and III's progressions in G; the coda rests on `Gmaj9 · Cmaj9/G`.

## Instrumentation

| Role | Instrument | Source |
|---|---|---|
| Motif | `lead_warm`: ladder-filtered saw, delayed vibrato | synth, `palette.inc` |
| Counter-melody, octave doubling | `lead_bright`: mono saw with glide | synth |
| Sequenced bass | `seq_bass`: saw and sub through the ladder filter, cutoff automated | synth |
| Melodic bass | `disco_bass`: mono pulse with a short glide | synth |
| Sequencer / arpeggio | `pluck`, `glass` | synth |
| Drums | `kick` + `kick_top`, `snare_body` + `snare_noise`, `clap`, `hat_closed`, `hat_open`, `shaker`, `blip` | synth |
| Chords | `pad_warm`; `keys_body` + `keys_tine` ("piano"); `clav`; `stab` | synth |
| Strings | sustain, spiccato, tremolo, pizzicato: violins, violas, celli, basses | Sonomorph library (VSCO 2 CE) |
| Brass | horns, trumpets, trombones, tuba, sustained and staccato | library |
| Orchestral percussion | timpani and rolls, cymbal, cymbal crescendos, bass drum, gong | library |
| Atmosphere | `drone`, `air` (filtered-noise risers) | synth |

22 synth instruments and the library's 24: 46 of the engine's 48.

Mix: five buses of the piece's own (`drums`, `bass`, `keys`, `synths`,
`leads`) beside the library's `orchestra` and `percussion`. The pads and
sequences are compressed with the kick as key, so they breathe with the
pulse. Snare and claps go to a short plate, leads to the tempo-synced
echo and the hall. The master fader is automated per section ahead of the
library's glue compressor and −1 dBFS limiter.

## Measured

`make check`, on the committed score:

| Section | RMS (dBFS) |
|---|---|
| I, opening → heartbeat | −25.5 → −19.1 |
| II | −20.8 → −18.6 |
| III | −16.3 |
| IV, celli theme / horn call / tension | −18.0 / −16.0 / −15.5 |
| IV, subito piano → crescendo | −20.7 → −14.5 |
| V, return / climax | −14.1 / −13.3 |
| V, thinning → coda | −16 → −18.8 |

Peak −1.00 dBFS. The two silences (bar 36, bar 192) fall to −28 and
−41 dBFS over reverb tails. Every sampled note is inside its instrument's
recorded range, and the only notes outside both key and chord are bass
approach tones.

## Limits

What the engine and library could not do, and what was done instead:

1. **No patterns, sections or repeats in `.score`.** `compose.py` supplies
   them and emits plain notes. The smallest engine-side fix would be an
   `at <beat>` offset on `include`, which would let a pattern file be
   placed many times.
2. **No sampled drum kit.** The library's kit is orchestral (bass drum,
   cymbals, gong, anvil). Kick, snare, clap, hats and shaker are
   synthesized from sine, triangle and filtered noise. They read as a
   drum machine, not as acoustic drums.
3. **No piano, no electric bass, no clavinet.** "Piano" is a struck
   triangle with a sine tine: an electric-piano colour. The bass is a mono
   pulse synth. The clavinet is a narrow pulse through a band-pass.
4. **No woodwinds, harp or choir**, and one violin section: there is no
   divisi, so first/second violin writing is shared with the violas.
5. **One velocity layer on most articulations** (two on violin, cello and
   horn sustains). Crescendos are written as velocity and bus-gain ramps;
   the timbre does not brighten as a real section's would.
6. **Automation reaches gain, cutoff and pitch only.** No send, pan,
   resonance or reverb automation, and synth LFOs restart with a random
   phase on each note, so slow filter movement is written as ramps.
7. **The echo's time is fixed from the first tempo**, so the coda's
   ritardando does not slow it. Inaudible at that level, but real.
8. **Limits reached:** 46 of 48 instruments, all 8 buses, all 6 aux
   returns.

This render was mixed by measurement (levels, crest factor, spectrum,
stem balance), not by ear: nobody has listened to it yet. Balance and tone
choices that only a listener can judge (kick weight, how bright the
climax is, the level of the synthesized snare) are the first things to
revisit; each is one number in `palette.inc`.
