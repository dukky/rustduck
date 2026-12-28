# One run: regression on matched labels, memory of matched labels first, then older ones. Ends by 23:40 UTC.
cd ~/agent-runs/similar1228; mkdir -p outE; cp outA/deep.txt outE/
L=~/rustduck-data/local; V=$(find ~/rustduck-data/vps /mnt/e/vps-1220 -name "*.rfp" -size +1M | grep -v ls | awk -F/ '!s[$NF]++')
B=eng/target/release/rustduck; N="nice -19 taskset -c 4-7"
LEFT=$(( $(date -u -d "2026-12-28 23:36" +%s) - $(date +%s) ))
ROUNDS=9 TKEEP=4 KEEP=3 $N $B simstudy run outE $LEFT ~/rustduck-data/val-g19.bin $V $L/D203[1-6].rfp $L/D2039.rfp $L/D204[0-4].rfp $L/D2049.rfp $L/D205[0-8].rfp $L/D207[12].rfp $L/D208[0-4].rfp $L/D210[01].rfp > outE/run.log 2>&1
$N $B simstudy ana outE > outE/ana.txt 2>&1
date -u > outE/done
