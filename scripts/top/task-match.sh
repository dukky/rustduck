# ARG: "A,B,LIMIT,ROUNDS_PER_SHARD[,LIMIT_A] ...": A and B engine names; x:<engine>:<mul> = Rustduck 1.1's search with that engine's own evaluation.
set -e
wrap() {
  case "$1" in
    x:*) IFS=: read -r _ e m <<< "$1"
      case "$e" in
        stockfish-19) K="NNUE evaluation"; E="Final evaluation" ;;
        gaia-4.5.2) K="NNUE eval:"; E="Layer stack" ;;
        triumviratus-9.0) K="NNUE evaluation"; E="NNUE evaluation" ;;
        incipit-0.7.0) K="eval"; E="eval" ;;
        clover-9.1|plentychess-8.0.0) K=""; E="" ;;
        rd*) K="eval"; E="eval" ;;
      esac
      printf '#!/bin/sh\nexport RD_EXT_EVAL="%s" RD_EXT_MUL="%s" RD_EXT_KEY="%s" RD_EXT_END="%s"\nexec "%s"\n' "$PWD/engines/$e" "$m" "$K" "$E" "$PWD/engines/rd11" > "engines/x-$e"
      chmod +x "engines/x-$e"; echo "x-$e" ;;
    *) echo "$1" ;;
  esac
}
name() { case "$1" in rd11) echo rustduck ;; x-*) echo "rustduck-$1" ;; *) echo "$1" ;; esac; }
curl -sSfL --retry 6 --retry-all-errors -o fc.tar https://github.com/Disservin/fastchess/releases/download/v1.8.2-alpha/fastchess-linux-x86-64.tar
mkdir fc && tar -xf fc.tar -C fc
install -m 755 "$(find fc -type f -name fastchess | head -1)" ./fastchess
curl -sSfL --retry 6 --retry-all-errors -o book.zip https://github.com/official-stockfish/books/raw/master/UHO_Lichess_4852_v1.epd.zip
unzip -q book.zip
k=0
for spec in $ARG; do
  IFS=, read -r a b L R LA <<< "$spec"; k=$((k + 1)); LA=${LA:-$L}
  A=$(wrap "$a"); B=$(wrap "$b"); o="out/$A,$B,$L,$LA"; mkdir -p "$o"
  timeout "${MATCH_TIMEOUT:-19500}" ./fastchess -engine cmd="engines/$A" name="$(name "$A")" "$LA" -engine cmd="engines/$B" name="$(name "$B")" "$L" \
    -each proto=uci timemargin=0 option.Hash=256 option.Threads=1 -rounds "$R" -repeat -concurrency "$(nproc)" \
    -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -srand "$RUN_ID$SHARD$k" \
    -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -recover -ratinginterval 20 \
    -pgnout file="$o/games-$SHARD.pgn" > "$o/fastchess-$SHARD.log" 2>&1 || echo "::warning::fastchess status $?"
  echo "$spec: $(grep -E 'Ptnml' "$o/fastchess-$SHARD.log" | tail -1) $(grep -cE 'disconnect|stall|illegal|loses on time' "$o/fastchess-$SHARD.log") faults"
done
