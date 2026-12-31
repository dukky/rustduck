# the sets of the tuning run
N=(today sum shuffled joint/1 joint/.5 joint/2 joint3/1 joint3/.5 joint3/2 margin/1/.25 margin/.5/.25 margin/1/.5 margin/.5/.5 own3/1 own3/.5 own3/2)
A=(o,2,100,0,t o,2,100,0,s s,2,100,0,s j,2,100,0,s j,2,50,0,s j,2,200,0,s j,3,100,0,s j,3,50,0,s j,3,200,0,s m,2,100,25,s m,2,50,25,s m,2,100,50,s m,2,50,50,s o,3,100,0,s o,3,50,0,s o,3,200,0,s)
(IFS=,; echo "${N[*]}" > tune.names); echo "${A[*]}" > tune.arms
