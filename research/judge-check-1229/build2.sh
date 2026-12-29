cd ~/judge1229; until grep -q PREPDONE prep.log; do sleep 10; done
export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/judge1229/target
for x in 113532e5:C4BD903F df9c69fa:731F4B51 54b8bd2b:E83380EB c1a2e8a4:8C39BA5D a7d2be11:DF498296 ccac5881:B30DE8C0 828cb9da:38571A7D 0cd24728:EF76AE29 62651295:EF76AE29; do
 s=${x%:*}; [ -x bin/$s ] && continue
 cd src; git checkout -q -f $(grep ^$s ../shas.txt); cp ../nets/${x#*:} net/nnue.bin; rm -f ../target/release/rustduck
 cargo build --release --quiet 2>&1 | grep -A3 ^error; cp ../target/release/rustduck ../bin/$s; cd ..
done
# signature of every arm: bench after its options
grep -v "^#" arms.txt | while read n b nodes o; do
 e=""; u=""; for t in $o; do case $t in \$*) e="$e ${t#\$}";; *) u="$u""setoption name ${t%%=*} value ${t#*=}\n";; esac; done
 echo "$n $(printf "setoption name Hash value 32\n${u}bench\nquit\n" | env $e bin/$b | grep -E "nps|rror|ould not" | tr '\n' ' ')"
done > sig.txt 2>&1
echo SIGDONE
