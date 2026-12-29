// Contour geometry runtime for listStyle="elliptical".
// Consumes pure geometry helpers from contour-shared.js in grouped.rs's IIFE.
const LIST='[data-exact-list-style="elliptical"],[data-exact-list-style="adaptive-elliptical"]';
const ROW='[data-exact-grouped-row]';
const LATTRS=['hidden','style','inert','aria-hidden','class'];
const RPROPS=['marginLeft','marginRight','width'];
const SPROPS=['paddingTop','paddingBottom','marginBlock'];
const tracked=new Map();
const owners=new WeakMap();
const scOwners=new WeakMap();
const half=v=>M.round(v*2)/2;
const ev=(e,t,f,o)=>e.addEventListener(t,f,o);
const evOff=(e,t,f)=>e.removeEventListener(t,f);
const maxS=sc=>mx(0,sc.scrollHeight-sc.clientHeight);
const jump=(sc,y)=>sc.scrollTo({top:y,behavior:'instant'});
const bAdd=(t,i,d)=>{for(let x=i+1;x<t.length;x+=x&-x)t[x]+=d};
const bSum=(t,i)=>{let s=0;for(let x=i;x>0;x-=x&-x)s+=t[x];return s};
const save=(m,el,ps)=>{if(m.has(el))return;const o={};for(let i=0;i<ps.length;i++)o[ps[i]]=el.style[ps[i]];m.set(el,o)};
const recW=(w,el,k,v)=>{let o=w.get(el);if(!o){o={};w.set(el,o)}el.style[k]=v;o[k]=el.style[k]};
const restoreOne=(m,w,el)=>{const o=m.get(el);if(!o)return;const wr=w.get(el),es=el.style;for(const k in o)if(!wr||!(k in wr)||es[k]===wr[k])es[k]=o[k];m.delete(el);w.delete(el)};
const restoreAll=(m,w)=>{for(const el of [...m.keys()])restoreOne(m,w,el)};
const maxHalfAt=(s,yc,pr)=>halfAt(s,yc,pr)+pr;

function ownerOf(list,shapeEl){
let f,b=shapeEl.clientHeight||gbr(shapeEl).height;
for(let c=list;c&&c!==de;c=c.parentElement){
const h=c.clientHeight;
if(h>0&&h<=b+1&&isSc(gcs(c).overflowY)){
if(c.scrollHeight>h+0.5)return c;
f??=c;
}
if(c===shapeEl)break;
}
return f||list;
}

function inNestedScroller(tg,sc){
for(let c=tg;c&&c!==sc;c=c.parentElement){
if(c.nodeType!==1)continue;
if(c.scrollHeight>c.clientHeight+1){
if(isSc(gcs(c).overflowY))return true;
}
}
return false;
}

function readEllipSpec(el){
const s=readSpec(el);if(!s)return null;
const cs=s.cs,dR=mn(s.w,s.h)/2;
const pillR=num(cs,'--exact-contour-pill-radius',16);
const mPW=num(cs,'--exact-contour-min-pill-width',mn(116,s.w*0.58));
const mRW=num(cs,'--exact-contour-rest-pill-width',mn(122,s.w-2*s.margin-8));
if(!N(pillR)||!N(mPW)||!N(mRW)||pillR<0||pillR>dR)return null;
s.pillR=mn(pillR,dR/2);
s.minPill=clamp(mPW,44,mx(44,s.w-2*s.margin));
s.minRest=clamp(mRW,s.minPill,mx(s.minPill,s.w-2*s.margin));
return s;
}

function clearance(s){
if(s.shape==='rounded-rect')return{top:s.margin,bottom:s.margin};
const pr=s.pillR,rxE=mx(1,s.rx-s.margin-pr),ryE=mx(1,s.ry-s.margin-pr);
const t=mn(s.minRest/2,rxE+pr)-pr;
const u=clamp(t/rxE,0,1),dy=ryE*M.sqrt(mx(0,1-u*u));
return{top:mx(s.margin,M.ceil(s.cy-dy-pr)),bottom:mx(s.chin+s.margin,M.ceil(s.h-(s.cy+dy+pr)))};
}

function acquire(el,st){
let o=owners.get(el);
if(!o){
o={lists:new Set(),origClip:el.style.clipPath,origApp:ga(el,'data-exact-clip-applied'),last:'',raw:'',writing:0,ro:null,mo:null};
if(RO){o.ro=new RO(()=>{for(const x of o.lists)x.sched(1)});o.ro.observe(el)}
if(MO){o.mo=new MO(()=>{if(o.writing)return;if(o.last&&el.style.clipPath!==o.last){o.origClip=el.style.clipPath;o.last=''}for(const x of o.lists)x.sched(1)});o.mo.observe(el,{attributes:true,attributeFilter:[...SATTRS,'style']})}
owners.set(el,o);
}
o.lists.add(st);
return o;
}

function setClip(el,o,cp){
if(o.last&&el.style.clipPath===o.last&&o.raw===cp)return;
o.writing=1;o.raw=cp;el.style.clipPath=cp;o.last=el.style.clipPath;el.setAttribute('data-exact-clip-applied','1');
o.mo?.takeRecords();o.writing=0;
}

function restoreClip(el,o){
o.writing=1;
if(o.last&&el.style.clipPath===o.last)el.style.clipPath=o.origClip;
if(ga(el,'data-exact-clip-applied')==='1'){
if(o.origApp===null)el.removeAttribute('data-exact-clip-applied');
else el.setAttribute('data-exact-clip-applied',o.origApp);
}
o.last='';o.raw='';
o.mo?.takeRecords();o.writing=0;
}

function release(el,st){
const o=owners.get(el);if(!o)return;
o.lists.delete(st);if(o.lists.size>0)return;
o.ro?.disconnect();o.mo?.disconnect();
restoreClip(el,o);
owners.delete(el);
}

function syncScrollOwner(sc){
if(!sc)return;
const set=scOwners.get(sc);let on=0;
if(set)for(const x of set)if(x.active){on=1;break}
if(on)sc.dataset.exactContourScrollOwner='1';
else delete sc.dataset.exactContourScrollOwner;
}

function regScroller(sc,st){
let set=scOwners.get(sc);
if(!set){set=new Set();scOwners.set(sc,set)}
set.add(st);syncScrollOwner(sc);
}

function unregScroller(sc,st){
const set=scOwners.get(sc);if(!set)return;
set.delete(st);if(!set.size)scOwners.delete(sc);
syncScrollOwner(sc);
}

function firstOwner(sc){
const set=scOwners.get(sc);if(!set)return null;
for(const x of set)return x;
return null;
}

function visibleIn(el,list){
for(let c=el;c&&c!==list;c=c.parentElement){
if(c.hidden||c.inert||ga(c,'aria-hidden')==='true')return false;
const cs=gcs(c);
if(cs.display==='none'||cs.visibility==='hidden'||cs.visibility==='collapse')return false;
}
return true;
}

function attach(list){
if(tracked.has(list))return;
const st={
list,shapeEl:null,owner:null,scroller:null,sRo:null,sMo:null,aMo:null,lMo:null,
rows:[],bit:new Float64Array(1),savedR:new Map(),savedS:new Map(),written:new WeakMap(),
dirty:1,writing:0,active:0,raf:0,lastST:-1,lastKey:'',lastStart:0,pin:0,
/*dev*/stats:{u:0,v:0,r:0,w:0,ri:0,q:0},/*end*/
onScroll:null,onKey:null,unpin:null,sched:null,detach:null,rebind:null
};
const rTop=i=>st.rows[i].baseTop+bSum(st.bit,i);
/*dev*/const flush=vis=>{const d=list.dataset,s=st.stats;d.exactContourUpdates=String(s.u);d.exactContourVisits=String(s.v);d.exactContourReads=String(s.r);d.exactContourWrites=String(s.w);d.exactContourReindex=String(s.ri);d.exactContourQsa=String(s.q);d.exactContourVisibleCount=String(vis)};/*end*/

function reset(){
restoreAll(st.savedR,st.written);restoreAll(st.savedS,st.written);
st.rows=[];st.bit=new Float64Array(1);st.lastStart=0;st.active=0;
const ds=list.dataset;
delete ds.exactContourActive;delete ds.exactContourSource;
unbindScroller();
}

function bindAncestors(){
st.aMo?.disconnect();
if(!MO)return;
st.aMo=new MO(()=>st.sched(1));
for(let c=list;c;c=c.parentElement)st.aMo.observe(c,{attributes:true,attributeFilter:SATTRS});
}
const onChrome=()=>st.sched(1);

function unbindScroller(){
const sc=st.scroller;if(!sc)return;
unregScroller(sc,st);
evOff(sc,'scroll',st.onScroll);evOff(sc,'keydown',st.onKey);
evOff(sc,'wheel',st.unpin);evOff(sc,'touchmove',st.unpin);evOff(sc,'pointerdown',st.unpin);
st.sRo?.disconnect();st.sRo=null;st.sMo?.disconnect();st.sMo=null;st.scroller=null;
}

function bindScroller(sc){
if(st.scroller===sc)return;
unbindScroller();st.scroller=sc;regScroller(sc,st);
ev(sc,'scroll',st.onScroll,{passive:true});ev(sc,'keydown',st.onKey,{passive:false});
ev(sc,'wheel',st.unpin,{passive:true});ev(sc,'touchmove',st.unpin,{passive:true});ev(sc,'pointerdown',st.unpin,{passive:true});
if(RO){
const obsKids=a=>{const cs=a.children,l=cs.length;for(let k=0;k<l&&k<8;k++)if(cs[k]!==a)st.sRo.observe(cs[k]);if(l>8&&cs[l-1]!==a)st.sRo.observe(cs[l-1])};
st.sRo=new RO(es=>{if(es.some(e=>e.target===sc)||ownerOf(list,st.shapeEl)!==sc)st.sched(1)});
st.sRo.observe(sc);
const ms=[];
for(let c=list;c&&c!==de;c=c.parentElement){
if(isSc(gcs(c).overflowY)){
if(c!==sc)st.sRo.observe(c);
if(c!==list){obsKids(c);if(MO){const m=new MO(()=>{obsKids(c);st.sched(1)});m.observe(c,{childList:true});ms.push(m)}}
}
if(c===st.shapeEl)break;
}
if(ms.length)st.sMo={disconnect(){for(const m of ms)m.disconnect()}};
if(list!==sc)st.sRo.observe(list);
}
}

function indexRows(vr,sTop){
/*dev*/st.stats.q+=1;st.stats.ri+=1;/*end*/
const secs=list.querySelectorAll(':scope > section');
const next=[],seenR=new Set(),seenS=new Set();
for(let s=0;s<secs.length;s++){
const sec=secs[s];
seenS.add(sec);
const cards=sec.querySelectorAll(':scope > div');
/*dev*/st.stats.q+=1;/*end*/
for(let c=0;c<cards.length;c++){
const card=cards[c],btns=card.querySelectorAll(ROW);
/*dev*/st.stats.q+=1;/*end*/
for(let b=0;b<btns.length;b++){
const btn=btns[b];
if(!visibleIn(btn,list)){restoreOne(st.savedR,st.written,btn);continue}
seenR.add(btn);
const r=gbr(btn);
/*dev*/st.stats.r+=1;/*end*/
next.push({btn,card,baseTop:r.top-vr.top+sTop,h:r.height||44,l:NaN,r:NaN,w:NaN});
}
}
}
for(const el of [...st.savedR.keys()])if(!seenR.has(el))restoreOne(st.savedR,st.written,el);
for(const el of [...st.savedS.keys()])if(!seenS.has(el))restoreOne(st.savedS,st.written,el);
st.rows=next;st.bit=new Float64Array(next.length+1);st.lastStart=0;st.dirty=0;
return secs;
}

function firstVis(loY,jump){
const n=st.rows.length;if(!n)return 0;
if(!jump&&st.lastStart<n){
let i=st.lastStart;
while(i>0&&rTop(i)>loY)i--;
while(i+1<n&&rTop(i)+st.rows[i].h<loY)i++;
return mx(0,i-1);
}
let lo=0,hi=n;
while(lo<hi){const m=(lo+hi)>>1;if(rTop(m)<loY)lo=m+1;else hi=m}
return mx(0,lo-1);
}

function styleSecs(secs,pt,pb){
const len=secs.length;if(!len)return;
for(let i=0;i<len;i++){
const el=secs[i];save(st.savedS,el,SPROPS);
const t=i===0?pt:'0px',b=i===len-1?pb:'8px';
if(el.style.marginBlock!=='0px')recW(st.written,el,'marginBlock','0px');
if(el.style.paddingTop!==t)recW(st.written,el,'paddingTop',t);
if(el.style.paddingBottom!==b)recW(st.written,el,'paddingBottom',b);
}
}

function apply(force){
st.raf=0;
if(!list.isConnected){st.detach();return}
const shapeEl=list.closest(SHAPE);
if(shapeEl!==st.shapeEl){
if(st.shapeEl){evOff(st.shapeEl,'exact-contour-chrome',onChrome);release(st.shapeEl,st)}
st.shapeEl=shapeEl;st.owner=shapeEl?acquire(shapeEl,st):null;
if(shapeEl)ev(shapeEl,'exact-contour-chrome',onChrome);
st.lastKey='';st.dirty=1;bindAncestors();
}
if(!shapeEl){reset();/*dev*/flush(0);/*end*/return}
const spec=readEllipSpec(shapeEl);
/*dev*/st.stats.r+=1;/*end*/
if(!spec){
if(st.owner)restoreClip(shapeEl,st.owner);
reset();st.lastKey='';/*dev*/flush(0);/*end*/return;
}
if(!st.owner)st.owner=acquire(shapeEl,st);
const sc=ownerOf(list,shapeEl);
if(sc!==st.scroller){bindScroller(sc);st.dirty=1}

let sTop=sc.scrollTop;
const prevMax=maxS(sc);
const atEnd=st.pin===1||(st.pin!==-1&&sTop>=prevMax-2);
const atStart=st.pin===-1||(st.pin!==1&&sTop<=1);
if(st.pin===1&&M.abs(prevMax-sTop)>0.5){jump(sc,prevMax);sTop=sc.scrollTop}
else if(st.pin===-1&&sTop!==0){jump(sc,0);sTop=0}
const sr=gbr(shapeEl);
let vr=gbr(sc);
/*dev*/st.stats.r+=2;/*end*/
const pad=clearance(spec);
const key=`${spec.shape}|${spec.source}|${spec.w}x${spec.h}|${spec.cx},${spec.cy},${spec.rx},${spec.ry}|${spec.chin}|${spec.cr}|${spec.margin}|${spec.pillR}`;
const gChg=key!==st.lastKey;
if(!force&&!gChg&&!st.dirty&&!st.pin&&sTop===st.lastST)return;

st.writing=1;
try{
if(gChg||force||st.dirty){
st.lastKey=key;
setClip(shapeEl,st.owner,clipPathFor(spec));
st.active=1;syncScrollOwner(sc);
const ds=list.dataset;
ds.exactContourActive=spec.shape;
ds.exactContourSource=spec.source;
const secs=indexRows(vr,sTop);
let pt=`${clamp(pad.top+sr.top-vr.top,0,pad.top)}px`,pb=`${clamp(pad.bottom+vr.bottom-sr.bottom,0,pad.bottom)}px`;
if(secs.length){
const f=secs[0],l=secs[secs.length-1];
save(st.savedS,f,SPROPS);save(st.savedS,l,SPROPS);
recW(st.written,f,'marginBlock','0px');recW(st.written,l,'marginBlock','0px');
const hA=mx(0,(gbr(f).top+sTop)-sr.top);
const tA=mx(0,(sc.scrollHeight-sTop)-(gbr(l).bottom-vr.top));
pt=`${mx(0,pad.top-hA)}px`;pb=`${mx(0,pad.bottom-tA)}px`;
}
styleSecs(secs,pt,pb);
if(atEnd){
const nm=maxS(sc);
if(M.abs(nm-sTop)>0.5){jump(sc,nm);sTop=sc.scrollTop}
}
vr=gbr(sc);
for(let i=0;i<st.rows.length;i++){
const r=gbr(st.rows[i].btn);
st.rows[i].baseTop=r.top-vr.top+sTop;
st.rows[i].h=r.height||44;
}
/*dev*/st.stats.r+=st.rows.length+1;/*end*/
st.bit=new Float64Array(st.rows.length+1);
}

const scTopInShape=vr.top-sr.top;
const safeTop=spec.margin,safeBot=spec.h-spec.chin-spec.margin;
const viewH=sc.clientHeight;
const isJump=force||gChg||st.lastST<0||M.abs(sTop-st.lastST)>viewH;
const cardCache=new Map();
let vis=0;

for(let pass=0;pass<3;pass++){
const viewTop=sTop-8,viewBot=sTop+viewH+8;
const start=firstVis(viewTop,isJump&&pass===0);
st.lastStart=start;
const batch=[];
for(let i=start;i<st.rows.length;i++){
const e=st.rows[i],est=rTop(i);
if(est>viewBot&&i>start)break;
/*dev*/st.stats.v+=1;/*end*/
const r=gbr(e.btn);
/*dev*/st.stats.r+=1;/*end*/
const rowH=r.height||e.h,dh=rowH-e.h;
if(M.abs(dh)>0.5){bAdd(st.bit,i,dh);e.h=rowH}
const y0=scTopInShape+(r.top-vr.top),y1=y0+rowH;
if(y1<-8||y0>spec.h+8)continue;
let cm=cardCache.get(e.card);
if(!cm){const cr=gbr(e.card);/*dev*/st.stats.r+=1;/*end*/cm={left:cr.left-sr.left,width:cr.width};cardCache.set(e.card,cm)}
const pr=mn(spec.pillR,rowH/2),ycT=y0+pr,ycB=y1-pr;
const fv=y0>=safeTop-0.5&&y1<=safeBot+0.5;
let hw;
if(fv)hw=mn(maxHalfAt(spec,ycT,pr),maxHalfAt(spec,ycB,pr));
else{
const low=safeTop+pr,hi=safeBot-pr;
hw=low<=hi?mn(maxHalfAt(spec,clamp(ycT,low,hi),pr),maxHalfAt(spec,clamp(ycB,low,hi),pr)):maxHalfAt(spec,clamp((ycT+ycB)/2,safeTop,safeBot),pr);
}
hw=clamp(hw,fv?22:spec.minPill/2,spec.w/2-spec.margin);
const bl=half(mx(0,spec.cx-hw-cm.left));
const br=half(mx(0,cm.left+cm.width-(spec.cx+hw)));
const bw=half(mx(44,cm.width-bl-br));
batch.push({i,e,bl,br,bw});
}
vis=batch.length;
let wrote=0;
for(let k=0;k<batch.length;k++){
const{e,bl,br,bw}=batch[k];
if(e.l===bl&&e.r===br&&e.w===bw)continue;
save(st.savedR,e.btn,RPROPS);
recW(st.written,e.btn,'marginLeft',`${bl}px`);
recW(st.written,e.btn,'marginRight',`${br}px`);
recW(st.written,e.btn,'width',`${bw}px`);
e.l=bl;e.r=br;e.w=bw;wrote=1;
/*dev*/st.stats.w+=1;/*end*/
}
if(!wrote)break;
let shifted=0;
for(let k=0;k<batch.length;k++){
const{i,e}=batch[k];
const r=gbr(e.btn);
/*dev*/st.stats.r+=1;/*end*/
const nh=r.height||e.h,dh=nh-e.h;
if(M.abs(dh)>0.5){bAdd(st.bit,i,dh);e.h=nh;shifted=1}
}
const nm=maxS(sc);
if(atEnd&&M.abs(nm-sTop)>0.5){jump(sc,nm);sTop=sc.scrollTop;shifted=1}
else if(atStart&&sc.scrollTop!==0){jump(sc,0);sTop=0;shifted=1}
if(!shifted)break;
}
st.lastST=sc.scrollTop;st.pin=0;
/*dev*/st.stats.u+=1;flush(vis);/*end*/
}finally{
st.lMo?.takeRecords();
st.writing=0;
}
}

st.sched=f=>{if(f)st.dirty=1;if(!st.raf)st.raf=requestAnimationFrame(()=>apply(f))};
st.onScroll=()=>st.sched(0);
st.unpin=()=>{st.pin=0};
st.onKey=e=>{
if(e.defaultPrevented||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey){st.pin=0;return}
const tg=e.target,tn=tg&&tg.tagName;
if(tn==='INPUT'||tn==='TEXTAREA'||tn==='SELECT'||(tg&&tg.isContentEditable)){st.pin=0;return}
const sc=st.scroller;
if(!sc||inNestedScroller(tg,sc))return;
if(sc!==list&&!list.contains(tg)&&(tg!==sc||firstOwner(sc)!==st))return;
if(e.key==='End'){e.preventDefault();st.pin=1;st.sched(0)}
else if(e.key==='Home'){e.preventDefault();st.pin=-1;st.sched(0)}
else st.pin=0;
};
st.rebind=()=>{if(list.closest(SHAPE)!==st.shapeEl)st.sched(1)};
st.detach=()=>{
if(st.raf)cancelAnimationFrame(st.raf);st.raf=0;
st.active=0;unbindScroller();
st.aMo?.disconnect();st.lMo?.disconnect();
if(st.shapeEl){evOff(st.shapeEl,'exact-contour-chrome',onChrome);release(st.shapeEl,st)}
reset();delete list.dataset.exactContourBound;tracked.delete(list);
};

if(MO){
st.lMo=new MO(recs=>{
if(st.writing)return;
let rebase=0;
for(let i=0;i<recs.length;i++){
const m=recs[i];
if(m.type==='attributes'&&m.attributeName==='style'){
const t=m.target;
if(st.savedR.has(t)||st.savedS.has(t))rebase=1;
}
}
if(rebase){
const rb=(m,t)=>{const o=m.get(t),wr=st.written.get(t);if(!o||!wr)return;const ts=t.style;for(const k in o)if(k in wr&&ts[k]!==wr[k])o[k]=ts[k]};
for(let i=0;i<recs.length;i++){
const m=recs[i];
if(m.type==='attributes'&&m.attributeName==='style'){
rb(st.savedR,m.target);rb(st.savedS,m.target);
}
}
for(const e of st.rows){
const wr=st.written.get(e.btn);
if(wr&&N(e.w)){
const bs=e.btn.style;
if(bs.marginLeft!==wr.marginLeft||bs.marginRight!==wr.marginRight||bs.width!==wr.width)e.l=e.r=e.w=NaN;
}
}
if(st.raf){cancelAnimationFrame(st.raf);st.raf=0}
st.dirty=1;apply(1);return;
}
st.sched(1);
});
st.lMo.observe(list,{childList:true,subtree:true,characterData:true,attributes:true,attributeFilter:LATTRS});
}
list.dataset.exactContourBound='1';
tracked.set(list,st);
bindAncestors();
apply(1);
}

function scan(n){
if(n.nodeType!==1)return;
if(n.matches&&n.matches(LIST)){const st=tracked.get(n);if(st)st.rebind();else attach(n)}
if(n.querySelectorAll){
const f=n.querySelectorAll(LIST);
for(let i=0;i<f.length;i++){const st=tracked.get(f[i]);if(st)st.rebind();else attach(f[i])}
}
}

function init(){
scan(de);
if(MO){
new MO(recs=>{
let rm=0;
for(let i=0;i<recs.length;i++){
const m=recs[i];
if(m.type==='attributes'){
const t=m.target;
if(t.nodeType===1){
if(t.matches(LIST)){const st=tracked.get(t);if(st)st.rebind();else attach(t)}
else tracked.get(t)?.detach();
}
continue;
}
for(let j=0;j<m.addedNodes.length;j++)scan(m.addedNodes[j]);
if(m.removedNodes.length)rm=1;
}
if(rm&&tracked.size)for(const[el,st]of tracked)if(!el.isConnected)st.detach();
}).observe(de,{childList:true,subtree:true,attributes:true,attributeFilter:['data-exact-list-style']});
}
}

if(D.readyState==='loading')D.addEventListener('DOMContentLoaded',init,{once:true});
else init();
