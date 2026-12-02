# MStudio: compositions for the Sonomorph advanced engine.
#
#   make            compose and render every deliverable of Filament
#   make check      measure the render against the form (needs numpy)
#   make clean
#   make control    test the control-surface crate and the studio
#   make play       play the live rig from the Reloop Keypad Pro
#
# The engine is not vendored: it is fetched at a pinned commit and built
# once into .cache/ (needs git, cargo and a C compiler).

SONOMORPH_REPO ?= https://github.com/chussenot/sonomorph
SONOMORPH_REV  ?= 4406271e35cf11d2c1670f6a72948e7bb6757f14
ENGINE  := .cache/sonomorph
RENDER  := $(ENGINE)/target/release/sonomorph-render

PIECE   := compositions/filament
SCORE   := $(PIECE)/filament.score
SOURCES := $(PIECE)/compose.py $(PIECE)/palette.inc

all: renders/filament.qoa renders/filament.mp3

# Rebuilt when the pin above changes.
$(RENDER): Makefile
	mkdir -p .cache
	test -d $(ENGINE) || GIT_LFS_SKIP_SMUDGE=1 git clone $(SONOMORPH_REPO) $(ENGINE)
	git -C $(ENGINE) cat-file -e $(SONOMORPH_REV) 2>/dev/null || git -C $(ENGINE) fetch --quiet origin
	git -C $(ENGINE) checkout --quiet $(SONOMORPH_REV)
	cd $(ENGINE) && cargo build --release --features render,render-advanced --bin sonomorph-render

$(SCORE): $(SOURCES)
	python3 $(PIECE)/compose.py

# The engine's own music format (what a game embeds), and a WAV to work from.
renders/filament.qoa: $(SCORE) $(RENDER)
	mkdir -p renders
	$(RENDER) $(SCORE) $@

renders/filament.wav: $(SCORE) $(RENDER)
	mkdir -p renders
	$(RENDER) $(SCORE) $@

# For listening anywhere. Not an engine format: ffmpeg encodes the WAV.
renders/filament.mp3: renders/filament.wav
	ffmpeg -v error -y -i $< -codec:a libmp3lame -b:a 192k $@

check: renders/filament.wav
	python3 tools/analyze.py $< --bars 8

clean:
	rm -f renders/filament.wav

control:
	cd control && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
	cd studio && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# Play the live rig from the Keypad Pro. Needs a Sonomorph checkout next to
# this repository (studio/Cargo.toml) and, on Linux, the ALSA headers.
play:
	cd studio && cargo run --release -- $(ARGS)

.PHONY: all check clean control play
