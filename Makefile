# Build wrapper for OpenBench workers (and anyone who prefers make).
#   make                        -> ./rustduck (native CPU flags)
#   make EXE=Rustduck-abcd1234  -> that file name
#   make EVALFILE=/path/net.bin -> embed that net instead of net/nnue.bin
# CC / CXX (passed by OpenBench) are ignored: this is a Rust crate built with cargo.
# EVALFILE swaps net/nnue.bin only for the build and puts the committed net back afterwards.

EXE      ?= rustduck
EVALFILE ?=
CARGO    ?= cargo
RUSTFLAGS_NATIVE ?= -C target-cpu=native

.PHONY: default clean

default:
	@set -e; \
	if [ -n "$(EVALFILE)" ]; then \
		cp net/nnue.bin .net-committed.bin; \
		trap 'mv -f .net-committed.bin net/nnue.bin' EXIT; \
		cp "$(EVALFILE)" net/nnue.bin; \
	fi; \
	RUSTFLAGS="$(RUSTFLAGS_NATIVE)" $(CARGO) build --release --quiet; \
	cp target/release/rustduck "$(EXE)"

clean:
	$(CARGO) clean
