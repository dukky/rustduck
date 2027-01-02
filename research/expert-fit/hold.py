from run import exe, root, Path, subprocess
file=Path("tmp/fit/hold.bin")
with subprocess.Popen([exe,"stream","--threads","0","--shuffle-buffer","65536","--seed","107","--data",root/"local/R3003.rfp"],stdout=subprocess.PIPE) as p:
    with file.open("wb") as f:
        for _ in range(16):
            chunk=p.stdout.read(1<<20)
            assert len(chunk)==1<<20
            f.write(chunk)
    p.stdout.close()
    assert p.wait()==0
