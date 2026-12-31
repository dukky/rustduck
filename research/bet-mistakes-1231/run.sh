#!/bin/bash
# run.sh: whole measuring run on the reserved server; the OpenBench worker is started again whatever happens
cd ~/mist; export PATH=$HOME/.cargo/bin:$PATH; V=$HOME/valceil/ve/bin/python
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again" >> run.log; }
until grep -q NETMEAN_END ~/netmean/wrap.log; do sleep 20; done; sleep 15
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) start" >> run.log
[ -s pos.tsv ] || $V sample.py 8500 4 >> run.log 2>&1
for s in screen second; do for a in 0 1 2 3; do nice -n 5 $V $s.py $a 4 2>> run.log & done; wait; echo "$(date -u +%FT%TZ) $s done" >> run.log; done
touch S2_DONE
# hold the machine for the analysis until told otherwise, at most 4 hours
for i in $(seq 480); do [ -e RELEASE ] && break; sleep 30; done
