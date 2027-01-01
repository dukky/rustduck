for n in main plain; do [ $n = plain ] && L=300 || L=; python3 run.py $n $L; echo "$n $(wc -l < out/$n.txt) $(date -u +%T)"; done
. ve/bin/activate; python3 an.py need
# repeat of 30 stored judgements, as a check
sort -R --random-source=arch.txt arch.txt | awk -F'\t' '$2!="None" && $3!="None"' | head -30 > rep.src
python3 - <<'P'
import gzip, json, judge
X = {x['id']: x for x in map(json.loads, gzip.open('pick.jsonl.gz', 'rt'))}; e = [judge.start(b) for b in judge.B]; same = 0; dd = []
for l in open('rep.src'):
    k, a, b = l.rstrip('\n').split('\t'); i, m = k.rsplit('|', 1); r = [judge.val(p, X[i], m) for p in e]; same += r == [int(a), int(b)]; dd += [abs(r[0] - int(a)), abs(r[1] - int(b))]
print('repeat of 30 stored judgements: identical', same, 'mean difference', sum(dd) / len(dd), 'largest', max(dd))
P
python3 judge.py; echo "judged $(date -u +%T)"
for n in gap noise careful hce rd10 rel512c wide lc0kb64 own60kb64 mcts lc0kb64-100 rel512c-100; do python3 run.py $n; echo "$n $(wc -l < out/$n.txt) $(date -u +%T)"; done
echo PARTADONE
