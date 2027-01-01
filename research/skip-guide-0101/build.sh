# build.sh NAME : plain and logging builds on the server
cd ~/skipguide0101/src; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; nice -10 cargo build -j2 --release --features limit 2>&1 | grep -E "^error|Finished" -A5; cp target/release/rustduck ../lt_$1;  nice -10 cargo build -j2 --release 2>&1 | grep -E "^error|Finished" -A5; cp target/release/rustduck ../$1; cd ..
for g in 0 1 2 3; do printf "setoption name Guide value $g\nbench\nquit\n" | ./$1 | tail -1; done
