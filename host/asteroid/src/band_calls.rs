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
