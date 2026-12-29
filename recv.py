import re,glob,collections,sys
ex=('be-block','be-server','be-wasm-schema','be-lib-','beui','be-wasm-host','be-wasm-sandbox','be-wasm-interface','be-wasm-canonical','be-type-','be-reports')
def files():
    for f in sorted(glob.glob('*/**/*.rs',recursive=True)):
        c=f.split('/')[0]
        if c.startswith(ex) : continue
        yield f
def recv(s,i):
    j=i
    while j>0:
        c=s[j-1]
        if c in ')]}':
            d=0;k=j
            while k>0:
                k-=1
                if s[k] in ')]}': d+=1
                elif s[k] in '([{': d-=1
                if d==0: break
            j=k
        elif c=='"':
            j=max(0,s.rfind('"',0,j-1))
        elif c.isalnum() or c in '_.:!?': j-=1
        elif c.isspace():
            k=j
            while k>0 and s[k-1].isspace(): k-=1
            if s[j:j+1]=='.' : j=k
            else: break
        else: break
    return j
if __name__=='__main__':
    C=collections.defaultdict(set)
    for f in files():
        s=open(f).read()
        for m in re.finditer(r'\.into_bytes\(\)',s):
            e=re.sub(r'\s+','',s[recv(s,m.start()):m.start()])
            C[e].add(f.split('/')[0])
    for e in sorted(C): print(e[-110:],'|',','.join(sorted(C[e]))[:90])
