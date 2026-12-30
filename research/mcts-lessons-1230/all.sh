#!/bin/bash
# waits until the server has been free for two minutes, then builds and runs tests B and C, then the games (arms chosen by the rules)
cd ~/ml; k=0; while [ $k -lt 4 ]; do if pgrep -x fastchess >/dev/null || pgrep -f 'two-bin|judge.py|games.py|m2.py' >/dev/null || systemctl is-active -q ob-worker; then k=0; else k=$((k+1)); fi; sleep 30; done
date -u; ./build.sh || exit 1
python3 arms.py time && python3 arms.py run && python3 arms.py judge; date -u
./games.sh P35 1500 251 "option.Mix=35 option.MixKind=2 option.MixScale=1020"; date -u
./games.sh K10 1000 1001 "option.Mix=10 option.MixKind=1 option.MixScale=1121"; date -u
./games.sh both 2000 2001 "option.KeepChecks=1 option.LmrCheck1024=2048"; date -u
echo ALLDONE
