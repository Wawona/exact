//! Rust geometry provider for Contracts, independent of application or QML.
use crate::{Answer, BandPreference, Calls, ControlBand, WatchRegion, WatchShape};
use exact_plan::Value;
use std::{cell::RefCell, rc::Rc};

/// Projects measured shape-aware control bands; delegates ordinary app sources.
pub struct WatchBandCalls<C> {
    downstream: C,
    region: Rc<RefCell<WatchRegion>>,
}
impl<C> WatchBandCalls<C> {
    pub(crate) fn new(downstream: C, region: Rc<RefCell<WatchRegion>>) -> Self {
        Self { downstream, region }
    }
}
impl<C: Calls> Calls for WatchBandCalls<C> {
    fn durable() -> bool { C::durable() }
    fn cancellable() -> bool { C::cancellable() }
    fn cancel(&mut self, key: u64) { self.downstream.cancel(key); }
    fn call(&mut self, name: &str, args: &[Value], answer: Answer) {
        let region = self.region.borrow();
        match name {
            "watchControlBands" => answer.give(project(&region, args)),
            "watchPreferredControlBands" => answer.give(project_preferred(&region, args)),
            "watchNativeChromeBands" => answer.give(project_chrome(&region, args)),
            _ => { drop(region); self.downstream.call(name, args, answer); }
        }
    }
}
fn integer(value: &Value) -> Option<u32> {
    value.as_number().filter(|x| x.is_finite() && *x >= 0. && *x <= 2048. && x.fract() == 0.).map(|x| x as u32)
}
fn number(x: u32) -> Value { Value::Number(f64::from(x)) }
fn project(region: &WatchRegion, args: &[Value]) -> Result<Value, String> {
    let [Value::List(counts), width, height, gap] = args else { return Err("watchControlBands expects counts, minimum width, minimum height, gap".into()); };
    let counts = counts.iter().map(integer).collect::<Option<Vec<_>>>().ok_or("invalid row control count")?;
    let (w, h, gap) = (integer(width).ok_or("invalid control width")?, integer(height).ok_or("invalid control height")?, integer(gap).ok_or("invalid gap")?);
    Ok(record(region, region.fit_ordered_control_bands(&counts, w, h, gap).unwrap_or_default()))
}
fn project_preferred(region: &WatchRegion, args: &[Value]) -> Result<Value, String> {
    let [Value::List(rows), width, height, hgap, vgap] = args else {
        return Err("watchPreferredControlBands expects rows, minimum width/height, horizontal/vertical gaps".into());
    };
    let rows = rows.iter().map(|r| {
        let Value::Record(fields) = r else { return None };
        let [count,top,bottom] = fields.as_slice() else { return None };
        Some(BandPreference {count:integer(count)?, top:integer(top)?, bottom:integer(bottom)?})
    }).collect::<Option<Vec<_>>>().ok_or("invalid band preference")?;
    let w = integer(width).ok_or("invalid control width")?;
    let h = integer(height).ok_or("invalid control height")?;
    let horizontal = integer(hgap).ok_or("invalid horizontal gap")?;
    let vertical = integer(vgap).ok_or("invalid vertical gap")?;
    Ok(record(region, region.fit_preferred_control_bands(&rows,w,h,horizontal,vertical).unwrap_or_default()))
}
fn record(region: &WatchRegion, bands: Vec<ControlBand>) -> Value {
    let round = matches!(region.viewport().shape(), WatchShape::Round { .. });
    let curved = match region.viewport().shape() { WatchShape::Round { .. } => true, WatchShape::Rectangle { radius } => radius != 0 };
    Value::record(vec![Value::Bool(curved), Value::Bool(round), Value::list(bands.into_iter().map(|b| Value::record(vec![
        number(b.top), number(b.bottom), number(b.span.left), number(b.span.right),
    ])).collect())])
}


// The caller supplies measured title reserve and control/body minima. No
// native action names, routes, text, or state belong to this geometry source.
fn project_chrome(region:&WatchRegion,args:&[Value])->Result<Value,String>{
    let [Value::Record(fields)]=args else{return Err("watchNativeChromeBands expects one typed request".into())};
    let [tw,th,leading,trailing,bw,bh,hgap,vgap,padding,body_w,body_h]=fields.as_slice()
        else{return Err("invalid native chrome request fields".into())};
    let measured=|v:&Value|integer(v).ok_or("invalid native chrome dimension");
    let(tw,th)=(measured(tw)?,measured(th)?);
    let title=match(tw,th){(0,0)=>None,(0,_)|(_,0)=>return Err("incomplete native title reserve".into()),_=>Some([tw,th])};
    let r=crate::NativeChromeRequest{
        title,leading:measured(leading)?,trailing:measured(trailing)?,
        target:[measured(bw)?,measured(bh)?],horizontal_gap:measured(hgap)?,
        vertical_gap:measured(vgap)?,in_band_padding:measured(padding)?,
        minimum_body_width:measured(body_w)?,minimum_body_height:measured(body_h)?,
    };
    let bands=region.fit_native_chrome_bands(r).ok_or("no safe native chrome bands")?;
    let rect=|b:crate::NativeChromeRect|Value::record(vec![number(b.x),number(b.y),number(b.w),number(b.h)]);
    Ok(Value::record(vec![
        Value::list(bands.title.into_iter().map(rect).collect()),
        Value::list(bands.leading.into_iter().map(rect).collect()),
        Value::list(bands.trailing.into_iter().map(rect).collect()),
        number(bands.body_top),
    ]))
}
