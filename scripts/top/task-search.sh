# ARG: "SRC ENGINE:NODES[:Opt=V] ..." with SRC a file of scripts/top/data without .jsonl.gz
set -e
set -- $ARG; src=$1; shift
for x in "$@"; do
  IFS=: read -r e n o <<< "$x"
  python3 -I scripts/top/search.py "$PWD/engines/$e" "$n" "scripts/top/data/$src.jsonl.gz" "out/$src.$e.$n.$SHARD.txt.gz" $o
done
