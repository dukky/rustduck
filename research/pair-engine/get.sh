S=/private/tmp/claude-501/s/808620566713/scratchpad; mkdir -p $S/pe/$1; ~/rustduck-data/vssh $1 "cd ~/pe; tar czf - $2" | tar xzf - -C $S/pe/$1
