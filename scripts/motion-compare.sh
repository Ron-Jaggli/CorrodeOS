#!/usr/bin/env bash
# A before | after GIF of one motion, from two sets of real frames:
#   scripts/motion-compare.sh SCENARIO BEFORE_DIR AFTER_DIR OUT.gif [CROP] [WIDTH] [FPS]
# BEFORE_DIR and AFTER_DIR are build/ of two checkouts that each ran
# `./corrode motion-capture SCENARIO=...`. CROP is crop=w:h:x:y. The frames are
# played at their own spacing's average, so the speed is the real one only
# approximately: times.txt in each directory has the true times.
set -euo pipefail
sc=$1 before=$2/motion-$1 after=$3/motion-$1 out=$4 crop=${5:-1280:800:0:0} width=${6:-640} fps=${7:-12}
ffmpeg -y -loglevel error \
  -framerate "$fps" -i "$before/f%02d.ppm" -framerate "$fps" -i "$after/f%02d.ppm" \
  -filter_complex "[0:v]crop=$crop,scale=$width:-1[a];[1:v]crop=$crop,scale=$width:-1[b];[a][b]hstack,split[x][y];[x]palettegen=max_colors=128[p];[y][p]paletteuse=dither=bayer:bayer_scale=4" \
  "$out"
echo "wrote $out ($(du -h "$out" | cut -f1))"
