#!/bin/bash
# send.sh HOST NAME [count]: sources there and built in the background
S=/private/tmp/claude-501/s/808620566713/scratchpad; cd $S/pair-engine
COPYFILE_DISABLE=1 tar czf - src scripts tests net Cargo.toml Cargo.lock $(ls build.rs 2>/dev/null) tools/nnue-trainer/src/found.rs 2>/dev/null | ~/rustduck-data/vssh $1 'mkdir -p ~/pe/src && tar xzmf - -C ~/pe/src'
(cd $S/pe; COPYFILE_DISABLE=1 tar czf - *.ids g60.txt *.sh | ~/rustduck-data/vssh $1 'tar xzmf - -C ~/pe')
~/rustduck-data/vssh $1 "bash ~/pe/build.sh $2 $3"
