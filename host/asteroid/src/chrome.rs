//! Shape-aware native header geometry. The host supplies measured native
//! text and minimum control dimensions; Rust chooses safe bands. A native
//! PageHeader has no arbitrary action slots, so the title and actual
//! interactive controls can occupy independent bands without a second
//! navigation or layout authority.
use crate::{SafeSpan,WatchRegion};

/// An integer logical-pixel rectangle with exclusive right/bottom.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct NativeChromeRect {
    /// Left logical coordinate.
    pub x:u32,
    /// Top logical coordinate.
    pub y:u32,
    /// Width in logical pixels.
    pub w:u32,
    /// Height in logical pixels.
    pub h:u32,
}

/// Measured native dimensions. All sizes include actual native text bounds
/// or control hit bounds, not the smaller visual glyph. Explicit title
/// absence is distinct from an unmeasured or empty title.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct NativeChromeRequest {
    /// Optional measured title width and height.
    pub title:Option<[u32;2]>,
    /// Number of leading actions.
    pub leading:u32,
    /// Number of trailing actions.
    pub trailing:u32,
    /// Actual minimum control width and height, including the hit bounds.
    pub target:[u32;2],
    /// Minimum horizontal space between action targets.
    pub horizontal_gap:u32,
    /// Minimum separation between title, action chord and body.
    pub vertical_gap:u32,
    /// Horizontal safety padding at the silhouette and occlusions.
    pub in_band_padding:u32,
    /// Minimum useful width required by the body content.
    pub minimum_body_width:u32,
    /// Minimum useful height required by the body content.
    pub minimum_body_height:u32,
}

/// Safe chrome geometry returned to the shared layout.
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct NativeChromeBands {
    /// Actual passive title reserve, absent if not requested.
    pub title:Option<NativeChromeRect>,
    /// Each logical action rectangle is in declared left-to-right order.
    pub leading:Vec<NativeChromeRect>,
    /// Trailing action rectangles in declared left-to-right order.
    pub trailing:Vec<NativeChromeRect>,
    /// The body normal layout must start no earlier than this boundary.
    pub body_top:u32,
}

fn group_width(n:u32,width:u32,gap:u32)->Option<u32>{
    if n==0{return Some(0)}
    n.checked_mul(width)?.checked_add((n-1).checked_mul(gap)?)
}
fn centered(span:SafeSpan,screen:u32,width:u32)->bool{
    if width>screen{return false}
    let left=(screen-width)/2;
    span.left<=left&&span.right>=left+width
}

impl WatchRegion {
    /// Fit the earliest safe title followed by an independent action chord.
    /// The title stays screen-centered even around asymmetric occlusions.
    /// The title may be absent if the authored route intentionally has no
    /// heading; this solver never manufactures a title or action. Refuse if
    /// actual measured title, minimum targets, and body cannot all fit.
    /// Bounds are constrained to touch-safe spans even for passive text;
    /// later native reserved-region policy may choose less restrictive
    /// visible-only bounds for passive paint, but never for controls.
    pub fn fit_native_chrome_bands(&self,r:NativeChromeRequest)->Option<NativeChromeBands>{
        let(w,h)=self.viewport().size();
        if w>2048||h>2048||r.leading.checked_add(r.trailing)?>16||r.minimum_body_height==0
            ||r.minimum_body_width==0||r.minimum_body_width>w
            ||r.target[0]==0||r.target[1]==0{return None}
        if r.title.is_some_and(|[tw,th]|tw==0||th==0||tw>w||th>h){return None}
        let left=group_width(r.leading,r.target[0],r.horizontal_gap)?;
        let right=group_width(r.trailing,r.target[0],r.horizontal_gap)?;
        let middle=if r.leading>0&&r.trailing>0{r.horizontal_gap}else{0};
        let needed=left.checked_add(right)?.checked_add(middle)?;
        if needed>w{return None}
        let upper=h.checked_sub(r.minimum_body_height)?;
        let actions=needed!=0;
        let mut title=None;
        let mut next=0;
        if let Some([tw,th])=r.title{
            let last=upper.checked_sub(th)?;
            let y=(0..=last).find(|&y|self.safe_spans(y,y+th,r.in_band_padding)
                .into_iter().any(|s|centered(s,w,tw)))?;
            title=Some(NativeChromeRect{x:(w-tw)/2,y,w:tw,h:th});
            next=y.checked_add(th)?;
        }
        let mut leading=Vec::new();let mut trailing=Vec::new();
        if actions{
            if title.is_some(){next=next.checked_add(r.vertical_gap)?;}
            let last=upper.checked_sub(r.target[1])?;
            let (y,span)=(next..=last).find_map(|y|{
                self.safe_spans(y,y+r.target[1],r.in_band_padding).into_iter()
                    .filter(|s|s.right-s.left>=needed)
                    .max_by_key(|s|(s.right-s.left,u32::MAX-(s.left+s.right).abs_diff(w)))
                    .map(|span|(y,span))
            })?;
            for i in 0..r.leading{
                let x=span.left.checked_add(i.checked_mul(r.target[0])?)?.checked_add(i.checked_mul(r.horizontal_gap)?)?;
                leading.push(NativeChromeRect{x,y,w:r.target[0],h:r.target[1]});
            }
            let right_start=span.right-right;
            for i in 0..r.trailing{
                let x=right_start.checked_add(i.checked_mul(r.target[0])?)?.checked_add(i.checked_mul(r.horizontal_gap)?)?;
                trailing.push(NativeChromeRect{x,y,w:r.target[0],h:r.target[1]});
            }
            next=y.checked_add(r.target[1])?;
        }
        if title.is_some()||actions{next=next.checked_add(r.vertical_gap)?;}
        // A minimum-sized real body band must still fit. This does not
        // authorize a whole scrolling viewport; the existing normal scene
        // admission must verify that separately.
        let body_y=(next..=upper).find(|&y|self.safe_spans(y,y+r.minimum_body_height,r.in_band_padding)
            .iter().any(|s|s.right-s.left>=r.minimum_body_width))?;
        Some(NativeChromeBands{title,leading,trailing,body_top:body_y})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{WatchInsets,WatchOcclusion,WatchViewport};
    fn request()->NativeChromeRequest{NativeChromeRequest{
        title:Some([68,20]),leading:1,trailing:1,target:[40,40],
        horizontal_gap:4,vertical_gap:3,in_band_padding:2,minimum_body_width:100,minimum_body_height:80
    }}
    fn check(region:&WatchRegion,r:NativeChromeRequest,b:&NativeChromeBands){
        let (w,h)=region.viewport().size();
        let mut rects=Vec::new();
        if let Some(t)=b.title{
            assert!((2*t.x+t.w).abs_diff(w)<=1);
            assert_eq!([t.w,t.h],r.title.unwrap());rects.push(t);
        }
        for &a in b.leading.iter().chain(b.trailing.iter()){
            assert_eq!([a.w,a.h],r.target);rects.push(a);
        }
        assert_eq!(b.leading.len(),r.leading as usize);assert_eq!(b.trailing.len(),r.trailing as usize);
        for(i,a)in rects.iter().enumerate(){
            assert!(a.y+a.h<=b.body_top);
            assert!(region.safe_spans(a.y,a.y+a.h,r.in_band_padding).iter()
                .any(|s|s.left<=a.x&&s.right>=a.x+a.w));
            for c in &rects[..i]{
                assert!(a.x+a.w<=c.x||c.x+c.w<=a.x||a.y+a.h<=c.y||c.y+c.h<=a.y);
            }
        }
        assert!(b.body_top+r.minimum_body_height<=h);
        assert!(region.safe_spans(b.body_top,b.body_top+r.minimum_body_height,r.in_band_padding)
            .iter().any(|s|s.right-s.left>=r.minimum_body_width));
    }
    #[test]
    fn centered_title_and_independent_action_chord_cover_real_shapes(){
        for(size,shape)in [("192x192","round"),("240x240","round"),("240x216","flat-tire:24"),
            ("192x192","square"),("184x224","rounded:24")]{
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let r=request();let b=region.fit_native_chrome_bands(r).unwrap();
            check(&region,r,&b);
            let old=region.rectangular_content_insets(40,40).unwrap();
            if shape=="round"||shape.starts_with("flat-tire"){
                assert!(b.title.unwrap().y<old.top);
            }
        }
    }
    #[test]
    fn narrow_asymmetric_obstruction_never_shifts_title_or_overlaps_controls(){
        let region=WatchRegion::new(WatchViewport::default(),WatchInsets{left:9,right:2,top:5,bottom:8},
            vec![WatchOcclusion::Rectangle{left:108,top:0,right:152,bottom:25}]).unwrap();
        let r=request();let b=region.fit_native_chrome_bands(r).unwrap();
        check(&region,r,&b);
        assert!(b.title.unwrap().y>25);
    }
    #[test]
    fn absent_title_does_not_create_one_and_invalid_metrics_fail_closed(){
        let region=WatchRegion::unobstructed(WatchViewport::default());
        let r=NativeChromeRequest{title:None,..request()};
        let b=region.fit_native_chrome_bands(r).unwrap();
        check(&region,r,&b);assert!(b.title.is_none());
        assert!(region.fit_native_chrome_bands(NativeChromeRequest{title:Some([0,20]),..r}).is_none());
        assert!(region.fit_native_chrome_bands(NativeChromeRequest{leading:17,..r}).is_none());
        assert!(region.fit_native_chrome_bands(NativeChromeRequest{minimum_body_height:240,..r}).is_none());
        assert!(region.fit_native_chrome_bands(NativeChromeRequest{minimum_body_width:241,..r}).is_none());
        assert!(region.fit_native_chrome_bands(NativeChromeRequest{horizontal_gap:u32::MAX,..request()}).is_none());
        let lone=NativeChromeRequest{leading:1,trailing:0,horizontal_gap:u32::MAX,..r};
        check(&region,lone,&region.fit_native_chrome_bands(lone).unwrap());
    }
}
