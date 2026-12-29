s=open("play.py").read()
s=s.replace("q=queue.Queue();[q.put(j) for j in J]","done={json.loads(l)['id'] for l in open('out.jsonl')} if __import__('os').path.exists('out.jsonl') else set();q=queue.Queue();[q.put(j) for j in J if j[1]['id'] not in done]")
open("play.py","w").write(s)
