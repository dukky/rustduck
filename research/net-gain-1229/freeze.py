"""freeze.py: writes m2-sample.tsv.gz, the frozen sample of the measure (run once): opening, kind, tree's beta as expected score, truth (mean of two outside engines, expected score), FEN."""
import io, contextlib, gzip
src = open('measure.py').read()
with contextlib.redirect_stdout(io.StringIO()): exec(src[:src.index("print('nodes: squared error")])
with gzip.GzipFile('m2-sample.tsv.gz', 'wb', mtime=0) as f:
    for j in range(len(R)): f.write(f"{inv[j]}\t{'QNP'[kind[j]]}\t{B[j]:.6f}\t{y[j]:.6f}\t{NF[fi[j]]}\n".encode())
with gzip.GzipFile('m0-sample.tsv.gz', 'wb', mtime=0) as f:
    for i in range(len(QF)):
        if okq[i]: f.write(f'{qt[i]:.6f}\t{QF[i]}\n'.encode())
print(len(R), okq.sum())
