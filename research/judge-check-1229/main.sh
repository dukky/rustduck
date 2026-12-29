cd ~/judge1229; mkdir -p full; grep -v -E "^(fdd|018|d14|6e2) " arms.txt > arms_run.txt; cp arms.txt arms_all.txt; cp arms_run.txt arms.txt
printf "A 74346e25 1000000 Hash=64\nS3 sf19 300000 Hash=64 UCI_ShowWDL=true\n" > judges.txt
for a in 500 2500 5000 7500; do b=2500; [ $a = 2500 ] && b=5000; [ $a = 5000 ] && b=7500; [ $a = 7500 ] && b=10000
 python3 run.py arms $a $b && python3 run.py judge $a $b || { echo FAILED; break; }; echo CHUNK $b; done
# the old net as judge, on the arms where nets of another kind meet
grep -E "^(main|prev|n-rel512c|n-as1|c93) " arms_all.txt > arms.txt; echo "P 6294d947 1000000 Hash=64" > judges.txt
python3 run.py judge 500 10000 || echo FAILED
sudo systemctl start ob-worker; echo ob-worker $(systemctl is-active ob-worker); echo ALLDONE
