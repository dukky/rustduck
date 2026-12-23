#!/bin/bash
# How the refit was run (server paths). Rules written before any refit loss was seen (23 Dec 13:25 UTC):
# - long games split by opening: fit 70%, choose 10%, test 20%; ordinary training positions: 10M fit
#   (seed 1223), another draw of 2M (seed 2312), first half choose, second half test.
# - (a) ordinary: the setting with the lowest loss on the choose half.
# - (b) long games: the lowest mean-target loss on the choose set among settings that raise the ordinary
#   loss (first 300k) by at most 0.00002.
# - pass, rounded net: test-set loss against scores AND results lower by more than 2 s.e. (by opening), and
#   val-g19 and T80 March not up by more than 0.00002. The test sets are read once per chosen net.
cd ~/agents/net-refit/run; S="$HOME/agents/slot.sh ./rt refit"; N="--net ship.bin"
while ps -eo args | grep -q "[r]t refit gram"; do sleep 5; done
[ "$(grep -c '^bucket' longA.log)" = 8 ] || { echo LONGFAIL; exit 1; }
echo LONGDONE $(date +%T)
$S gram $N --data fit.bin:2500000-5000000 --out ordA --add 1 --buckets 5,6,7 > ordA.1b.log 2>&1
echo ORD $(date +%T)
# (a) the net's own training data
$S solve $N --long longA --ord ordA --out candA --mu inf --ridge 0.3,3,30,300 --mix 0.5 > solveA.log 2>&1
$S score $N --cands candA --data held.bin:0-1000000 > chooseA.log 2>&1
echo ADONE $(date +%T)
# (b) long games
$S solve $N --long longA --ord ordA --out candB --mu 0,0.3,3 --ridge 0.3,3,30,300 --mix 0,0.5,1 > solveB.log 2>&1
$S score $N --cands candB --data long.txt:choose --data held.bin:0-300000 > chooseB.log 2>&1
echo BDONE $(date +%T)
