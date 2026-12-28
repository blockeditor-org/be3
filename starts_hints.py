import struct,sys,glob,collections
def parse(b,start):
    p=start; tags=[]
    n=len(b)
    while p<n:
        t=b[p]
        if t in(2,3): tags.append(t); p+=1; continue
        if t!=4:
            break
        h=struct.unpack_from('<8i8I',b,p+1)
        # after tag: 8 ints, u32 tagged slots, then sizes
        tagged,code,reloc,src,inl,deopt,trap,eff=h[8:]
        kind,tier=None,None
        q=p+1+64
        q+=KT
        q+=code+reloc+src+inl+deopt+trap+eff
        if q>n: return None
        tags.append(4); p=q
    # rest must be budgets: 4*len(tags)
    return tags if n-p==4*len(tags) else None
def attempt(b):
    global KT
    for KT in(2,8,5):
        for s in range(30,20000):
            if b[s] in(2,3,4):
                try: t=parse(b,s)
                except struct.error: t=None
                if t and len(t)>50: return KT,s,t
if __name__=='__main__':
    tot=collections.Counter()
    for f in sorted(glob.glob(sys.argv[1]+'/**/*.v8',recursive=True)):
        b=open(f,'rb').read()[104:]
        r=attempt(b)
        if not r: print(f[-12:],len(b),'unparsed'); continue
        c=collections.Counter(r[2]); tot+=c
        print(f.split('/')[-1][:10],len(b),'KT',r[0],'at',r[1],'functions',len(r[2]),'lazy',c[2],'ran',c[3]+c[4],'optimised',c[4])
    print(tot)
def hints(src,dst):
    import os
    os.makedirs(dst,exist_ok=True)
    for f in glob.glob(src+'/**/*.v8',recursive=True):
        r=attempt(open(f,'rb').read()[104:])
        if r: open(dst+'/'+f.split('/')[-1],'wb').write(b''.join(struct.pack('<I',i) for i,t in enumerate(r[2]) if t!=2))
