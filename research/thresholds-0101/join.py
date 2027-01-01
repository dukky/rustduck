"""join.py NET.bin OUT.net: the trainer's plain 16-bit net and its relation rows as one file for EvalFile (piece rows stay 16-bit: any change of a weight is kept; slower, same play)"""
import os, sys; sys.path.insert(0, os.environ.get('SCRIPTS', os.path.join(os.path.dirname(__file__), '../../scripts')))
from net_pack import rows_to_engine
n = open(sys.argv[1], 'rb').read(); open(sys.argv[2], 'wb').write(n + rows_to_engine(open(sys.argv[1] + '.rel', 'rb').read(), n))
