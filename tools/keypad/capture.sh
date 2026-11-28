#!/bin/sh
# Record what the Keypad Pro sends during one investigation step.
#
#   tools/keypad/capture.sh <step> "<what you are about to do>" [port]
#
# Writes docs/hardware/reloop-keypad-pro/captures/<step>.txt: a header
# (date, kernel, the port, what was done) and aseqdump's output. Stop with
# Ctrl-C. Reads only: it sends nothing to the device.
set -eu

if [ $# -lt 2 ]; then
    echo "usage: $0 <step> \"<what you are about to do>\" [aseqdump port]" >&2
    exit 2
fi
step=$1
what=$2
here=$(cd "$(dirname "$0")/../.." && pwd)
out="$here/docs/hardware/reloop-keypad-pro/captures/$step.txt"

command -v aseqdump >/dev/null || { echo "aseqdump not found: install alsa-utils" >&2; exit 1; }

# The port: given, or the first one whose name mentions the device.
port=${3:-$(aseqdump -l | awk 'tolower($0) ~ /keypad/ {print $1; exit}')}
if [ -z "$port" ]; then
    echo "no port named like the Keypad Pro; pass one of:" >&2
    aseqdump -l >&2
    exit 1
fi
if [ -e "$out" ]; then
    echo "$out exists; move it away first" >&2
    exit 1
fi

{
    echo "# step:   $step"
    echo "# what:   $what"
    echo "# date:   $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "# kernel: $(uname -sr)"
    echo "# port:   $port"
    echo "# ports:"
    aseqdump -l | sed 's/^/#   /'
} > "$out"
echo "recording port $port to $out (Ctrl-C to stop)" >&2
aseqdump -p "$port" | tee -a "$out"
