#!/usr/bin/env bash
# A GIF (and a contact sheet) from build/motion-SCENARIO/, on the host:
#   scripts/motion-gif.sh SCENARIO [CROP] [FPS]
# CROP is ffmpeg's crop=w:h:x:y, to the part of the screen that moves.
set -euo pipefail
scenario=$1 crop=${2:-iw:ih:0:0} fps=${3:-8}
dir=build/motion-$scenario
ffmpeg -y -loglevel error -framerate "$fps" -i "$dir/f%02d.ppm" -vf "crop=$crop,split[a][b];[a]palettegen[p];[b][p]paletteuse" "$dir/$scenario.gif"
echo "wrote $dir/$scenario.gif"
