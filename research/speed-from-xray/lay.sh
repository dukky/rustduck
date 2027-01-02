# lay.sh SECS OUT ARRANGEMENTS NAME...: NAME... built and timed in some arrangements of the code; stops if two builds are the same file
cd ~/sfx; t=$1; o=$2; as=$3; shift 3
for L in $as; do export L; L=$L bash sb.sh "$@"; l=("${@/%/$L}"); d=$(cd v; md5sum "${l[@]}" | cut -c1-32 | sort | uniq -d | wc -l); [ $d = 0 ] || { echo SAME BINARIES; exit 1; }
cp v/$1$L v/null$L; bash sm.sh $t $o$L $1$L null$L "${l[@]:1}"; done; echo LAYDONE
