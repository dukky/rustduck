# run3.sh: test 3, three forms; 60,000 units with half is the main one
V=venv/bin/python; $V an3.py 60000 .5 > res3.a 2>&1 & $V an3.py 20000 .5 > res3.b 2>&1 & $V an3.py 60000 .25 > res3.c 2>&1 & wait
