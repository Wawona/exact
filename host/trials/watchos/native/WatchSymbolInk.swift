import WatchKit
// Native binding of Rust's canonical Exact color-role/fill values. No palette.
func watchRGBA(_ packed:UInt32?) -> UIColor? {
  guard let packed else{return nil}
  return UIColor(red:CGFloat((packed>>24)&255)/255,green:CGFloat((packed>>16)&255)/255,blue:CGFloat((packed>>8)&255)/255,alpha:CGFloat(packed&255)/255)
}
