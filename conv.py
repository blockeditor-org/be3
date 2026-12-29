import sys,re; sys.path.insert(0,sys.path[0]); from recv import files,recv; from args import close
SKIP=re.compile(r'^("helloworld"|format!|body|build\.clone|content\.root|list$|names$|open\(path|pdf$|report$|seq\.|snapshot\.document|ssid|svg\(|text$|text\.concat|typed$|url$|url\.clone)')
nofile=('be-app-example-block-debug/','be-sdk-type-guest/','be-tool-local/','be-wasm-capabilities')
odd=[]
for f in files():
    if f.startswith(nofile): continue
    s=o=open(f).read()
    # 1
    out='';p=0
    for m in re.finditer(r'(?:\b\w+::)*\bUuid::from_bytes\(',s):
        if m.start()<p: continue
        e=close(s,m.end()-1); a=s[m.end():e].strip()
        if a.startswith(('be_block_keys','[','value.to_le')): continue
        a=a.rstrip(',')
        if a.startswith('*') and s[e+1:e+2] in ('.','?'): a=a[1:]
        out+=s[p:m.start()]+a; p=e+1
    s=out+s[p:]
    # 2
    s=re.sub(r'\s*\.map\((?:\w+::)*Uuid::(?:from|into)_bytes\)','',s)
    # 3
    s=re.sub(r'(\.iter\(\)\s*)\.map\(\|(\w+)\| \*?\2(?:\.into_bytes\(\))?\)',r'\1.copied()',s)
    s=re.sub(r'(\.iter\(\)\s*)\.map\(\|&(\w+)\| \2(?:\.into_bytes\(\))?\)',r'\1.copied()',s)
    s=re.sub(r'\s*\.map\(\|(\w+)\| \1\.into_bytes\(\)\)','',s)
    # 4
    out='';p=0
    for m in re.finditer(r'\s*\.into_bytes\(\)',s):
        r=re.sub(r'\s+','',s[recv(s,m.start()):m.start()])
        before=s[max(0,m.start()-160):m.start()]
        if SKIP.match(r) or 'agent_account(' in before or f=='be-host-stack/src/search.rs': odd.append((f,r)); continue
        out+=s[p:m.start()]; p=m.end()
    s=out+s[p:]
    s=re.sub(r'\*((?:\w+::)*\w+)\.as_bytes\(\)',lambda m:m[1] if m[1] in('remapper','InputRemapper::CONTENT_TYPE','be_sdk_manifest::WORKSPACE_EDITOR','counter') else m[0],s)
    # 5
    has=re.search(r'\bUuid\b',re.sub(r'\w+::Uuid','',o)) or '/tests/' in f
    U='Uuid' if has else 'uuid::Uuid'
    def lit(m):
        l=s.count('\n',0,m.start()); line=s[s.rfind('\n',0,m.start())+1:s.find('\n',m.start())]
        if 'auth' in line.lower() or 'block `[' in line or 'from_bytes([' in line: return m[0]
        n=m[1]
        if n=='u8': return U
        n=n.replace('u8','')
        return U+'::nil()' if n=='0' else f'{U}::from_bytes([{n}; 16])'
    s=re.sub(r'\[(\w+); 16\]',lit,s)
    if s!=o: open(f,'w').write(s)
print(len(odd)); print(*sorted(set(odd)),sep='\n')
