set -e
D=~/agent-runs/similar1228; cd $D
[ -d eng ] || git clone -q --depth 1 https://github.com/dukky/rustduck.git eng
cd eng; git log --oneline -1 | cat
git checkout -q src Cargo.toml
cp ../simstudy.rs src/simstudy.rs
cat ../head_add.rs >> src/nnue_head.rs
printf '\n#[path = "simstudy.rs"]\npub(crate) mod simstudy;\n' >> src/nnue.rs
printf '\n[dependencies]\nnnue-trainer = { path = "tools/nnue-trainer" }\n' >> Cargo.toml
python3 - <<'P'
s=open('src/main.rs').read()
s=s.replace("fn main() {\n","fn main() {\n    let a: Vec<String> = std::env::args().skip(1).collect();\n    if a.first().is_some_and(|x| x == \"simstudy\") {\n        return nnue::simstudy::main(&a[1..]);\n    }\n",1)
open('src/main.rs','w').write(s)
P
RUSTFLAGS="-C target-cpu=native" nice -19 taskset -c 4-7 ~/.cargo/bin/cargo build --release 2>&1 | grep -E "^error|^  *-->|Finished|^  *\|  *\^|expected|found" | head -50
