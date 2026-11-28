#!/usr/bin/env bash
#
# Assemble docs/img/demo.gif from the frames `./corrode demo-capture` wrote to
# build/demo/NNNN.png. Runs on the host (needs ffmpeg), not in the container.
# Every frame is a real screendump from QEMU, taken back to back while the demo
# ran; nothing is drawn or composited. The frame rate is the one the capture
# actually achieved (frames divided by the time between the first and last).

set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
d=build/demo
fps=$(python3 - "$d" <<'PY'
import glob, os, sys
fs = sorted(glob.glob(sys.argv[1] + "/[0-9][0-9][0-9][0-9].png"))
t = [os.stat(f).st_mtime for f in fs]
print(round((len(fs) - 1) / (t[-1] - t[0]), 2))
PY
)
mkdir -p docs/img
# The last frame is held for two seconds, so the end of the loop can be read.
ffmpeg -loglevel error -y -framerate "$fps" -i $d/%04d.png \
    -vf "scale=800:-1:flags=lanczos,tpad=stop_mode=clone:stop_duration=2,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" \
    -loop 0 docs/img/demo.gif
echo "wrote docs/img/demo.gif at $fps frames a second"
