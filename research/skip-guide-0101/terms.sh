# which small tables earn their place: each set fitted on the same games, read on the others
cd ~/skipguide0101; export LIGHT=1 KEEP=${KEEP:-6} OMP_NUM_THREADS=1
f(){ TERMS="$2" v/bin/python add.py a0 "" 1 t_$1.txt > t_$1.log 2>&1; echo "$1 $(grep -E 'held depth [13]' t_$1.log | sed 's/.*ADD//;s/(main.*//;s/ loss/\n loss/' | tr '\n' ' ' | tr -s ' ') $(grep cells t_$1.log)" >> terms.log; }
B="dpc dsK dec se hdc qdc kft kvg kz lo kw iyd TS kD dB kto kfr cud sm nsK gde"
f base "$B"; f dear "$B ax"; 
f sft "$B sft"; f dsv "$B dsv"; f tve "$B tve ftg"; f psd "$B psd"; f hs "$B hsK qsK"; f dft "$B dft dvk"; f sek "$B set sek"
