const doc=root.getRootNode();
const groups=Object.keys(rules).map(r=>'[role='+r+']').join(',');
const group=n=>n.closest?.(groups);
const mount=root.nodeType===1?root:null;
function takes(p,i){
    const {axis,orient}=rules[p.role];
    return axis&&(axis==='both'||!(i%2)===(axis==='vertical'||orient&&p.ariaOrientation==='vertical'));
}
function members(p){
    const {selector,direct}=rules[p.role];
    return [...p.querySelectorAll('button,a[href]')].filter(n=>
        (direct?n.parentNode:group(n))===p&&n.matches(selector));
}
const eligible=n=>!n.closest(':disabled,[inert],[aria-disabled=true],dialog:not([open])')&&
    n.checkVisibility({visibilityProperty:1})&&[...n.getClientRects()].some(r=>r.width*r.height);
const state=new WeakMap(),seen=new WeakSet(),neg=new WeakSet(),written=new WeakMap();
const pending=[];
let flushing=false;
let focused=doc.activeElement;
function syncNeg(n){
    if(n.hasAttribute?.('tabindex')&&n.tabIndex<0)neg.add(n);
    else neg.delete(n);
    written.delete(n);
    seen.add(n);
}
function syncAdded(n){
    if(!seen.has(n)||!written.has(n)||(n.hasAttribute('tabindex')?n.tabIndex:null)!==written.get(n))syncNeg(n);
}
function resyncAdded(node){
    if(node.matches('button,a[href]'))syncAdded(node);
    if(node.childElementCount)node.querySelectorAll('button,a[href]').forEach(syncAdded);
}
function drain(records){
    for(const {target,addedNodes,attributeName} of records){
        if(attributeName==='tabindex'&&target.matches?.('button,a[href]'))syncNeg(target);
        for(const n of addedNodes){
            if(n.nodeType!==1)continue;
            if(group(n))resyncAdded(n);
            else if(n.childElementCount)n.querySelectorAll(groups).forEach(resyncAdded);
        }
    }
}
function capture(){
    const before=mo.takeRecords();
    if(before.length){
        drain(before);
        pending.push(before);
        if(!flushing){
            flushing=true;
            queueMicrotask(()=>{
                flushing=false;
                for(const batch of pending.splice(0))process(batch,true);
            });
        }
    }
}
function update(p,sel){
    if(!p?.isConnected||!root.contains(p)||p.hasAttribute('data-exact-key')||
        p.closest('[data-exact-tabs]')!==mount)return;
    capture();
    const all=members(p),isToolbar=p.role==='toolbar';
    const live=new Set(all.filter(eligible)),active=doc.activeElement;
    if(!isToolbar)for(const n of all)if(!seen.has(n))syncNeg(n);
    const liveEntry=isToolbar?live:new Set(all.filter(n=>live.has(n)&&!neg.has(n)));
    const prev=state.get(p),old=prev?.stop,origin=prev?.active||old;
    const lost=origin&&origin===focused&&!live.has(origin);
    const take=lost&&(!active||active===doc.body||active===origin);
    const activeLive=live.has(active)?active:null;
    let stop=activeLive?(isToolbar||!neg.has(activeLive)?activeLive:null):undefined;
    if(stop===undefined&&isToolbar)stop=all.find(n=>live.has(n)&&n.tabIndex===0);
    if(stop===undefined&&old&&(!sel||isToolbar)){
        const i=prev.all.indexOf(old);
        stop=liveEntry.has(old)?old:prev.all.slice(i+1).find(n=>liveEntry.has(n))||
            prev.all.slice(0,i).reverse().find(n=>liveEntry.has(n));
    }
    if(stop===undefined){
        stop=all.find(n=>liveEntry.has(n)&&(n.ariaSelected==='true'||n.ariaChecked==='true'))||
            (sel&&old&&liveEntry.has(old)?old:undefined)||
            liveEntry.values().next().value;
    }
    state.set(p,{all,stop,active:activeLive});
    let wrote=false;
    for(const n of all){
        const index=n===stop?0:-1;
        if(n.tabIndex!==index){
            written.set(n,index);
            seen.add(n);
            n.tabIndex=index;
            wrote=true;
        }
    }
    if(wrote)mo.takeRecords();
    if(lost)focused=null;
    if(take){
        let target=stop;
        if(!target&&origin){
            const i=prev.all.indexOf(origin);
            target=prev.all.slice(i+1).find(n=>live.has(n))||
                prev.all.slice(0,i).reverse().find(n=>live.has(n));
        }
        target?.focus();
    }
}
root.addEventListener('focusin',e=>{
    focused=e.target;
    update(group(focused));
});
root.addEventListener('focusout',e=>{
    const p=group(e.target);
    if(e.relatedTarget){
        focused=null;
        if(p&&p!==group(e.relatedTarget)&&neg.has(e.target))update(p);
    }else queueMicrotask(()=>{
        if(focused===e.target&&eligible(focused)){
            focused=null;
            if(p&&neg.has(e.target))update(p);
        }
    });
});
function scan(node,dirty){
    if(node.nodeType!==1)return;
    if(node.matches(groups))dirty.add(node);
    if(node.childElementCount)node.querySelectorAll(groups).forEach(p=>dirty.add(p));
}
function process(records,drained){
    if(drained!==true)drain(records);
    const dirty=new Set(),selDirty=new Set();
    for(const {target,addedNodes,attributeName} of records){
        const p=group(target);
        if(p){
            dirty.add(p);
            if(attributeName==='aria-checked'||attributeName==='aria-selected')selDirty.add(p);
        }
        for(const n of addedNodes)scan(n,dirty);
        if(attributeName&&!p&&target.childElementCount)scan(target,dirty);
    }
    dirty.forEach(p=>update(p,selDirty.has(p)));
}
const mo=new MutationObserver(process);
mo.observe(root,{subtree:true,childList:true,attributeFilter:['role','disabled','aria-disabled','inert','open','hidden','tabindex','style','class','aria-checked','aria-selected']});
root.addEventListener('toggle',e=>e.target.querySelectorAll(groups).forEach(update),true);
root.querySelectorAll(groups).forEach(update);
