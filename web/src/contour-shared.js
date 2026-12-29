// Pure stateless contour geometry helpers shared by elliptical.js and
// contour-chrome.js inside a single opted-in IIFE emitted by grouped.rs.
const SHAPE='[data-exact-display-shape]';
const VALID=new Set(['round','flat-tire','rounded-rect']);
const SOURCES=new Set(['host','diagnostic']);
const SATTRS=['data-exact-display-shape','data-exact-display-shape-source'];
const M=Math,mx=M.max,mn=M.min,N=Number.isFinite,D=document,de=D.documentElement,gcs=getComputedStyle;
const MO=typeof MutationObserver==='function'?MutationObserver:null;
const RO=typeof ResizeObserver==='function'?ResizeObserver:null;
const clamp=(v,a,b)=>v<a?a:v>b?b:v;
const num=(cs,k,fb)=>{const r=cs.getPropertyValue(k).trim();if(!r)return fb;if(!/^-?(?:\d+\.?\d*|\.\d+)(?:px)?$/i.test(r))return NaN;const v=parseFloat(r);return N(v)?v:NaN};
const gbr=e=>e.getBoundingClientRect();
const ga=(e,k)=>e.getAttribute(k);
const isSc=oy=>oy==='auto'||oy==='scroll'||oy==='overlay';

function readSpec(el){
const shape=ga(el,SATTRS[0]),source=ga(el,SATTRS[1]);
if(!VALID.has(shape)||!SOURCES.has(source))return null;
const rect=gbr(el),w=el.clientWidth||rect.width,h=el.clientHeight||rect.height;
if(!N(w)||!N(h)||w<64||h<64)return null;
const cs=gcs(el),dR=mn(w,h)/2;
const margin=num(cs,'--exact-display-safe-margin',4);
const cx=num(cs,'--exact-display-cx',w/2),cy=num(cs,'--exact-display-cy',h/2);
const rx=num(cs,'--exact-display-rx',dR),ry=num(cs,'--exact-display-ry',dR);
const chin=shape==='flat-tire'?num(cs,'--exact-display-chin',0):0;
const cr=shape==='rounded-rect'?num(cs,'--exact-display-corner-radius',mn(w,h)*0.17):0;
if(!N(margin)||!N(cx)||!N(cy)||!N(rx)||!N(ry)||!N(chin)||!N(cr))return null;
if(margin<0||margin>=dR/2||cx<0||cx>w||cy<0||cy>h)return null;
if(rx<=margin+22||ry<=margin+22||rx>w*2||ry>h*2||chin<0||chin>=h-2*margin-44||cr<0||cr>dR)return null;
return{shape,source,w,h,cx,cy,rx,ry,chin,cr,margin,cs};
}

function halfAt(s,y,pad){
const m=s.margin+pad;
if(s.shape==='rounded-rect'){
const rE=mx(0,s.cr-m);
const dy=y<s.cr?s.cr-y:y>s.h-s.cr?y-(s.h-s.cr):0;
const st=mx(0,s.w/2-s.cr);
return dy<=0?s.w/2-m:dy>=rE?st:st+M.sqrt(rE*rE-dy*dy);
}
const rxE=mx(1,s.rx-m),ryE=mx(1,s.ry-m),v=(y-s.cy)/ryE;
return M.abs(v)>=1?0:M.sqrt(1-v*v)*rxE;
}

function clipPathFor(s){
if(s.shape==='rounded-rect')return`inset(0px round ${s.cr}px)`;
if(s.shape==='flat-tire'&&s.chin>0){
const yC=clamp(s.h-s.chin,s.cy-s.ry+1,s.cy+s.ry);
if(yC<s.cy+s.ry){
const t=(yC-s.cy)/s.ry,dx=s.rx*M.sqrt(mx(0,1-t*t));
return`path("M ${(s.cx+dx).toFixed(2)} ${yC.toFixed(2)} L ${(s.cx-dx).toFixed(2)} ${yC.toFixed(2)} A ${s.rx.toFixed(2)} ${s.ry.toFixed(2)} 0 ${yC>s.cy?1:0} 1 ${(s.cx+dx).toFixed(2)} ${yC.toFixed(2)} Z")`;
}
}
if(M.abs(s.rx-s.ry)<0.01&&M.abs(s.cx-s.w/2)<0.5&&M.abs(s.cy-s.h/2)<0.5)
return`circle(${s.rx.toFixed(2)}px at ${s.cx.toFixed(2)}px ${s.cy.toFixed(2)}px)`;
return`ellipse(${s.rx.toFixed(2)}px ${s.ry.toFixed(2)}px at ${s.cx.toFixed(2)}px ${s.cy.toFixed(2)}px)`;
}
