#!/bin/bash
# Engines without a Linux binary: built from their tagged source without opening a file of it. blind.sh integral|caissa
mkdir -p ~/netgap/bld; cd ~/netgap/bld || exit 1
case $1 in
integral) git clone -q --depth 1 -b v8 https://github.com/aronpetko/integral i; cd i && ls && nice make -j3 > ../i.log 2>&1; tail -3 ../i.log; ls -la | head -30 ;;
caissa) git clone -q --depth 1 -b 2.0 https://github.com/Witek902/Caissa c; cd c && ls && ls src; cd src && nice make -j3 > ../../c.log 2>&1; tail -3 ../../c.log; ls -la | head -40 ;;
esac
