cd ~/netgain; mkdir -p judges/p judges/o; cd judges
curl -sL -o p/plenty https://github.com/Yoshie2000/PlentyChess/releases/download/b-v8.0.0/PlentyChess-8.0.0-linux-bmi2; chmod +x p/plenty
git clone -q --depth 1 -b v16.0 https://github.com/gab8192/Obsidian o/src; curl -sL -o o/src/net87perm.bin https://github.com/gab8192/Obsidian-nets/releases/download/nets/net87perm.bin; sha256sum o/src/net87perm.bin
(cd o/src && nice make build=avx2-pext EXE=anchor > ../make.log 2>&1; cp anchor ../obsidian)
for e in p/plenty o/obsidian; do printf 'uci\nsetoption name Hash value 16\nisready\nposition startpos\ngo nodes 200000\n' | (cat; sleep 3; echo quit) | ./$e | grep -E "^id name|bestmove|depth" | tail -3; done
