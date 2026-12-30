#!/bin/bash
# after build.sh: runs tests B and C, then the games (arms chosen by the rules)
cd ~/ml/b2 && mkdir -p out jud  # pos.txt, have.txt, main.txt and the scripts linked here
date -u
python3 arms.py run && python3 arms.py judge; date -u
~/ml/games.sh P35 1500 251 "option.Mix=35 option.MixKind=2 option.MixScale=1020"; date -u
~/ml/games.sh K10 1000 1001 "option.Mix=10 option.MixKind=1 option.MixScale=1121"; date -u
~/ml/games.sh both 2000 2001 "option.KeepChecks=1 option.LmrCheck1024=2048"; date -u
echo ALLDONE
