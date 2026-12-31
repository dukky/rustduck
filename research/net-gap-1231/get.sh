#!/bin/bash
# Published binaries of other engines, checked by their published hashes; nothing of theirs is opened or read. Obsidian: built blind, as in setup-judges.sh.
cd ~/netgap/eng || exit 1
g() { [ -s "$1" ] || curl -sSfL --retry 4 -o "$1" "$2"; echo "$3  $1" | sha256sum -c - || exit 1; }
U=https://github.com
g gaia.file $U/jromang/gaiachess/releases/download/v4.5.2/gaiachess-linux-universal ed32fddcb86436becb80b31a4f72dc40bfc3f8f7a799c645f7a18969e48f5046
g triumviratus-9.0 $U/Tors3/Triumviratus/releases/download/v9.0/Triumviratus_9.0_linux_avx2 5eabe7a54494c22eb14462513a41991279220283dea693851621f753cb435e4b
g sf18.tar $U/official-stockfish/Stockfish/releases/download/sf_18/stockfish-ubuntu-x86-64-bmi2.tar 7b200a3cd8ae6e2b07386cd213058edc91faf05ff77db68604d2f5143c56b69e
g sf19.tgz $U/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz 9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f
for t in "sf18.tar stockfish-18" "sf19.tgz stockfish-19"; do set -- $t
  b=$(tar tf $1 | grep -E 'stockfish-(ubuntu|linux)[^/]*$' | grep -vE '\.(txt|md)$' | head -1); echo "$1: $b"; [ -s $2 ] || tar xOf $1 "$b" > $2; done
rm -f sf18.tar sf19.tgz
cp -n ~/netgain/judges/o/obsidian obsidian-16.0; cp -n ~/netgain/judges/p/plenty plentychess-8.0.0
printf '#!/bin/sh\nd=$(dirname "$0")\nexec env GAIA_SIMD=avx2 LD_LIBRARY_PATH="$d" "$d/gaia.file" "$@"\n' > gaia-4.5.2
chmod +x *; ls -la
grep -v '^#' ../more.tsv | while read -r n u h; do
  case $n in gaia-*) g $n.file $u $h; printf '#!/bin/sh\nd=$(dirname "$0")\nexec env GAIA_SIMD=avx2 LD_LIBRARY_PATH="$d" "$d/'$n'.file" "$@"\n' > $n ;; *) g $n $u $h ;; esac; chmod +x $n*; done
