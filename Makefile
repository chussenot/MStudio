# MStudio: compositions for the Sonomorph advanced engine.
#
#   make            compose and render every deliverable of Filament
#   make check      measure the render against the form (needs numpy)
#   make clean
#
# The engine is not vendored: it is fetched at a pinned commit and built
# once into .cache/ (needs git, cargo and a C compiler).

SONOMORPH_REPO ?= https://github.com/chussenot/sonomorph
SONOMORPH_REV  ?= e83e36254c5124da25e35c2e6c6c79734fb07083
ENGINE  := .cache/sonomorph
RENDER  := $(ENGINE)/target/release/sonomorph-render

PIECE   := compositions/filament
SCORE   := $(PIECE)/filament.score
SOURCES := $(PIECE)/compose.py $(PIECE)/palette.inc

all: renders/filament.qoa renders/filament.mp3

$(RENDER):
	mkdir -p .cache
	test -d $(ENGINE) || GIT_LFS_SKIP_SMUDGE=1 git clone $(SONOMORPH_REPO) $(ENGINE)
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

.PHONY: all check clean
