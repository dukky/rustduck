# run1.sh: test 1 and 2 (families), F's look at both moves, then the labels of test 3 for two and a half hours
V=venv/bin/python; say() { echo "$(date -u +%FT%TZ) $1" >> window.log; }
for a in 0 1 2 3; do $V fam.py $a 4 & done; wait; say families
for a in 0 1 2 3; do $V gap2.py $a 4 & done; wait; say gaps
for a in 0 1 2 3; do $V gen3.py $a 4 9000 & done; wait; say labels
