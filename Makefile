# Build wrapper for OpenBench workers (and anyone who prefers make).
#   make                        -> ./rustduck (native CPU flags)
#   make EXE=Rustduck-abcd1234  -> that file name
#   make EVALFILE=/path/net.bin -> embed that net instead of net/nnue.bin and net/rel.bin (relation rows
#                                  follow the net in the one file, if it has any: src/rel.rs)
# CC / CXX (passed by OpenBench) are ignored: this is a Rust crate built with cargo.
# EVALFILE swaps the net only for the build and puts the committed files back afterwards.

EXE      ?= rustduck
EVALFILE ?=
CARGO    ?= cargo
RUSTFLAGS_NATIVE ?= -C target-cpu=native

.PHONY: default clean

default:
	@set -e; \
	if [ -n "$(EVALFILE)" ]; then \
		cp net/nnue.bin .net-committed.bin; \
		cp net/rel.bin .rel-committed.bin; \
		trap 'mv -f .net-committed.bin net/nnue.bin; mv -f .rel-committed.bin net/rel.bin' EXIT; \
		cp "$(EVALFILE)" net/nnue.bin; \
		: > net/rel.bin; \
	fi; \
	RUSTFLAGS="$(RUSTFLAGS_NATIVE)" $(CARGO) build --release --quiet; \
	cp target/release/rustduck "$(EXE)"

clean:
	$(CARGO) clean
