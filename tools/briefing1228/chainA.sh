cd ~/agent-runs/briefing1228
(cd src; git checkout -q -f 6294d9473b2ca81536924e81800508bbed7820c8; git clean -fdq src; git apply ../br.patch; RUSTFLAGS="-C target-cpu=native" ~/.cargo/bin/cargo build --release --quiet 2>/dev/null; cp target/release/rustduck ../br-bin)
bash runA.sh $PWD 8 400 3200 20000
OPENBLAS_NUM_THREADS=1 venv/bin/python anaA2.py lines 7
