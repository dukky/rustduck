#!/bin/bash
# Markers written by the first game.sh said nothing about the batch: check every finished one and write the number of openings.
cd ~/netgap; for m in games/*.done; do p=${m%.done}.pgn; [ -s "$p" ] || { rm "$m"; continue; }; r=$(grep -oE 'rounds [0-9]+' /dev/null; k=$(grep -c '^\[Result' "$p"); echo $((k / 2))); python3 elo.py --check "$p" "$r" && [ $((r % 100)) = 0 ] && echo "$r" > "$m" || { rm "$m"; echo "marker removed: $p"; }; done
