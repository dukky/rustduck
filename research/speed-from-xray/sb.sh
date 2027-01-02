# sb.sh [L=B|C] NAME...: builds NAME.tgz over the sources
cd ~/sfx; export PATH=$HOME/.cargo/bin:$PATH; mkdir -p v; case $L in B) F="-C llvm-args=-align-all-nofallthru-blocks=5";; C) F="-C llvm-args=-align-all-functions=6";; esac
for n in "$@"; do rm -rf src/src; tar xzf $n.tgz -C src; find src/src -type f -exec touch {} +; (cd src; RUSTFLAGS="-C target-cpu=native $F" CARGO_TARGET_DIR=$HOME/sfx/t$L cargo build --release 2>&1 | grep -A12 ^error); cp t$L/release/rustduck v/$n$L; echo $n$L $(echo bench | v/$n$L | tail -1); done
