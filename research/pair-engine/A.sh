#!/bin/bash
# A.sh HOST BIN ROUNDS: the standard set, without classes
S=/private/tmp/claude-501/s/808620566713/scratchpad; T=twin20k.ids
bash $S/pe/go.sh $1 $2 $3 -,-,0,1,2,3,4,5 one.ids:64:stop1,one.ids:64,$T:64,twin100k.ids:64,$T:128,$T:512 null,null2,nothing,none,t20k,t100k,t20k-128,t20k-512
