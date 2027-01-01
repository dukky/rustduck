S=/private/tmp/claude-501/s/808620566713/scratchpad; T=twin20k.ids:64
cat $S/pe/stat.sh | ~/rustduck-data/vssh nuremberg 'cat > ~/pe/stat.sh'
~/rustduck-data/vssh nuremberg "cd ~/pe; export RUSTDUCK_X=$2 RUSTDUCK_PAIR_LISTS=one.ids:64:stop1,one.ids:64,$T,twin100k.ids:64; bash stat.sh $1 '- 0 1 2 3' $3" | python3 $S/pe/stat.py -,nothing,none,t20k,t100k
