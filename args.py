import sys,re,collections; sys.path.insert(0,sys.path[0]); from recv import files
def close(s,i):
    d=0
    while True:
        if s[i] in '([{': d+=1
        elif s[i] in ')]}':
            d-=1
            if d==0: return i
        i+=1
if __name__=='__main__':
    C=collections.defaultdict(set)
    for f in files():
        s=open(f).read()
        for m in re.finditer(r'\bUuid::from_bytes\(',s):
            e=close(s,m.end()-1); C[re.sub(r'\s+',' ',s[m.end():e])].add(f.split('/')[0])
    for a in sorted(C): print(a[:120],'|',','.join(sorted(C[a]))[:60])
