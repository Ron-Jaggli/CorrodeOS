#!/usr/bin/env bash
#
# Assemble docs/img/demo.gif from the frames `./corrode demo-capture` wrote to
# build/demo/*.ppm. Runs on the host (needs ffmpeg), not in the container.
# Every frame is a real screendump from QEMU; nothing is drawn or composited.

set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
d=build/demo
ls $d/*.ppm >/dev/null
for f in $d/*.ppm; do ffmpeg -loglevel error -y -i "$f" "${f%.ppm}.png"; done
mkdir -p docs/img
ffmpeg -loglevel error -y -framerate 1/2.2 -i $d/%02d.png \
    -vf "scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
    -loop 0 docs/img/demo.gif
cp $d/05.png docs/img/windows-program.png
cp $d/03.png docs/img/prompt.png
cp $d/01.png docs/img/desktop.png
echo "wrote docs/img/demo.gif"
