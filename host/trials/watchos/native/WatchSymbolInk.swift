import WatchKit
// The watch SDK forbids UIKit system color accessors. Use the same canonical
// Exact dark color-role fallback from kernel/tables/schema.json, never app-specific tints.
func watchSymbolInk(_ role: UInt32) -> UIColor? {
  let rgb: UInt32
  switch role {
  case 31: rgb = 0xff4245
  case 32: rgb = 0xff9230
  case 33: rgb = 0xffd600
  case 34: rgb = 0x30d158
  case 35: rgb = 0x00dac3
  case 36: rgb = 0x00d2e0
  case 37: rgb = 0x3cd3fe
  case 38: rgb = 0x0091ff
  case 39: rgb = 0x6d7cff
  case 40: rgb = 0xdb34f2
  case 41: rgb = 0xff375f
  case 42: rgb = 0xb78a66
  case 43: rgb = 0x8e8e93
  default: return nil
  }
  return UIColor(red:CGFloat((rgb >> 16) & 255)/255,green:CGFloat((rgb >> 8) & 255)/255,blue:CGFloat(rgb & 255)/255,alpha:1)
}
