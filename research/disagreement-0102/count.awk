# Rates by depth and by what today's rule does. Fields: kind weight then COLS of rows.py
$1=="G"{t+=$2}
$1=="R"{ if($20==0){drop++; next} c=($6>=$9); k=$3" "(c?"cut":"kept"); n[k]++; w[k]+=$2; s[k]+=$2*$32; if($30<0)a[k]++; if($31<0)b[k]++; if($31<0&&$39<=0&&$39!=-99999)e[k]++; if($31==-99999||$30==-99999)u[k]++}
$1=="Q"{k=$3" Q"; n[k]++; w[k]+=$2; s[k]+=$2*($32-$35); if($30>0)a[k]++; if($31>0)b[k]++; if($30>0&&$31>0)e[k]++}
END{print "nodes",t,"not from the move loop",drop; for(k in n) printf "%s rows %d weighted %.0f saved/all nodes %.2f%% wrong+0 %.2f%% wrong+2 %.2f%% costly %.2f%% (%d) unknown %d\n",k,n[k],w[k],100*s[k]/t,100*a[k]/n[k],100*b[k]/n[k],100*e[k]/n[k],e[k],u[k]}
