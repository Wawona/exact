//! Native passive page-position projection. Shared Contract state owns the
//! page count/index; the actual stock toolkit draws the indicator.
use crate::{Calls,Http,Rect,WatchSession};

/// Measured, noninteractive native page indicator.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct NativePageIndicator {
    /// Shared node id (stable identity for native view).
    pub node:u32,
    /// Actual shared visual bounds.
    pub rect:Rect,
    /// Number of logical pages.
    pub count:u32,
    /// Current page (zero-based).
    pub index:u32,
}

impl<C:Calls,H:Http> WatchSession<C,H>{
    /// Return explicitly authored passive page indicator metadata from the
    /// actual shared layout. Visual bounds may be outside the reserved
    /// touch region but may not cross the physical panel or an obstruction.
    pub fn native_page_indicators(&self)->Result<Vec<NativePageIndicator>,String>{
        let mut indicators=Vec::new();
        if !self.host.companion().nodes.values().any(|m|m.dataset.as_deref().is_some_and(|d|d.contains("page-indicator"))){
            return Ok(indicators);
        }
        let snapshot=self.host.snapshot();
        for node in snapshot.reading_order(){
            let Some(meta)=self.host.companion().nodes.get(&node) else {continue};
            let Some(raw)=meta.dataset.as_deref() else{continue};
            let data:std::collections::BTreeMap<String,String>=serde_json::from_str(raw).unwrap_or_default();
            if data.get("page-indicator").map(String::as_str)!=Some("true"){continue;}
            let count=data.get("page-count").and_then(|v|v.parse::<u32>().ok()).ok_or("invalid native page count")?;
            let index=data.get("page-index").and_then(|v|v.parse::<u32>().ok()).ok_or("invalid native page index")?;
            if !(2..=16).contains(&count) || index>=count{return Err("native page indicator count/index outside admission".into());}
            let (x,y,w,h)=snapshot.window_frame(node).ok_or("page indicator lacks shared layout")?;
            let rect=Rect::snap(x,y,w,h);
            if rect.is_empty() || rect.w<(rect.h as u32*count) as i32
                || (rect.y..rect.y+rect.h).any(|py|(rect.x..rect.x+rect.w).any(|px|
                    !self.region.visible(px as f64+0.5,py as f64+0.5))){
                return Err("page indicator exceeds physical watch visual bounds".into());
            }
            if self.native_actions().rows.iter().any(|r|r.target.node==node){
                return Err("native page indicator must be passive".into());
            }
            indicators.push(NativePageIndicator{node,rect,count,index});
        }
        Ok(indicators)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WatchRegion,WatchViewport};
    const FIXTURE:&str=r#"component App:
  state page = 0
  action next:
    page = 1
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      button press=next width="100%" height=60 testId="next":
        text "Next"
      view width=20 height=8 data-page-indicator="true" data-page-count="2" data-page-index=`${page}`
"#;
    #[test]
    fn native_page_index_is_shared_state_and_passive_visual_geometry(){
        let s=WatchSession::boot_safe(contract::compile(FIXTURE).unwrap(),"/",(),(),WatchRegion::unobstructed(WatchViewport::default()),(40,32)).unwrap();
        let indicators=s.native_page_indicators().unwrap();
        assert_eq!(indicators.len(),1);
        assert_eq!(indicators[0].index,0);
        assert_eq!(indicators[0].count,2);
    }
}
