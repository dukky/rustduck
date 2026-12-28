set -e
cd $1; T=${2:-}
[ -d src ] || git clone -q https://github.com/dukky/rustduck src
cd src; git checkout -q -f 6294d9473b2ca81536924e81800508bbed7820c8
export RUSTFLAGS="-C target-cpu=native" PATH=$HOME/.cargo/bin:$PATH
$T cargo build --release --quiet 2>/dev/null; cp target/release/rustduck ../main-bin
git apply ../br.patch; $T cargo build --release --quiet 2>/dev/null; cp target/release/rustduck ../br-bin
git checkout -q -f v1.0; git clean -fdq src; $T cargo build --release --quiet 2>/dev/null; cp target/release/rustduck ../old-bin
cd ..; for b in main br old; do echo $b; printf 'bench\nquit\n' | ./$b-bin | tail -2; done
[ -d venv ] || { python3 -m venv --without-pip venv; curl -sS https://bootstrap.pypa.io/get-pip.py | venv/bin/python - -q; venv/bin/pip install -q numpy scipy scikit-learn; }
venv/bin/python -c 'import sklearn;print(sklearn.__version__)'; echo SETUPDONE
