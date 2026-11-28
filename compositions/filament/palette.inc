# Filament: the band. Sonomorph's library gives the desk and the orchestra;
# these are the piece's own instruments, all on the studio's analog-style
# synth (there are no sampled drums, piano or electric bass in the library:
# see NOTES.md). Include after @library/instruments/desk.inc.

# A short bright plate for snare and claps (the sixth and last aux).
aux plate reverb preset=room rt60=1.0 predelay=0.012 size=0.42 damping=9000 lowcut=300 width=1.0 mod=0.25 gain=-2

# ---------------------------------------------------------------- drums
bus drums gain=0 hpf=28 comp=-14:3:0.003:0.09:2
inst kick        synth bus=drums gain=-5 wave=sine pitchenv=26 pitchtime=0.028 attack=0.0005 decay=0.22 sustain=0 release=0.05 drive=0.42
inst kick_top    synth bus=drums gain=-13 wave=triangle pitchenv=30 pitchtime=0.008 filter=hp cutoff=900 keytrack=0 attack=0.0003 decay=0.028 sustain=0 release=0.02
inst snare_body  synth bus=drums gain=-8 send=plate:-14 wave=triangle pitchenv=8 pitchtime=0.02 attack=0.0005 decay=0.1 sustain=0 release=0.05 drive=0.2
inst snare_noise synth bus=drums gain=-9 send=plate:-9 wave=noise filter=hp cutoff=1700 res=0.18 keytrack=0 velcutoff=0.6 attack=0.0005 decay=0.15 sustain=0 release=0.08
inst clap        synth bus=drums gain=-11 pan=0.1 send=plate:-7 wave=noise filter=bp cutoff=1350 res=0.32 keytrack=0 attack=0.0005 decay=0.1 sustain=0 release=0.09
inst hat_closed  synth bus=drums gain=-17 pan=-0.22 send=room:-16 wave=noise filter=hp cutoff=8200 res=0.22 keytrack=0 velcutoff=0.5 attack=0.0004 decay=0.036 sustain=0 release=0.025
inst hat_open    synth bus=drums gain=-17 pan=-0.22 send=room:-14 wave=noise filter=hp cutoff=7000 res=0.25 keytrack=0 attack=0.0004 decay=0.32 sustain=0 release=0.045
inst shaker      synth bus=drums gain=-22 pan=0.35 send=room:-14 wave=noise filter=bp cutoff=6200 res=0.38 keytrack=0 velcutoff=0.4 attack=0.007 decay=0.05 sustain=0 release=0.03
# Electronic percussion: a pitched sine tom, tuned to the harmony.
inst blip        synth bus=drums gain=-10 pan=0.3 send=echo:-12 send=room:-12 wave=sine pitchenv=10 pitchtime=0.035 attack=0.0005 decay=0.13 sustain=0 release=0.06 drive=0.15

# ----------------------------------------------------------------- bass
bus bass gain=-4 hpf=30 comp=-12:3:0.006:0.1:1.5
# The machine's sequenced bass: a ladder-filtered saw; its cutoff is automated.
inst seq_bass    synth bus=bass gain=-5 wave=saw stack=2 detune=5 spread=0 sub=0.5 filter=ladder cutoff=150 res=0.32 keytrack=0.4 fenv=2.3 fattack=0.001 fdecay=0.13 fsustain=0.1 frelease=0.08 velcutoff=1.1 drive=0.25 attack=0.002 decay=0.25 sustain=0.7 release=0.05
# The dancefloor's bass: rounder and melodic, mono with a short glide into
# overlapped notes (the closest the synth gets to a fingered electric bass).
inst disco_bass  synth bus=bass gain=-6 wave=pulse pw=0.42 sub=0.45 filter=lp cutoff=260 res=0.18 keytrack=0.45 fenv=2.2 fattack=0.002 fdecay=0.2 fsustain=0.2 frelease=0.1 velcutoff=1.0 drive=0.2 attack=0.003 decay=0.3 sustain=0.75 release=0.06 mono=1 glide=0.025

# ----------------------------------------------------- keyboards, comping
bus keys gain=0 hpf=110 peak=2600:0.8:1.5
# "Piano": a struck triangle body and a sine tine an octave up, layered by
# the composition. An electric-piano colour, not an acoustic grand.
inst keys_body   synth bus=keys gain=-8 pan=-0.12 send=stage:-11 send=hall:-16 wave=triangle stack=2 detune=3 spread=0.3 filter=lp cutoff=1000 res=0.05 keytrack=0.6 fenv=2.4 fattack=0.001 fdecay=0.45 fsustain=0.1 frelease=0.2 velcutoff=1.5 attack=0.002 decay=1.5 sustain=0 release=0.22
inst keys_tine   synth bus=keys gain=-17 pan=-0.12 send=stage:-10 send=hall:-14 wave=sine attack=0.001 decay=0.4 sustain=0 release=0.2
# Clavinet-like: a narrow pulse through a resonant band-pass, very short.
inst clav        synth bus=keys gain=-9 pan=0.32 send=room:-13 wave=pulse pw=0.17 filter=bp cutoff=1150 res=0.36 keytrack=0.7 fenv=1.8 fattack=0.001 fdecay=0.09 fsustain=0.2 frelease=0.05 velcutoff=1.0 drive=0.3 attack=0.001 decay=0.2 sustain=0.15 release=0.03
# Synth-brass stabs.
inst stab        synth bus=keys gain=-12 pan=-0.3 send=plate:-12 send=echo:-18 wave=saw stack=3 detune=11 spread=0.6 filter=lp cutoff=1300 res=0.15 keytrack=0.4 fenv=2.0 fattack=0.002 fdecay=0.13 fsustain=0.3 frelease=0.08 velcutoff=0.8 attack=0.003 decay=0.2 sustain=0.55 release=0.09

# ------------------------------------------- pads and sequences (pumped)
# The kick keys this bus's compressor: the pads breathe with the pulse.
bus synths gain=0 hpf=90 comp=-30:2.2:0.004:0.17 key=kick
inst pad_warm    synth bus=synths gain=-13 send=hall:-7 send=long:-14 wave=saw stack=5 detune=13 spread=0.85 filter=lp cutoff=950 res=0.1 keytrack=0.3 attack=0.7 decay=1.0 sustain=0.85 release=1.8 lfo1=tri:0.09:0 lfo1_cutoff=0.35 lfo2=sine:0.21:0.5 lfo2_pan=0.15
# The step sequencer / arpeggiator.
inst pluck       synth bus=synths gain=-11 pan=0.18 send=echo:-9 send=stage:-13 wave=pulse pw=0.3 stack=2 detune=5 spread=0.45 filter=lp cutoff=650 res=0.4 keytrack=0.55 fenv=2.4 fattack=0.001 fdecay=0.1 fsustain=0 frelease=0.05 velcutoff=0.9 attack=0.001 decay=0.17 sustain=0.15 release=0.05
# Bell-like sparkle with long echoes.
inst glass       synth bus=synths gain=-13 pan=-0.3 send=echo:-6 send=hall:-7 wave=triangle stack=2 detune=4 spread=0.6 filter=hp cutoff=450 keytrack=0.2 attack=0.001 decay=0.8 sustain=0 release=0.8
# A low bed for the opening.
inst drone       synth bus=synths gain=-15 send=long:-9 wave=saw stack=4 detune=6 spread=0.7 sub=0.4 noise=0.03 filter=ladder cutoff=240 res=0.28 keytrack=0.2 attack=3.0 decay=1.0 sustain=0.9 release=4.0 lfo1=sine:0.06:0 lfo1_cutoff=0.8
# Filtered noise for risers; its cutoff is automated.
inst air         synth bus=synths gain=-19 send=long:-7 wave=noise filter=bp cutoff=1800 res=0.4 keytrack=0 attack=1.2 decay=0.5 sustain=0.85 release=0.25

# ---------------------------------------------------------------- leads
bus leads gain=0 hpf=140
# The motif's voice: a warm ladder-filtered saw with a slow delayed vibrato.
inst lead_warm   synth bus=leads gain=-9 pan=0.05 send=echo:-9 send=hall:-11 wave=saw stack=2 detune=8 spread=0.25 sub=0.18 filter=ladder cutoff=780 res=0.24 keytrack=0.5 fenv=1.7 fattack=0.004 fdecay=0.38 fsustain=0.35 frelease=0.3 velcutoff=0.8 attack=0.005 decay=0.5 sustain=0.72 release=0.28 lfo1=sine:5.0:0.4 lfo1_pitch=6
# A brighter mono lead for counter-melodies and the climax.
inst lead_bright synth bus=leads gain=-13 pan=-0.1 send=echo:-11 send=hall:-9 wave=saw stack=3 detune=9 spread=0.4 filter=lp cutoff=2300 res=0.2 keytrack=0.5 attack=0.015 decay=0.4 sustain=0.8 release=0.3 glide=0.045 mono=1 lfo1=sine:5.3:0.3 lfo1_pitch=11
