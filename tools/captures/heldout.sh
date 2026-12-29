#!/bin/bash
# held-out: 1M captures and 1M quiet positions, December 2023 (in neither net); then the controls' losses
cd ~/agent-runs/captures; N="nice -n 10 taskset -c 4-7"; B=https://huggingface.co/datasets/linrock
curl -sfL -r 0-59999999 $B/test80-2023/resolve/main/test80-2023-12-dec-2tb7p.min-v2.binpack.zst | ~/agent-runs/t80/bin/zstd -dc 2>/dev/null > dec.binpack
$N bin/binpack binpack dec.binpack dc.bin --only-captures > dec-c.log 2>&1; $N bin/binpack binpack dec.binpack dq.bin > dec-q.log 2>&1
python3 -c '
for a,b in (("dc","captures"),("dq","quiet")):
    x=open(a+".bin","rb").read(); n=len(x)//32; k=n//1000000
    open("heldout-"+b+".bin","wb").write(b"".join(x[i*32:i*32+32] for i in range(0,k*1000000,k))); print(b,n,k)'
rm -f dec.binpack dc.bin dq.bin; ls -l heldout-*; sha256sum heldout-* > heldout.sha
for v in captures quiet; do for n in a-s1:$(ls -d ~/agent-runs/net-night/a-s1/attempt-*/net.bin) a-s2:$(ls -d ~/agent-runs/net-night/a-s2/attempt-*/net.bin) own-60:$HOME/agent-runs/net-data/run/own-60/net.bin; do echo "$v ${n%%:*} $($N ~/agent-runs/net-data/bin/nd-eval eval --net ${n#*:} --val heldout-$v.bin --buckets 8 --king-buckets kb64-a --threads 2 | grep -oE "loss [0-9.]+")"; done; done | tee heldout.log
