#!/bin/bash
# sendd.sh NAME: desktop, with symbols
S=/private/tmp/claude-501/s/808620566713/scratchpad; export COPYFILE_DISABLE=1
cd $S/pair-engine; tar czf - src scripts tests net Cargo.toml Cargo.lock | ssh -o BatchMode=yes -o ConnectTimeout=10 $DESKTOP 'cd ~/agent-runs/pair-engine/src && tar xzmf - 2>/dev/null'
cd $S/pe; tar czf - *.ids g60.txt | ssh -o BatchMode=yes -o ConnectTimeout=10 $DESKTOP 'cd ~/agent-runs/pair-engine && tar xzmf - 2>/dev/null'
~/rustduck-data/dssh "cd ~/agent-runs/pair-engine/src; export PATH=\$HOME/.cargo/bin:\$PATH RUSTFLAGS='-C target-cpu=native' PAIR_MEASURE=1 CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=true; rm -f target/release/rustduck ../bin-$1; nice -n 19 taskset -c 8-11 cargo build --release -j4 2>&1 | grep -E '^error' -A8; cp target/release/rustduck ../bin-$1; ls -la ../bin-$1"
