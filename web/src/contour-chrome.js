// Opt-in shape-safe chrome layout for contourChrome (data-exact-contour-chrome).
// Consumes pure geometry helpers from contour-shared.js in grouped.rs's IIFE.
const CHROME='[data-exact-contour-chrome]';
const CPROPS=['marginTop','marginBottom','marginLeft','marginRight','width','maxWidth','paddingTop','paddingInline','boxSizing','justifyContent','textAlign','alignSelf'];
const tracked=new Map();

function minTopFor(s,targetHalf,pad){
const m=s.margin+pad;
if(s.shape==='rounded-rect'){
const rE=mx(0,s.cr-m),need=targetHalf-mx(0,s.w/2-s.cr);
return need<=0?m:need>=rE?s.cr:M.ceil(s.cr-M.sqrt(rE*rE-need*need));
}
const rxE=mx(1,s.rx-m),ryE=mx(1,s.ry-m),u=clamp(targetHalf/rxE,0,1);
return mx(m,M.ceil(s.cy-ryE*M.sqrt(mx(0,1-u*u))));
}

function maxBotFor(s,targetHalf,pad){
const m=s.margin+pad;
if(s.shape==='rounded-rect'){
const rE=mx(0,s.cr-m),need=targetHalf-mx(0,s.w/2-s.cr);
return need<=0?s.h-m:need>=rE?s.h-s.cr:M.floor(s.h-s.cr+M.sqrt(rE*rE-need*need));
}
const rxE=mx(1,s.rx-m),ryE=mx(1,s.ry-m),u=clamp(targetHalf/rxE,0,1);
return mn(s.h-s.chin-m,M.floor(s.cy+ryE*M.sqrt(mx(0,1-u*u))));
}

function measureNeedW(el){
let kids=el.children,n=kids.length;
if(!n)return 0;
let ecs=gcs(el),gap=parseFloat(ecs.columnGap||ecs.gap)||0,sum=0,vis=0,rg=null;
for(let i=0;i<n;i++){
const c=kids[i],cs=gcs(c);
if(cs.display==='none'||cs.visibility==='hidden')continue;
vis++;
const tag=c.tagName;
let cw=0;
if(/^H[1-6]$/.test(tag)||c.getAttribute('role')==='heading'||(parseFloat(cs.flexGrow)>0&&!c.querySelector('input,textarea'))){
if(!rg&&D.createRange)rg=D.createRange();
if(rg){rg.selectNodeContents(c);cw=rg.getBoundingClientRect().width}
else cw=gbr(c).width;
cw+=(parseFloat(cs.paddingLeft)||0)+(parseFloat(cs.paddingRight)||0)+(parseFloat(cs.borderLeftWidth)||0)+(parseFloat(cs.borderRightWidth)||0);
}else if(tag==='INPUT'||tag==='TEXTAREA'||c.querySelector('input,textarea')){
cw=mx(72,parseFloat(cs.minWidth)||0)+(parseFloat(cs.paddingLeft)||0)+(parseFloat(cs.paddingRight)||0)+(parseFloat(cs.borderLeftWidth)||0)+(parseFloat(cs.borderRightWidth)||0);
}else{
cw=mx(gbr(c).width,parseFloat(cs.minWidth)||0);
}
sum+=cw;
}
return vis>0?M.ceil(sum+mx(0,vis-1)*gap):0;
}

// Normal-flow chrome chooses its clearance in the shape's unscrolled
// content coordinates. Ancestor scroll offsets otherwise feed back into
// marginTop on resize/observer turns and can grow the scroll range without
// bound. Sticky/fixed chrome is viewport-relative above its pinned ancestor;
// a scroller inside it still moves its children and contributes its offset.
function contentScrollY(el,shapeEl){
let y=0;
for(let c=el;c&&c!==shapeEl&&c!==de;c=c.parentElement){
const pos=gcs(c).position;
if(pos==='sticky'||pos==='fixed')break;
const p=c.parentElement;
if(!p)break;
y+=p.scrollTop||0;
}
return y;
}

function attach(el){
if(tracked.has(el))return;
const saved={},applied={};
let hasSaved=0,writing=0,shapeEl=null,pObs=null,scroller=null,ro=null,mo=null,aMo=null,elMo=null,raf=0,lastKey='',lastRole='',stickyRestTop=null;
const es=el.style;
const snap=()=>{if(hasSaved)return;for(const p of CPROPS)saved[p]=es[p];hasSaved=1};
const rebase=()=>{if(!hasSaved){snap();return}for(const p of CPROPS)if(applied[p]===undefined||es[p]!==applied[p])saved[p]=es[p]};
const matches=()=>{for(const k in applied)if(es[k]!==applied[k])return false;return true};
const setProp=(k,v)=>{es[k]=v;applied[k]=es[k]};
const restore=()=>{
if(!hasSaved)return;
writing=1;
try{for(const k of CPROPS)es[k]=saved[k];for(const k in applied)delete applied[k];hasSaved=0}
finally{elMo?.takeRecords();writing=0}
};
const clear=()=>{if(!writing&&hasSaved)rebase();restore();delete el.dataset.exactChromeSafe;lastKey='';lastRole='';stickyRestTop=null};
const findSc=()=>{for(let c=el.parentElement;c&&c!==de;c=c.parentElement){if(isSc(gcs(c).overflowY))return c;if(c===shapeEl)break}return null};
const bindAncestors=()=>{
aMo?.disconnect();
if(!MO)return;
aMo=new MO(sched);
for(let c=el;c;c=c.parentElement)aMo.observe(c,{attributes:true,attributeFilter:SATTRS});
};
const onElStyle=recs=>{if(writing||!el.isConnected)return;if(recs.some(r=>r.type==='attributes')&&!matches()){rebase();lastKey='';apply()}else sched()};

function apply(){
raf=0;
if(!el.isConnected){detach();return}
const sEl=el.closest(SHAPE);
const pEl=el.parentElement;
if(sEl!==shapeEl||pEl!==pObs){
ro?.disconnect();mo?.disconnect();
if(scroller)scroller.removeEventListener('scroll',sched);
shapeEl=sEl;pObs=pEl;scroller=null;lastKey='';stickyRestTop=null;
if(shapeEl){
if(RO){ro=new RO(sched);ro.observe(shapeEl);ro.observe(el);if(pObs&&pObs!==shapeEl)ro.observe(pObs)}
if(MO){mo=new MO(sched);mo.observe(shapeEl,{attributes:true,attributeFilter:[...SATTRS,'style']})}
}
bindAncestors();
}
if(!shapeEl){clear();return}
const s=readSpec(shapeEl);
if(!s){clear();return}
const raw=ga(el,'data-exact-contour-chrome')||'bar';
const role=raw.startsWith('adaptive-')?raw.slice(9):raw;
if(role!==lastRole){
if(lastRole&&hasSaved){rebase();restore()}
if(scroller){scroller.removeEventListener('scroll',sched);scroller=null}
lastRole=role;lastKey='';stickyRestTop=null;
}
const sc=findSc();
if(sc!==scroller){
if(scroller)scroller.removeEventListener('scroll',sched);
scroller=sc;
if(scroller&&(role==='action'||role==='empty'))scroller.addEventListener('scroll',sched,{passive:true});
}
const ecs=gcs(el);
let effPad=mx(0,num(ecs,'--exact-chrome-focus-pad',4));
const ae=D.activeElement;
if(ae&&el.contains(ae)){
const acs=gcs(ae);
if(acs.outlineStyle!=='none')effPad=mx(effPad,M.ceil((parseFloat(acs.outlineWidth)||0)+mx(0,parseFloat(acs.outlineOffset)||0)));
}
const defMinW=mn(s.w-2*s.margin,mx(112,s.w*0.64));
const authoredMinW=num(ecs,'--exact-chrome-min-width',NaN);
const maxSafeW=mx(0,s.shape==='rounded-rect'?s.w-2*(s.margin+effPad):2*(s.rx-s.margin-effPad));
const needTitle=role==='bar'||role==='header';
const needIntrinsic=needTitle?measureNeedW(el):0;
const minReqW=N(authoredMinW)?mx(0,authoredMinW):mx(defMinW,mn(needIntrinsic,maxSafeW));
const sr=gbr(shapeEl),er=gbr(el);
const pR=pEl?gbr(pEl):sr,pcs=pEl?gcs(pEl):null;
const pL=pR.left+(pcs?(parseFloat(pcs.borderLeftWidth)||0)+(parseFloat(pcs.paddingLeft)||0):0)-sr.left;
const pRt=pR.right-(pcs?(parseFloat(pcs.borderRightWidth)||0)+(parseFloat(pcs.paddingRight)||0):0)-sr.left;
const curMT=parseFloat(es.marginTop)||0;
const curMB=parseFloat(es.marginBottom)||0;
const headerFlow=role==='bar'||role==='search'||role==='header';
const flowY=headerFlow?contentScrollY(el,shapeEl):0;
let baseTop=er.top-sr.top-curMT+flowY;
// A sticky element's clamped rect is not its margin-bearing resting box.
// Retain that resting coordinate while any containing scroller is displaced;
// if first mounted while scrolled, use a bounded viewport fallback.
if(headerFlow&&ecs.position==='sticky'){
let displaced=false;
for(let c=pEl;c&&c!==de;c=c.parentElement){
if(c.scrollTop){displaced=true;break}
if(c===shapeEl)break;
}
if(displaced)baseTop=stickyRestTop??mx(0,baseTop);
else stickyRestTop=baseTop;
}else stickyRestTop=null;
const curPT=applied.paddingTop!==undefined&&es.paddingTop===applied.paddingTop?0:(parseFloat(ecs.paddingTop)||0);
const h=mx((er.height||0)-curPT,24);
const scR=sc?gbr(sc):null;
const tA=sc?mx(0,(sc.scrollHeight-curMB)-(er.bottom-scR.top+sc.scrollTop)):0;
const key=`${s.shape}|${s.w}x${s.h}|${s.chin}|${s.cr}|${s.margin}|${effPad}|${minReqW}|${role}|${M.round(baseTop)}|${M.round(h)}|${M.round(tA)}|${M.round(pL)}|${M.round(pRt)}`;
if(key===lastKey&&matches())return;
lastKey=key;
snap();

writing=1;
try{
for(const k in applied)delete applied[k];
const isFlex=pcs&&pcs.display.includes('flex');
if(role==='bar'||role==='search'||role==='header'){
let targetTop=baseTop;
const targetHalf=mn(minReqW/2,maxSafeW/2);
const defTop=minTopFor(s,mn(defMinW/2,maxSafeW/2),effPad);
const bandCap=mx(defTop,defTop+M.ceil(h*0.35));
const maxTop=mx(baseTop,mn(M.floor(s.cy-h/2),bandCap));
const needTop=mn(maxTop,minTopFor(s,targetHalf,effPad));
if(baseTop<needTop)targetTop=needTop;
// A later scrolling header can have an authored content position
// below the initial viewport. Keep its resting width usable; the actual
// outer shape mask clips it during entry/exit without moving the row.
const y0=flowY!==0&&targetTop+h>s.h-s.chin?mx(0,s.cy-h/2):targetTop,y1=y0+h;
const hw=mn(halfAt(s,y0,effPad),halfAt(s,y1,effPad));
const safeL=M.round(s.cx-hw),safeR=M.round(s.cx+hw),safeW=mx(0,safeR-safeL);
setProp('boxSizing','border-box');
setProp('paddingTop','0px');
setProp('paddingInline','0px');
setProp('marginTop',`${mx(0,M.ceil(targetTop-baseTop))}px`);
setProp('marginLeft',`${safeL-pL}px`);
setProp('marginRight',`${pRt-safeR}px`);
setProp('width',`${safeW}px`);
setProp('maxWidth',`${safeW}px`);
if(isFlex)setProp('alignSelf','flex-start');
if(role==='header'){setProp('justifyContent','center');setProp('textAlign','center')}
}else{
const safeTop=s.margin+effPad,safeBot=s.h-s.chin-s.margin-effPad;
const minH=mn(s.rx-s.margin-effPad,52);
const maxBot=maxBotFor(s,minH,effPad);
const addMB=sc?mx(0,M.ceil((scR.bottom-sr.top-maxBot)-tA)):0;
const vy0=clamp(baseTop,safeTop,safeBot),vy1=clamp(baseTop+h,safeTop,safeBot);
const hw=mx(minH,mn(halfAt(s,vy0,effPad),halfAt(s,vy1,effPad)));
const safeW=mx(0,M.floor(hw*2));
setProp('boxSizing','border-box');
setProp('maxWidth',`${safeW}px`);
setProp('marginBottom',`${addMB}px`);
if(M.abs((pL+pRt)/2-s.cx)>=0.5){
setProp('width','fit-content');
if(isFlex)setProp('alignSelf','flex-start');
const aw=mn(safeW,gbr(el).width||safeW);
setProp('marginLeft',`${M.round(s.cx-aw/2-pL)}px`);
setProp('marginRight',`${M.round(pRt-(s.cx+aw/2))}px`);
}else{
setProp('marginLeft','auto');
setProp('marginRight','auto');
}
if(role==='empty')setProp('textAlign','center');
}
el.dataset.exactChromeSafe='1';
shapeEl.dispatchEvent(new Event('exact-contour-chrome'));
}finally{
elMo?.takeRecords();
writing=0;
}
}

function sched(){if(!raf)raf=requestAnimationFrame(apply)}
function detach(){
if(raf)cancelAnimationFrame(raf);
if(scroller)scroller.removeEventListener('scroll',sched);
el.removeEventListener('focusin',sched);el.removeEventListener('focusout',sched);
ro?.disconnect();mo?.disconnect();aMo?.disconnect();elMo?.disconnect();
clear();tracked.delete(el);
}
tracked.set(el,{detach,sched});
if(MO){elMo=new MO(onElStyle);elMo.observe(el,{attributes:true,attributeFilter:['style'],childList:true,subtree:true,characterData:true})}
el.addEventListener('focusin',sched);
el.addEventListener('focusout',sched);
bindAncestors();
apply();
}

function scan(n){
if(n.nodeType!==1)return;
if(n.matches&&n.matches(CHROME))attach(n);
if(n.querySelectorAll)for(const e of n.querySelectorAll(CHROME))attach(e);
}

function init(){
scan(de);
if(MO){
new MO(recs=>{
let rm=0;
for(const m of recs){
if(m.type==='attributes'){
const t=m.target;
if(t.nodeType===1){
if(t.matches(CHROME)){const st=tracked.get(t);if(st)st.sched();else attach(t)}
else tracked.get(t)?.detach();
}
continue;
}
for(const a of m.addedNodes)scan(a);
if(m.removedNodes.length)rm=1;
}
if(rm&&tracked.size)for(const[el,st]of tracked)if(!el.isConnected)st.detach();
}).observe(de,{childList:true,subtree:true,attributes:true,attributeFilter:['data-exact-contour-chrome']});
}
}
if(D.readyState==='loading')D.addEventListener('DOMContentLoaded',init,{once:true});
else init();
