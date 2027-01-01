#!/bin/bash
# bark.sh NEWSHA OLDSHA SECONDS: the through-blocker inputs on AVX2. Builds in two arrangements, all engines in turn on two processors.
# Takes about 300 MB an engine and processor: on 8 GB the second process died (1 January). Fewer engines at a time there.
# The worker of this box is off while it runs and started again whatever happens.
cd ~/xray-speed || exit 1
export PATH=$HOME/.cargo/bin:$PATH
mkdir -p v nets
back() { sudo systemctl start ob-worker; echo "$(date -u +%T) worker $(systemctl is-active ob-worker)"; }
# If even this script is killed, systemd starts the worker by itself.
sudo systemctl stop xray-speed-guard.timer 2>/dev/null
sudo systemd-run --unit=xray-speed-guard-$$ --on-active=10800 systemctl start ob-worker
trap back EXIT
trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker
date -u +%T
for d in new old; do [ -d $d ] || git clone -q https://github.com/dukky/rustduck.git $d; done
(cd new && git fetch -q && git checkout -q --detach "$1") || exit 1
(cd old && git fetch -q && git checkout -q --detach "$2") || exit 1
net() { [ -f nets/$1.bin ] || (cd new && o=$1 && shift && python3 -I scripts/diag/pawn-pairs/make_net.py ../nets/$o.bin "$@"); }
net x --set none --xray 0
net xl --set none --xray 0 --xray-lean
net x64 --set none --xray 0 --xray-cols 64
net xl64 --set none --xray 0 --xray-cols 64 --xray-lean
net pf --cols 64 --files 0 --files-side right
net pfx --cols 64 --files 0 --files-side right --xray 0
net pfxl --cols 64 --files 0 --files-side right --xray 0 --xray-lean
build() { # NAME DIR NET ARRANGEMENT FLAGS
  n=; [ "$3" = - ] || n=$HOME/xray-speed/nets/$3.bin
  (cd "$2" && make -s RUSTFLAGS_NATIVE="-C target-cpu=native $5" EVALFILE="$n" EXE="$HOME/xray-speed/v/$1-$4" 2>&1 | grep -A9 '^error')
  echo "$1-$4 $(echo bench | "v/$1-$4" | tail -1)"
}
names="main null old512 new512 lean512 old64 new64 lean64 pf pfx pfxl"
for a in A B; do
  f=; [ $a = B ] && f="-C llvm-args=-align-all-nofallthru-blocks=5"
  build main new - $a "$f"; cp v/main-$a v/null-$a
  build old512 old x $a "$f"; build new512 new x $a "$f"; build lean512 new xl $a "$f"
  build old64 old x64 $a "$f"; build new64 new x64 $a "$f"; build lean64 new xl64 $a "$f"
  build pf new pf $a "$f"; build pfx new pfx $a "$f"; build pfxl new pfxl $a "$f"
  date -u +%T
  l=(); for n in $names; do l+=("$n=v/$n-$a"); done
  for c in 1 3; do python3 mq2.py --cpu $c --max "$3" --json g-$a-$c.json g60.txt "${l[@]}" > g-$a-$c.out 2>&1 & done
  wait
  date -u +%T
  python3 mq2.py --report main g-$a-1.json g-$a-3.json
done
echo MEASURED
