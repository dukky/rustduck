#!/bin/bash
# A.sh BIN ROUNDS: the standard set on france
S=/private/tmp/claude-501/s/808620566713/scratchpad; T=twin20k.ids:64
bash $S/pe/go.sh france $1 $2 -,-,-o,0,1,2,3,4,5,6,7 one.ids:64:stop2,one.ids:64:stop3,one.ids:64,$T:stop3,$T,$T:soon,$T:plain,twin200k.ids:64 null,null2,once,one-men,one-nobl,one-all,t20k-nobl,t20k,t20k-soon,t20k-plain,t200k
