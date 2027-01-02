# var.py: helper to make variants of the worktree's src as tar files
import shutil,os,subprocess
S='WORKDIR/var'; os.makedirs(S,exist_ok=True)
def variant(name,f=lambda d:None,src='src'):
    d=f'{S}/{name}.d'; shutil.copytree(src,d+'/src'); f(d)
    subprocess.run(['tar','--no-xattrs','-czf',f'{S}/{name}.tgz','-C',d,'src'],env={**os.environ,'COPYFILE_DISABLE':'1'},check=True); shutil.rmtree(d)
    subprocess.run(['SSH_TO_THE_MACHINE',f'cat > ~/sfx/{name}.tgz'],stdin=open(f'{S}/{name}.tgz','rb'),check=True)
def rep(p,a,b,n=1):
    s=open(p).read(); assert s.count(a)==n,(p,s.count(a),a); open(p,'w').write(s.replace(a,b))
