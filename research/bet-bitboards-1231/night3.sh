#!/bin/bash
# Circuits for the engine, from all the data; eight threads.
cd ~/bb; F=$(ls log/n*.bin | paste -sd,); export LAB_T=8 LAB_NO=Xover,Yover,Xbat,XdiscQ
fit() { [ -s "fit-$1.log" ] && return; env LAB_OUT="$1$3" LAB_N=$4 $6 ./lab "$2" $F 99999999 $5 > "fit-$1.log" 2>&1; }
fit o32 eorder "" 32 cost
fit o12 eorder "" 12 cost
fit oshuf eorder "" 32 cost LAB_SHUF=1
fit cap eqcap .txt 24 circ
fit turn eturn .txt 24 circ
fit err eerror .txt 24 circ
touch night3.done
