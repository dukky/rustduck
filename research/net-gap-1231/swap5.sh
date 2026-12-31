cd ~/netgap; touch STOP; while pgrep -f "[b]ash run4.sh" > /dev/null; do sleep 2; done; sleep 3; rm -f tried.txt STOP; MAXH=8 exec bash off.sh bash run5.sh
