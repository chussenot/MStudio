# Filament: the piece's own instruments, on the studio's analog-style synth.
# The drum machine, the bass, the "piano", the clavinet and the stabs come
# from Sonomorph's library (drumkit.inc, band.inc), which grew out of this
# file. Include after desk.inc, drumkit.inc and band.inc: these use the
# `bass` bus and are keyed by `kit_kick`.

# The machine's sequenced bass: a ladder-filtered saw; its cutoff is automated.
inst seq_bass    synth bus=bass gain=-5 wave=saw stack=2 detune=5 spread=0 sub=0.5 filter=ladder cutoff=150 res=0.32 keytrack=0.4 fenv=2.3 fattack=0.001 fdecay=0.13 fsustain=0.1 frelease=0.08 velcutoff=1.1 drive=0.25 attack=0.002 decay=0.25 sustain=0.7 release=0.05

# ------------------------------------------- pads and sequences (pumped)
# The kick keys this bus's compressor: the pads breathe with the pulse.
bus synths gain=0 hpf=90 comp=-30:2.2:0.004:0.17 key=kit_kick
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
