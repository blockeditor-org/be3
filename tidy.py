import re,subprocess
fs=[f for f in subprocess.run(['git','diff','--name-only'],capture_output=True,text=True).stdout.split() if f.endswith('.rs')]
n=0
for f in fs:
    old=subprocess.run(['git','show','HEAD:'+f],capture_output=True,text=True).stdout
    s=o=open(f).read()
    # only on lines not in old
    oldl=set(old.split('\n')); L=s.split('\n')
    for i,l in enumerate(L):
        if l in oldl: continue
        m=re.match(r'^(\s*)let (\w+) = \*?\2;$',l)
        if m and '*' not in l: L[i]=None; print('drop',f.split('/crates/')[1],i,l.strip()); continue
        # inside struct literals only: name: name, or { name: name }
        L[i]=re.sub(r'(?<=[{,\s])(\w+): \1(?=\s*[,}])',r'\1',l) if not re.search(r'\bfn |\|',l) else l
        L[i]=re.sub(r'^(\s*)(\w+): \2,$',r'\1\2,',L[i])
    s='\n'.join(l for l in L if l is not None)
    if s!=o: open(f,'w').write(s); n+=1
print(n)
