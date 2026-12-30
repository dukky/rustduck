export PATH=$HOME/.cargo/bin:$PATH
cd ~/inputdisc; date
( cd eng; RUSTFLAGS="-C target-cpu=native" cargo build --release 2>&1 | grep -E "^error|Finished" -A6 )
cp eng/target/release/rustduck bin/jnew; echo bench 14 | bin/jnew | tail -1
( cd t; rustc --edition 2024 -C opt-level=3 -C target-cpu=native screen.rs -o screen2 2>&1 | grep -E "^error" -A6 )
cd judges
git clone -q --depth 1 -b v16.0 https://github.com/gab8192/Obsidian src-obsidian
git clone -q --depth 1 -b b-v8.0.0 https://github.com/Yoshie2000/PlentyChess src-plenty
curl -sL -o src-obsidian/net87perm.bin https://github.com/gab8192/Obsidian-nets/releases/download/nets/net87perm.bin
curl -sL -o src-plenty/0178r.bin https://github.com/Yoshie2000/PlentyNetworks/releases/download/0178r/0178r.bin
echo "26cc34cc2f8df06d2c0c0cc0c2fade6cd354326c5c73e363fa6284d3e3362b16  src-obsidian/net87perm.bin
663e0531ac71c6c7c6d3bc4f1fac923bf69136f9786fa1da5c4ac25382aee54b  src-plenty/0178r.bin" | sha256sum -c
( cd src-obsidian; make build=avx2-pext EXE=anchor > ../ob.log 2>&1; cp anchor ../../bin/obsidian )
( cd src-plenty; make profile-build arch=bmi2 EXE=anchor CXX=g++ > ../pl.log 2>&1; cp anchor ../../bin/plenty )
cd ..; ls -la bin; date; echo BUILT
