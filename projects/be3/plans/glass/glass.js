// Draws a stack of glass windows as a compositor would, bottom to top. For each: copy what is on
// the screen so far, blur the copy for frosted glass, draw its opaque plates plainly, then trace
// its glass over the rest.
export const FOCAL=1.2,LOWEST=5.5;
// How far away the face of the `i`th window is, bottom first. The lowest hangs clear of the wallpaper;
// each of the others lies right on the one under it, apart by a hair so that no two faces meet.
export function faceOf(i,thickness,H){let at=LOWEST;while(i-->0)at=(at-.0015)/(1+thickness/FOCAL/H);return at;}
const LEVELS=7,WALL=6.15,MAX_PANES=16,MAX_PIECES=400;
export const THEME={light:0,dark:1,oled:2,paper:3};
export const KIND={plate:0,clear:1,frost:2,active:3,red:4,panel:5,faint:6};
export async function createGlass(canvas){
  if(!navigator.gpu)throw Error('This mock-up needs a browser with WebGPU.');
  const [photo,code]=await Promise.all([fetch('wallpaper.jpg').then(r=>r.blob()).then(createImageBitmap),fetch('glass.wgsl').then(r=>r.text())]);
  const adapter=await navigator.gpu.requestAdapter({powerPreference:'high-performance'});
  if(!adapter)throw Error('No WebGPU adapter was found.');
  const timed=adapter.features.has('timestamp-query');
  const device=await adapter.requestDevice({requiredFeatures:timed?['timestamp-query']:[]});
  const module=device.createShaderModule({code});
  const errors=(await module.getCompilationInfo()).messages.filter(m=>m.type==='error');
  if(errors.length)throw Error(errors.map(m=>m.lineNum+': '+m.message).join('\n'));
  const F=GPUShaderStage.FRAGMENT,U=GPUBufferUsage,T=GPUTextureUsage,format='rgba8unorm';
  const scene=device.createBindGroupLayout({entries:[
    {binding:0,visibility:F|GPUShaderStage.VERTEX,buffer:{type:'uniform'}},{binding:1,visibility:F|GPUShaderStage.VERTEX,buffer:{type:'read-only-storage'}},
    {binding:2,visibility:F|GPUShaderStage.VERTEX,buffer:{type:'read-only-storage'}},{binding:3,visibility:F,texture:{}},{binding:4,visibility:F,sampler:{}}]});
  const reads=device.createBindGroupLayout({entries:[{binding:0,visibility:F,texture:{}},{binding:1,visibility:F,texture:{}}]});
  const layout=device.createPipelineLayout({bindGroupLayouts:[scene,reads]});
  const out=navigator.gpu.getPreferredCanvasFormat();
  const pipe=(vertex,fragment,depth,target=format,topology='triangle-list')=>device.createRenderPipelineAsync({label:fragment,layout,vertex:{module,entryPoint:vertex},
    fragment:{module,entryPoint:fragment,targets:[{format:target}]},primitive:{topology},
    ...(depth&&{depthStencil:{format:'depth16unorm',depthCompare:'less',depthWriteEnabled:true}})});
  const [wallPipe,platePipe,glassPipe,paperPipe,shrinkPipe,showPipe]=await Promise.all([pipe('overVertex','wallFragment'),pipe('plateVertex','plateFragment',true,format,'triangle-strip'),
    pipe('glassVertex','glassFragment',true),pipe('glassVertex','paperFragment',true),pipe('overVertex','shrinkFragment'),pipe('overVertex','showFragment',false,out)]);
  const context=canvas.getContext('webgpu');context.configure({device,format:out,alphaMode:'opaque'});
  const smooth=device.createSampler({addressModeU:'mirror-repeat',addressModeV:'mirror-repeat',magFilter:'linear',minFilter:'linear',mipmapFilter:'linear'});
  const buffer=(size,usage)=>device.createBuffer({size,usage:usage|U.COPY_DST});
  const globals=buffer(144,U.UNIFORM),paneData=buffer(MAX_PANES*48,U.STORAGE),pieceData=buffer(MAX_PIECES*48,U.STORAGE);
  const blank=device.createTexture({size:[1,1],format,usage:T.TEXTURE_BINDING});
  const read=(a,b=blank.createView())=>device.createBindGroup({layout:reads,entries:[{binding:0,resource:a},{binding:1,resource:b}]});
  const pass=(encoder,view,pipeline,sceneGroup,group,box,load='load')=>{
    const p=encoder.beginRenderPass({colorAttachments:[{view,loadOp:load,storeOp:'store'}]});
    p.setPipeline(pipeline);p.setBindGroup(0,sceneGroup);p.setBindGroup(1,group);if(box)p.setScissorRect(...box);p.draw(3);p.end();
  };
  const levelsOf=(texture,count)=>Array.from({length:count},(_,i)=>{const view=texture.createView({baseMipLevel:i,mipLevelCount:1});return {view,group:read(view)};});
  const sceneOf=view=>device.createBindGroup({layout:scene,entries:[{binding:0,resource:{buffer:globals}},{binding:1,resource:{buffer:paneData}},
    {binding:2,resource:{buffer:pieceData}},{binding:3,resource:view},{binding:4,resource:smooth}]});
  const quiet=sceneOf(blank.createView());
  // What is behind the windows: the wallpaper, or one colour where there is none.
  const wallOf=source=>{
    const wall=device.createTexture({size:[source.width,source.height],mipLevelCount:LEVELS,format,usage:T.TEXTURE_BINDING|T.COPY_DST|T.RENDER_ATTACHMENT});
    device.queue.copyExternalImageToTexture({source},{texture:wall},[source.width,source.height]);
    const e=device.createCommandEncoder(),l=levelsOf(wall,LEVELS);for(let i=1;i<LEVELS;i++)pass(e,l[i].view,shrinkPipe,quiet,l[i-1].group,null,'clear');device.queue.submit([e.finish()]);
    return sceneOf(wall.createView());
  };
  const plainWall=color=>{const o=new OffscreenCanvas(64,64),c=o.getContext('2d');c.fillStyle=color;c.fillRect(0,0,64,64);return wallOf(o);};
  const pictured=wallOf(photo),plains=new Map();let sceneGroup=pictured;
  let base=null,keys=[],around='',kept=0,screen=null,back=null,levels=[],backView=null,depth=null,screenGroup=null;
  function fit(w,h){
    if(screen?.width===w&&screen.height===h)return;
    for(const t of [screen,back,depth,base])t?.destroy();
    base=device.createTexture({size:[w,h],format,usage:T.COPY_SRC|T.COPY_DST});kept=0;keys=[];
    screen=device.createTexture({size:[w,h],format,usage:T.TEXTURE_BINDING|T.COPY_SRC|T.COPY_DST|T.RENDER_ATTACHMENT});
    back=device.createTexture({size:[w,h],mipLevelCount:LEVELS,format,usage:T.TEXTURE_BINDING|T.COPY_DST|T.RENDER_ATTACHMENT});
    depth=device.createTexture({size:[w,h],format:'depth16unorm',usage:T.RENDER_ATTACHMENT});
    levels=levelsOf(back,LEVELS);backView=back.createView();screenGroup=read(screen.createView());prints.clear();
  }
  // What each window prints on its glass, kept until it is painted again.
  const prints=new Map();
  function print(pane){
    let old=prints.get(pane.id);const c=pane.canvas;
    if(old?.version===pane.version)return old.group;
    let texture=old?.texture;
    if(!texture||texture.width!==c.width||texture.height!==c.height){texture?.destroy();texture=device.createTexture({size:[c.width,c.height],format,usage:T.TEXTURE_BINDING|T.COPY_DST|T.RENDER_ATTACHMENT});}
    device.queue.copyExternalImageToTexture({source:c},{texture,premultipliedAlpha:true},[pane.pw,pane.ph]);
    if(old?.texture!==texture)old={texture,group:read(backView,texture.createView())};
    old.version=pane.version;prints.set(pane.id,old);return old.group;
  }
  const clip=(l,t,r,b,w,h)=>{l=Math.max(0,Math.floor(l));t=Math.max(0,Math.floor(t));r=Math.min(w,Math.ceil(r));b=Math.min(h,Math.ceil(b));return [l,t,Math.max(0,r-l),Math.max(0,b-t)];};
  const query=timed&&device.createQuerySet({type:'timestamp',count:2}),resolved=timed&&device.createBuffer({size:16,usage:U.QUERY_RESOLVE|U.COPY_SRC});
  const stamps=timed&&device.createBuffer({size:16,usage:U.COPY_DST|U.MAP_READ});
  let timing=false,frames=0,lastBoxes=[];
  const meets=(a,b)=>a[0]<b[0]+b[2]&&b[0]<a[0]+a[2]&&a[1]<b[1]+b[3]&&b[1]<a[1]+a[3];
  const join=(a,b)=>{if(!a?.[2]||!a[3])return b;if(!b?.[2]||!b[3])return a;const x=Math.min(a[0],b[0]),y=Math.min(a[1],b[1]);return [x,y,Math.max(a[0]+a[2],b[0]+b[2])-x,Math.max(a[1]+a[3],b[1]+b[3])-y];};
  // One eye's picture of `slabs`, furthest first, into its part of the canvas.
  function look(slabs,groups,{eye,right,up,ahead,shift},{W,H,w,h,scale,at,of,desk,setting,paper,time,free}){
    device.queue.writeBuffer(globals,64,new Float32Array([...eye,shift,...right,desk,...up,free?1:0,...ahead,0]));
    const dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2],scaled=h*FOCAL;
    const boxes=slabs.map(({mid:[cx,cy,cz],half:[hx,hy,hz]})=>{
      let l=1e9,t=1e9,r=-1e9,b=-1e9;
      for(let i=0;i<8;i++){
        const d=[cx+(i&1?hx:-hx)-eye[0],cy+(i&2?hy:-hy)-eye[1],cz+(i&4?hz:-hz)-eye[2]],z=dot(d,ahead);
        if(z<.05)return [0,0,w,h];
        const x=w/2+(dot(d,right)/z-shift/FOCAL)*scaled,y=h/2-dot(d,up)/z*scaled;l=Math.min(l,x);r=Math.max(r,x);t=Math.min(t,y);b=Math.max(b,y);
      }
      return clip(l-2,t-2,r+2,b+2,w,h);
    });
    const encoder=device.createCommandEncoder(),view=screen.createView();
    // The windows furthest back that are as they were last frame are kept as one picture, so moving a
    // window draws only it and what is in front of it.
    const now=slabs.map(s=>s.key),still=setting===around;
    let same=0;if(still)while(same<now.length&&now[same]===keys[same])same++;
    if(still&&same===now.length)return false;
    if(!still||same<kept||of>1)kept=0;
    // What must be drawn: with no new picture of the windows behind to take, only the windows that
    // changed and those whose glass can see where they were or are.
    const reach=free?Math.max(w,h):h*.2,areas=boxes.map(([x,y,bw,bh],i)=>i?clip(x-reach,y-reach,x+bw+reach,y+bh+reach,w,h):[0,0,w,h]);
    const partial=kept>0&&same===kept,todo=slabs.map((_,i)=>i>=kept&&(!partial||now[i]!==keys[i]));
    let damage=[0,0,w,h];
    if(partial){
      damage=null;todo.forEach((on,i)=>{if(on)damage=join(join(damage,boxes[i]),lastBoxes[i]);});
      for(let grew=true;grew;){grew=false;for(let i=kept;i<slabs.length;i++)if(!todo[i]&&damage[2]&&damage[3]&&meets(areas[i],damage)){todo[i]=true;damage=join(damage,boxes[i]);grew=true;}}
    }
    const last=todo.lastIndexOf(true);lastBoxes=boxes;
    around=of>1?'':setting;keys=now;
    const whole=[w,h],start=kept;
    let opening=time&&at===0&&{querySet:query,beginningOfPassWriteIndex:0};const closing=time&&at===of-1;
    if(start){const o=[damage[0],damage[1]];if(damage[2]&&damage[3])encoder.copyTextureToTexture({texture:base,origin:o},{texture:screen,origin:o},[damage[2],damage[3]]);}
    else{const p=encoder.beginRenderPass({colorAttachments:[{view,loadOp:'clear',storeOp:'store'}],...(opening&&{timestampWrites:opening})});opening=null;
     p.setPipeline(wallPipe);p.setBindGroup(0,sceneGroup);p.setBindGroup(1,levels[0].group);p.draw(3);p.end();}
    slabs.forEach((slab,i)=>{
      if(!todo[i])return;
      const box=boxes[i],[,,bw,bh]=box,area=areas[i];
      if(!paper&&area[2]&&area[3]){
        encoder.copyTextureToTexture({texture:screen,origin:[area[0],area[1]]},{texture:back,origin:[area[0],area[1]]},[area[2],area[3]]);
        for(let l=1;l<LEVELS;l++){const s=2**l;pass(encoder,levels[l].view,shrinkPipe,sceneGroup,levels[l-1].group,
          clip(area[0]/s,area[1]/s,(area[0]+area[2])/s,(area[1]+area[3])/s,Math.max(1,w>>l),Math.max(1,h>>l)));}
      }
      const end=closing&&i===last;
      const p=encoder.beginRenderPass({colorAttachments:[{view,loadOp:'load',storeOp:'store'}],
        depthStencilAttachment:{view:depth.createView(),depthLoadOp:'clear',depthClearValue:1,depthStoreOp:'discard'},
        ...((opening||end)&&{timestampWrites:{querySet:query,...(opening&&{beginningOfPassWriteIndex:0}),...(end&&{endOfPassWriteIndex:1})}})});opening=null;
      p.setBindGroup(0,sceneGroup);p.setBindGroup(1,groups[i]);
      if(bw&&bh){
        p.setScissorRect(...box);
        if(!paper){p.setPipeline(platePipe);for(const piece of slab.plates)p.draw(4,1,0,i*1024+piece);}
        p.setPipeline(paper?paperPipe:glassPipe);p.draw(3,1,0,i);
      }
      p.end();
      if(of===1&&i+1===same&&same>kept&&same<slabs.length){encoder.copyTextureToTexture({texture:screen},{texture:base},whole);kept=same;}
    });
    const p=encoder.beginRenderPass({colorAttachments:[{view:context.getCurrentTexture().createView(),loadOp:at?'load':'clear',storeOp:'store'}]});
    p.setPipeline(showPipe);p.setBindGroup(0,sceneGroup);p.setBindGroup(1,screenGroup);p.setScissorRect(at*w,0,w,h);p.draw(3);p.end();
    if(closing&&last>=0){encoder.resolveQuerySet(query,0,2,resolved,0);encoder.copyBufferToBuffer(resolved,0,stamps,0,16);}
    device.queue.submit([encoder.finish()]);
    return closing&&last>=0;
  }
  return {
    settled:()=>device.queue.onSubmittedWorkDone(),lost:device.lost,
    // `stack` is bottom first: {id,x,y,w,h,front,canvas,pieces:[{x,y,w,h,r:[TL,TR,BL,BR],kind,hover}]}, in
    // CSS pixels as they show from the front, `front` being how far away its face is. `eyes` look at it.
    render(stack,{width:W,height:H,eyes,free,plain,backing,scale,samples,theme,brightness,thickness,shine,onTime}){
      const of=eyes.length,w=Math.max(1,Math.floor(W*scale/of)),h=Math.max(1,Math.round(H*scale));
      if(canvas.width!==w*of||canvas.height!==h){canvas.width=w*of;canvas.height=h;}
      fit(w,h);
      if(plain&&!plains.has(plain))plains.set(plain,plainWall(plain));
      sceneGroup=plain?plains.get(plain):pictured;
      // Furthest from the eye first, whichever side it looks from.
      const slabs=[...stack].sort((a,b)=>Math.abs(b.front-eyes[0].eye[2])-Math.abs(a.front-eyes[0].eye[2]));
      const linear=v=>(v/255)**2.2;
      device.queue.writeBuffer(globals,0,new Float32Array([W/of,H,FOCAL,slabs.length,1.52,plain&&theme===THEME.light?.4:1.34,1,WALL,samples,w,h,photo.width/photo.height,theme,brightness,0,shine]));
      device.queue.writeBuffer(globals,128,new Float32Array([...backing.map(linear),0]));
      const panes=new Float32Array(MAX_PANES*12),pieces=new Float32Array(MAX_PIECES*12);let at=0;
      const placed=slabs.map((pane,i)=>{
        const {front}=pane,unit=front/FOCAL/H,half=thickness*unit/2,bevel=Math.min(1.5*unit,half*.9);
        const wx=x=>(x-W/2)*unit,wy=y=>(H/2-y)*unit;
        const mid=[wx(pane.x+pane.w/2),wy(pane.y+pane.h/2),front+half],size=[pane.w*unit/2,pane.h*unit/2,half],plates=[];
        panes.set([mid[0],mid[1],size[0],size[1],mid[2],half,at,pane.pieces.length,pane.pw/pane.canvas.width,pane.ph/pane.canvas.height],i*12);
        for(const p of pane.pieces){
          const x=pane.x+p.x,y=pane.y+p.y,least=Math.min(p.w,p.h)/2;
          const r=(p.r??[2,2,2,2]).map(v=>Math.max(.01,Math.min(v,least))*unit);
          if(p.kind===0&&p.h>60)plates.push(at);
          pieces.set([wx(x+p.w/2),wy(y+p.h/2),p.w*unit/2,p.h*unit/2,...r,Math.min(bevel,least*unit*.5),p.kind,p.hover?1:0,unit],at++*12);
        }
        return {mid,half:size,plates,key:JSON.stringify([pane.id,pane.version,front,pane.x,pane.y,pane.w,pane.h,pane.pieces])};
      });
      device.queue.writeBuffer(paneData,0,panes);device.queue.writeBuffer(pieceData,0,pieces);
      const groups=slabs.map(print);
      for(const [id,old] of prints)if(!stack.some(p=>p.id===id)){old.texture.destroy();prints.delete(id);}
      const setting=JSON.stringify([W,H,scale,samples,theme,brightness,thickness,shine,stack.length,eyes,plain]);
      const time=timed&&!timing&&onTime&&frames++%6===0;let measured=false;
      eyes.forEach((eye,at)=>{measured=look(placed,groups,eye,{W:W/of,H,w,h,scale,at,of,desk:W/H,setting,paper:theme===THEME.paper,time,free});});
      if(measured){timing=true;stamps.mapAsync(GPUMapMode.READ).then(()=>{const [a,b]=new BigUint64Array(stamps.getMappedRange());if(b>a)onTime(Number(b-a)/1e6);}).catch(()=>{}).finally(()=>{stamps.unmap();timing=false;});}
    }};
}
