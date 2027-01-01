W=0.014; N=1400000
LR=2e-5 ./arm.sh V1 try.real.bin $N $W
LR=1e-4 ./arm.sh V2 try.real.bin $N $W
LR=1e-4 ./arm.sh T2 try.real.bin $N $W --thr real,0.1,50
LR=1e-4 ./arm.sh T3 try.real.bin $N $W --thr real,0.4,50
LR=1e-4 ./arm.sh S3 try.swap.bin $N $W --thr real,0.4,50
LR=1e-4 ./arm.sh W3 try.real.bin $N $W --thr weight,0.4,50
LR=1e-4 ./arm.sh P3 try.plant.bin $N $W --thr real,0.4,50
echo done
LR=1e-4 ./arm.sh S4 try.swap.bin $N $W --thr real,3,50
LR=1e-4 ./arm.sh P4 try.plant.bin $N $W --thr real,3,50
./arm.sh K3 try2.weak.bin $N $W --thr real,0.4,50
SEED=2 ./arm.sh Vb try.real.bin $N $W
SEED=2 ./arm.sh Tb try.real.bin $N $W --thr real,0.4,50
SEED=2 ./arm.sh Sb try.swap.bin $N $W --thr real,0.4,50
