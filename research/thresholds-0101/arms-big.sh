N=7045316; W=$(python3 -c "print(round(3522658/50.5e6,4))"); export LR=1e-4
./arm.sh Vbig big.real.bin $N $W
./arm.sh Tbig big.real.bin $N $W --thr real,0.4,50
./arm.sh Sbig big.swap.bin $N $W --thr real,0.4,50
echo done
