# the three nets of section "Games for V"
export LR=1e-4; mkdir -p vnets
./tr.sh vnets/v-small.bin 1400000 1 --data try.real.bin --data ord --data-weight 0.014 > v-small.log 2>&1; rm -f vnets/v-small.ckpt vnets/v-small.e1.bin vnets/v-small.e1.bin.rel; echo "v-small $(./val.sh vnets/v-small)"
./tr.sh vnets/v-large.bin 7045316 1 --data big.real.bin --data ord --data-weight 0.0698 > v-large.log 2>&1; rm -f vnets/v-large.ckpt vnets/v-large.e1.bin vnets/v-large.e1.bin.rel; echo "v-large $(./val.sh vnets/v-large)"
./tr.sh vnets/v-mixed.bin 7045316 1 --data big.real.bin --data-weight 0.2 --data ord --data-weight 0.1256 > v-mixed.log 2>&1; rm -f vnets/v-mixed.ckpt vnets/v-mixed.e1.bin vnets/v-mixed.e1.bin.rel; echo "v-mixed $(./val.sh vnets/v-mixed)"
echo done
./tr.sh vnets/v-none.bin 7045316 1 --data ord
