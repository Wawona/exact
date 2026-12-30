param([Parameter(Mandatory=$true)][string]$Executable,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class StockUia {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,IntPtr l,uint flags,uint timeout,out IntPtr result);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 public static long Send(IntPtr h,uint m,long w,long l){IntPtr r;if(SendMessageTimeout(h,m,(IntPtr)w,(IntPtr)l,2,3000,out r)==IntPtr.Zero)throw new Exception("native message timeout");return r.ToInt64();}
 public static bool Owned(IntPtr h,uint id){uint pid;GetWindowThreadProcessId(h,out pid);return pid==id;}
}
'@
New-Item -ItemType Directory -Force $Output | Out-Null
$Output=(Resolve-Path $Output).Path
$exe=(Resolve-Path $Executable).Path
$receipts=@()
foreach($mode in @('report-no-header','report-header','list')) {
 $p=Start-Process $exe -ArgumentList "--serve $mode" -PassThru
 try {
  $until=(Get-Date).AddSeconds(15);$h=[IntPtr]::Zero
  do {
    if($p.HasExited){throw "stock exited $($p.ExitCode)"}
    $root=[StockUia]::FindWindow('StockListUiaProbe','Stock native ListView UIA probe')
    if($root -ne [IntPtr]::Zero -and [StockUia]::Owned($root,$p.Id)){
      $h=[StockUia]::FindWindowEx($root,[IntPtr]::Zero,'SysListView32','Machine navigation')
    }
    if($h -eq [IntPtr]::Zero){Start-Sleep -Milliseconds 100}
  }while($h -eq [IntPtr]::Zero -and (Get-Date) -lt $until)
  if($h -eq [IntPtr]::Zero){throw 'native stock list not found'}
  if([StockUia]::Send($h,0x1004,0,0) -ne 2 -or [StockUia]::Send($h,0x100c,-1,2) -ne 0){throw 'stock list state invalid'}
  $native=&$exe '--inspect' ($h.ToInt64().ToString()) 2>&1
  $code=$LASTEXITCODE
  $native | Set-Content (Join-Path $Output "$mode-native.txt")
  if($code -ne 0){throw "native COM inspection failed: $code"}
  $managed=@()
  $managedError=$null
  try {
  $element=[System.Windows.Automation.AutomationElement]::FromHandle($h)
  foreach($node in $element.FindAll([System.Windows.Automation.TreeScope]::Subtree,[System.Windows.Automation.Condition]::TrueCondition)){
    $patterns=@($node.GetSupportedPatterns() | ForEach-Object {$_.ProgrammaticName})
    $current=$null
    $names=@()
    if($node.TryGetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern,[ref]$current)){
      $names=@($current.GetCurrentSelection() | ForEach-Object {$_.Current.Name})
    }
    $managed+=@{name=$node.Current.Name;class=$node.Current.ClassName;type=$node.Current.ControlType.ProgrammaticName;patterns=$patterns;selection=$names}
  }
  }catch{$managedError=$_.Exception.Message}
  @{nodes=$managed;error=$managedError} | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $Output "$mode-managed.json")
  $receipts+=@{mode=$mode;native_count=2;native_selected=0;native_com_exit=$code;managed_nodes=$managed.Count;managed_error=$managedError;standard_native=@($native | Where-Object {$_ -match 'SelectionPattern supported'}).Count;standard_managed=@($managed | Where-Object {$_.patterns -contains 'SelectionPatternIdentifiers.Pattern'}).Count}
  [void][StockUia]::PostMessage($root,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
  if(!$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw 'stock probe did not close'}
 }finally{if(!$p.HasExited){Stop-Process -Id $p.Id -Force}}
}
@{scope='stock Win32 controls only, native COM and managed UIA provider comparison';os=(Get-CimInstance Win32_OperatingSystem|Select Caption,Version,BuildNumber);results=$receipts}|ConvertTo-Json -Depth 8 | Set-Content (Join-Path $Output 'receipt.json')
