# nets2.sh: the two nets of the study themselves on the same files
cd ~/netgain; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
until grep -q NETSDONE nets.log; do sleep 20; done
for x in old=6294d947 new=2bfc4f3d; do n=${x%=*}; (cd nw && git checkout -q -f ${x#*=} && python3 ../rankpatch.py . && nice -n 15 cargo build --release -q -j2; cp target/release/rustduck ../nets-bin/$n; rm -f target/release/rustduck)
 for s in nodefens qfens; do (echo "evalf $s.txt"; echo quit) | ./nets-bin/$n | grep ^V | sed 's/^V //' > nets-out/$n.$s; done; done; echo NETS2DONE
