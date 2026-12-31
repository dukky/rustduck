from ev import *
D='/Users/andreasholley/rustduck-data/'
F=[l.strip() for l in open('q.fen')]
full=desc('kfull','shipped.net',sub=[(r'^first      16','first      32'),(r'^straight   last','straight   none'),(r'^linear     no','linear     yes')])
import subprocess
for k,d,f in [('kb64a-full',full,D+'kb64a-full/fine.bin'),('kb64a-mix',DD/'shipped.net',D+'kb64a-mix/packed.bin')]:
    try:
        n=N(d,f); v=np.array([n.ev(x) for x in F]); np.save(f'all/{k}.npy',v); print(k,v[:4].round(1))
    except Exception as e: print(k,repr(e))
