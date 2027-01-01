# run2.sh: three more hours of labels for test 3
V=venv/bin/python; for a in 0 1 2 3; do $V gen3.py $a 4 10800 & done; wait; echo "$(date -u +%FT%TZ) labels 2" >> window.log
