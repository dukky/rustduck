mkdir -p p1
venv/bin/python stream.py R p1/R 101 1000 1 r & venv/bin/python stream.py G p1/G 102 1000 1 g &
venv/bin/python stream.py C0 p1/C0r 103 1000 1 r & venv/bin/python stream.py O p1/O 104 180 1 r &
wait
