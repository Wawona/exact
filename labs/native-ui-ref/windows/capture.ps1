param(
  [Parameter(Mandatory=$true)][string]$Stock,
  [Parameter(Mandatory=$true)][string]$Exact,
  [Parameter(Mandatory=$true)][string]$Plan,
  [Parameter(Mandatory=$true)][string]$UiaExecutable,
  [Parameter(Mandatory=$true)][string]$Output
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class WinRef {
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
 [StructLayout(LayoutKind.Sequential)] public struct Gui { public uint Size,Flags; public IntPtr Active,Focus,Capture,MenuOwner,MoveSize,Caret; public Rect CaretRect; }
 public delegate bool EnumProc(IntPtr h,IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb,IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h,EnumProc cb,IntPtr l);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int show);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int height,uint flags);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool GetGUIThreadInfo(uint id, ref Gui info);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,IntPtr l,uint flags,uint timeout,out IntPtr result);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageTimeoutW")] public static extern IntPtr SendTextTimeout(IntPtr h,uint msg,IntPtr w,string l,uint flags,uint timeout,out IntPtr result);
 public static bool Focused(IntPtr h){uint pid;var thread=GetWindowThreadProcessId(h,out pid);var info=new Gui();info.Size=(uint)Marshal.SizeOf(typeof(Gui));return GetGUIThreadInfo(thread,ref info)&&info.Focus==h;}
 public static string Text(IntPtr h){var b=new StringBuilder(512);GetWindowText(h,b,b.Capacity);return b.ToString();}
 public static string Class(IntPtr h){var b=new StringBuilder(128);GetClassName(h,b,b.Capacity);return b.ToString();}
 public static IntPtr Owned(uint pid,string cls) { IntPtr found=IntPtr.Zero; EnumWindows((h,l)=>{uint p;GetWindowThreadProcessId(h,out p);if(p==pid&&IsWindowVisible(h)&&Class(h)==cls){found=h;return false;}return true;},IntPtr.Zero);return found; }
 public static IntPtr[] Children(IntPtr h) {var a=new List<IntPtr>();EnumChildWindows(h,(c,l)=>{if(IsWindowVisible(c))a.Add(c);return true;},IntPtr.Zero);return a.ToArray();}
 public static IntPtr Send(IntPtr h,uint m,IntPtr w,IntPtr l){IntPtr r;if(SendMessageTimeout(h,m,w,l,2,3000,out r)==IntPtr.Zero)throw new Exception("message timeout "+m);return r;}
 public static void TextSet(IntPtr h,string value){IntPtr r;if(SendTextTimeout(h,0x000c,IntPtr.Zero,value,2,3000,out r)==IntPtr.Zero)throw new Exception("WM_SETTEXT timeout");}
}
'@
New-Item -ItemType Directory -Force $Output | Out-Null
$Output=(Resolve-Path $Output).Path
function Wait-Value($Read,[string]$What) {
  $until=(Get-Date).AddSeconds(15)
  do { $v=&$Read; if($v){return $v}; Start-Sleep -Milliseconds 100 } while((Get-Date) -lt $until)
  throw "Timed out: $What"
}
function Child-Class([IntPtr]$h,[string]$class,[string]$caption='') {
  $c=@([WinRef]::Children($h) | Where-Object { [WinRef]::Class($_) -eq $class -and (!$caption -or [WinRef]::Text($_) -eq $caption) })
  if($c.Count -ne 1){throw "Expected one $class '$caption', found $($c.Count)"}
  return $c[0]
}
function Native-Selected([IntPtr]$list) {
  return [WinRef]::Send($list,0x100c,[IntPtr](-1),[IntPtr]2).ToInt64()
}
function Native-Count([IntPtr]$list) {
  return [WinRef]::Send($list,0x1004,[IntPtr]0,[IntPtr]0).ToInt64()
}
$script:uiaChecks=@()
function UIA-Selected([IntPtr]$list,[string]$name,[string]$phase) {
  $expected=if($name){$name}else{'none'}
  $count=Native-Count $list
  $PSNativeCommandUseErrorActionPreference=$false
  $result=&$UiaExecutable '--assert' ($list.ToInt64().ToString()) 'Machine navigation' $expected ($count.ToString()) 2>&1
  $code=$LASTEXITCODE
  $file=Join-Path $Output "uia-$phase.txt"
  $result | Set-Content $file
  $joined=$result -join "`n"
  $script:uiaChecks+=@{phase=$phase;expected=$expected;native_row_count=$count;exit_code=$code;sha256=(Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant();strict=($code -eq 0);native_name=($joined -match 'strict_native_name=1');selection_pattern=($joined -match 'strict_selection_pattern=1');selection_items=($joined -match 'strict_selection_items=1')}
  # Retain independent interaction and screenshot proof even if accessibility fails.
  # The overall capture gate fails after all native checks have completed.
}
function Capture([IntPtr]$h,[string]$name,[int]$width,[bool]$resize=$true) {
  if($resize) {
    if(![WinRef]::SetWindowPos($h,[IntPtr](-1),0,0,$width,650,0x0040)){throw 'SetWindowPos failed'}
    [void][WinRef]::ShowWindow($h,5)
    [void][WinRef]::SetForegroundWindow($h)
  }
  Start-Sleep -Milliseconds 650
  if([WinRef]::GetForegroundWindow() -ne $h){throw 'No owned foreground desktop; no screenshot claim'}
  $r=New-Object WinRef+Rect
  $c=New-Object WinRef+Rect
  if(![WinRef]::GetWindowRect($h,[ref]$r) -or ![WinRef]::GetClientRect($h,[ref]$c)){throw 'Window geometry failed'}
  $w=$r.Right-$r.Left; $height=$r.Bottom-$r.Top
  $bmp=New-Object Drawing.Bitmap($w,$height)
  $g=[Drawing.Graphics]::FromImage($bmp)
  try {
    $g.CopyFromScreen($r.Left,$r.Top,0,0,$bmp.Size,[Drawing.CopyPixelOperation]::SourceCopy)
    $colors=New-Object 'System.Collections.Generic.HashSet[int]'
    for($y=30;$y -lt $height-20;$y+=7){for($x=8;$x -lt $w-8;$x+=7){[void]$colors.Add($bmp.GetPixel($x,$y).ToArgb())}}
    if($colors.Count -lt 12){throw "Blank/non-detailed screenshot ($($colors.Count) sampled colors)"}
    $path=Join-Path $Output "$name.png";$bmp.Save($path,[Drawing.Imaging.ImageFormat]::Png)
    return @{name=$name;width=$w;height=$height;client_width=$c.Right;client_height=$c.Bottom;dpi=[WinRef]::GetDpiForWindow($h);sha256=(Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant();sample_colors=$colors.Count}
  } finally {$g.Dispose();$bmp.Dispose()}
}
function Changed-Pixels($a,$b) {
  $imA=[Drawing.Bitmap]::FromFile((Join-Path $Output "$a.png"));$imB=[Drawing.Bitmap]::FromFile((Join-Path $Output "$b.png"))
  try {
    if($imA.Width -ne $imB.Width -or $imA.Height -ne $imB.Height){throw 'Mismatched image size'}
    $difference=0
    # Detail only; avoid the cursor, title bar and changed sidebar selection.
    for($y=52;$y -lt [Math]::Min($imA.Height,260);$y+=2){for($x=280;$x -lt [Math]::Min($imA.Width,650);$x+=2){if($imA.GetPixel($x,$y).ToArgb() -ne $imB.GetPixel($x,$y).ToArgb()){$difference++}}}
    return $difference
  } finally {$imA.Dispose();$imB.Dispose()}
}
$receipt=[ordered]@{scope='native reference lab and Exact3 form fixture only; posted native messages, no physical input or Wawona launch';os=(Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber);arch=$env:PROCESSOR_ARCHITECTURE;session=[System.Diagnostics.Process]::GetCurrentProcess().SessionId;captures=@();controls=@{};interactions=@{}}
foreach($variant in @('stock','exact')){
 $exe=if($variant -eq 'stock'){$Stock}else{$Exact}
 $p=$null
 try {
  if($variant -eq 'stock'){$p=Start-Process -FilePath $exe -PassThru}
  else {$p=Start-Process -FilePath $exe -ArgumentList ('"'+$Plan+'"') -PassThru}
  $class=if($variant -eq 'stock'){'ExactStockReference'}else{'ExactWindow'}
  $h=Wait-Value {if($p.HasExited){throw "Process exited $($p.ExitCode)"};$x=[WinRef]::Owned($p.Id,$class);if($x -ne [IntPtr]::Zero){$x}} "$variant window"
  $receipt.captures+=Capture $h "$variant-1024-initial" 1024
  $receipt.controls[$variant]=@([WinRef]::Children($h)|ForEach-Object{@{class=[WinRef]::Class($_);text=[WinRef]::Text($_)}})
  if($variant -eq 'stock'){
    $tree=Child-Class $h 'SysTreeView32'
    $root=[WinRef]::Send($tree,0x110A,[IntPtr]0,[IntPtr]0)
    $local=[WinRef]::Send($tree,0x110A,[IntPtr]4,$root)
    $remote=[WinRef]::Send($tree,0x110A,[IntPtr]1,$local)
    if($remote -eq [IntPtr]::Zero){throw 'Native TreeView remote item absent'}
    [void][WinRef]::Send($tree,0x110B,[IntPtr]9,$remote)
    [void](Wait-Value { @([WinRef]::Children($h)|Where-Object{[WinRef]::Text($_) -eq 'SSH'}).Count -eq 1 } 'stock remote detail')
  } else {
    $list=Child-Class $h 'SysListView32'
    if((Native-Count $list) -ne 2 -or (Native-Selected $list) -ne 0) {throw 'Native list did not mount selected local row'}
    if([WinRef]::Send($list,0x1002,[IntPtr]1,[IntPtr]0) -eq [IntPtr]::Zero) {throw 'Native small system icons were not installed'}
    UIA-Selected $list 'Local workspace' 'initial'
    if(@([WinRef]::Children($h)|Where-Object{ [WinRef]::Class($_) -eq 'Button' -and [WinRef]::Text($_) -like '*workspace'}).Count -ne 0) {throw 'Hidden duplicate native row buttons'}
    # Real native control click/focus then keyboard selection, no pointer marshaling.
    [void][WinRef]::Send($list,0x201,[IntPtr]1,[IntPtr](12 -bor (9 -shl 16)))
    [void][WinRef]::Send($list,0x202,[IntPtr]0,[IntPtr](12 -bor (9 -shl 16)))
    [void](Wait-Value { [WinRef]::Focused($list) } 'native list focus')
    [void][WinRef]::PostMessage($list,0x100,[IntPtr]40,[IntPtr]1)
    [void][WinRef]::PostMessage($list,0x101,[IntPtr]40,[IntPtr]1)
    [void](Wait-Value { (Native-Selected $list) -eq 1 } 'native arrow selection')
    UIA-Selected $list 'Remote workspace' 'remote'
  }
  $receipt.captures+=Capture $h "$variant-1024-remote" 1024
  $changed=Changed-Pixels "$variant-1024-initial" "$variant-1024-remote"
  if($changed -lt 25){throw "Remote selection did not repaint detail: $changed"}
  $button=Child-Class $h 'Button' 'Start'
  [void][WinRef]::Send($button,0xf5,[IntPtr]0,[IntPtr]0)
  $receipt.captures+=Capture $h "$variant-1024-action" 1024
  $action=Changed-Pixels "$variant-1024-remote" "$variant-1024-action"
  if($action -lt 10){throw "Start action did not repaint status: $action"}
  if($variant -eq 'stock'){
    [WinRef]::TextSet((Child-Class $h 'Edit'),'remote')
    # Native TreeView removes the nonmatching Local row.
    $root=[WinRef]::Send($tree,0x110A,[IntPtr]0,[IntPtr]0)
    $first=[WinRef]::Send($tree,0x110A,[IntPtr]4,$root)
    if($first -eq [IntPtr]::Zero -or [WinRef]::Send($tree,0x110A,[IntPtr]1,$first) -ne [IntPtr]::Zero){throw 'Stock filter did not retain exactly one row'}
  }else{
    $field=Child-Class $h 'ExactField' 'Search machines'
    # A posted control click routes focus through the actual host before text input.
    [void][WinRef]::Send($field,0x201,[IntPtr]1,[IntPtr](8 -bor (8 -shl 16)))
    [void][WinRef]::Send($field,0x202,[IntPtr]0,[IntPtr](8 -bor (8 -shl 16)))
    [void](Wait-Value { [WinRef]::Focused($field) } 'Exact field focus')
    foreach($ch in 'remote'.ToCharArray()) {[void][WinRef]::PostMessage($field,0x102,[IntPtr][int]$ch,[IntPtr]1)}
    [void](Wait-Value { (Native-Count $list) -eq 1 -and (Native-Selected $list) -eq 0 } 'Exact native filter retains selected remote')
    UIA-Selected $list 'Remote workspace' 'filtered'
  }
  $receipt.captures+=Capture $h "$variant-740-filtered" 740
  if($variant -eq 'exact') {
    # Hide selected remote, retain Contract selection, then restore same native list HWND.
    foreach($i in 1..6) { [void][WinRef]::PostMessage($field,0x102,[IntPtr]8,[IntPtr]1) }
    foreach($ch in 'local'.ToCharArray()) { [void][WinRef]::PostMessage($field,0x102,[IntPtr][int]$ch,[IntPtr]1) }
    [void](Wait-Value { (Native-Count $list) -eq 1 -and (Native-Selected $list) -eq -1 } 'hide selected remote without fallback selection')
    UIA-Selected $list '' 'hidden'
    foreach($i in 1..5) { [void][WinRef]::PostMessage($field,0x102,[IntPtr]8,[IntPtr]1) }
    [void](Wait-Value { (Native-Count $list) -eq 2 -and (Native-Selected $list) -eq 1 } 'restore remote after clearing filter')
    if((Child-Class $h 'SysListView32') -ne $list) {throw 'Native list HWND did not survive filtering'}
    UIA-Selected $list 'Remote workspace' 'restored'
    $receipt.native_navigation=@{stock_icons=$true; keyboard_arrow=$true; ui_automation_all_strict=(@($script:uiaChecks|Where-Object{!$_.strict}).Count -eq 0 -and $script:uiaChecks.Count -eq 5); selection_restored=$true; same_hwnd=$true}
  }
  $receipt.interactions[$variant]=@{selection_changed_pixels=$changed;action_changed_pixels=$action;filter='one matching item';close='pending'}
  [void][WinRef]::PostMessage($h,0x10,[IntPtr]0,[IntPtr]0)
  if(!$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw "Unclean $variant shutdown"}
  $receipt.interactions[$variant].close='exit0'
 }finally{if($p -and !$p.HasExited){Stop-Process -Id $p.Id -Force};$receipt.uia_checks=$script:uiaChecks;$receipt|ConvertTo-Json -Depth 8|Set-Content (Join-Path $Output 'receipt.json')}
}

foreach($size in @(1024,740)){
 $a=@($receipt.captures | Where-Object {$_.name -like "stock-$size-*"})
 $b=@($receipt.captures | Where-Object {$_.name -like "exact-$size-*"})
 if($a.Count -ne $b.Count -or !$a.Count){throw "Missing matched captures $size"}
 foreach($i in 0..($a.Count-1)){
  if($a[$i].dpi -ne $b[$i].dpi -or [Math]::Abs($a[$i].client_width-$b[$i].client_width) -gt 2 -or [Math]::Abs($a[$i].client_height-$b[$i].client_height) -gt 2){throw "Mismatched client geometry $size"}
 }
}
$receipt.matched_geometry=$true
$receipt.uia_checks=$script:uiaChecks
$receipt|ConvertTo-Json -Depth 8|Set-Content (Join-Path $Output 'receipt.json')
if($script:uiaChecks.Count -ne 5 -or @($script:uiaChecks|Where-Object{!$_.strict}).Count -ne 0) {
    throw 'One or more strict native COM name/selection/SelectionItem gates failed; see per-phase receipts'
}
