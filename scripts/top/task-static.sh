# ARG: "SRC ENGINE[:d1] ..."
set -e
set -- $ARG; src=$1; shift
python3 -I scripts/top/static_eval.py scripts/top/data/$src out "$@"
