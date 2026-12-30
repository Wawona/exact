<#
.SYNOPSIS
  GBOT-020/GBOT-021/GBOT-022/GBOT-023 native Windows lab for typed provider views and
  native head titles in the general Exact Windows host (exact-windows,
  feature native-views).

.DESCRIPTION
  Runs only on a native Windows desktop session. Anywhere else it prints
  "RUNNER ABSENT" and exits 3; it never reports a pass it did not run.

  It never builds from an existing checkout or a reused directory. It makes a
  FRESH, UNIQUE export of the pinned commit with "git archive" into a new
  directory named with a GUID, re-hashes every exported file with
  "git hash-object" against the commit's tree (same paths, same blob ids, no
  extra files) and refuses to continue on any difference. Cargo output goes to
  a target directory inside that export, so no earlier build output is reused.

  Steps (each records an exit code in lab-summary.json):
    1. general host native-view tests, plain cfg (admission refusals, faults)
    2. the same with --cfg exact_native: engine staging through routes and
       mounted fields, binding refusals, and the win32 module, which mounts a
       real stock BUTTON child HWND in a host frame (parent ownership, BM_CLICK
       -> WM_COMMAND -> typed event, MSAA role/name, native focus on retire,
       resize, DPI notice, route replacement, foreign/missing/faulting
       children, window teardown)
       GBOT-021 adds, in the same win32 module: a click captured on a retired
       mount, a forged doorbell carrying a live child's handle, and a window
       of another thread (never a frame, never bound) reach no mount.
    3. GBOT-021 regressions, exact_native: native_views_clips (every clip and
       scroll port, rounded clips, opacity, later-painted covers, live route
       replacement) and mounted_fields in both cfgs (head titles presented,
       or refused exactly by the native scene)
    4. exact-windows-form native_views tests, both cfgs (old form behaviour)
    4b. GBOT-022 native head titles: native_head_titles in the plain cfg,
       --cfg exact_native (refused exactly) and --cfg exact_native
       --cfg exact_scene_admission (presented from the scene's document-title
       rows), plus mounted_fields, native_views and native_views_clips again
       with scene admission
    5. out-of-process UI Automation against the general host's own window with
       the stock fixture: type a label into the mounted "Button label" field,
       require the provider BUTTON's UIA Name to follow it; then real keyboard
       traversal both ways with UIA's focused element checked at each step:
       Tab from "Button label" enters the BUTTON (its raw parent is the
       ExactNativeViewFrame), Tab leaves it for "Pressed", Shift+Tab re-enters
       the BUTTON, Shift+Tab leaves it for "Button label" (no click, no trap);
       Invoke the BUTTON, require the mounted "Pressed" field's value to equal
       the label, then close the window with WindowPattern and require the
       host to exit 0.
    6. GBOT-023 generic provider package (D2): provider_package tests in all
       three cfgs; build exact-windows-app with EXACT_WINDOWS_APP set to the
       package fixture (its independently authored stock CHECKBOX provider
       compiled and linked in) under --cfg exact_native
       --cfg exact_scene_admission; run it with a mismatched plan artifact
       (one flipped byte) and require a refusal and no window; then run it and,
       by out-of-process UI Automation, require the window Name
       "Package Ready (0)", the provider CheckBox "Ready" inside an
       ExactNativeViewFrame, Toggle it (title "Package Ready (1)", state On),
       set the mounted "Name" field to "Go" (title "Package Go (1)", CheckBox
       Name "Go"), then close the window and require exit 0.

  Exit codes: 0 all steps passed; 1 a step failed; 2 export or tool error;
  3 RUNNER ABSENT (not native Windows).

.EXAMPLE
  .\host\windows\tests\native_views_lab.ps1 -FrameworkGit C:\src\exact -Commit <sha>
#>
param(
  [Parameter(Mandatory = $true)][string]$FrameworkGit,
  [Parameter(Mandatory = $true)][string]$Commit,
  [string]$WorkRoot = [System.IO.Path]::GetTempPath()
)
$ErrorActionPreference = 'Stop'

if (-not ($IsWindows -or $env:OS -eq 'Windows_NT') -or -not [Environment]::UserInteractive) {
  Write-Output 'RUNNER ABSENT: native Windows desktop session required; no pass is reported'
  exit 3
}

$summary = [ordered]@{ commit = $Commit; started = (Get-Date).ToString('o'); steps = [ordered]@{} }
$work = Join-Path $WorkRoot ("exact-gbot021-lab-" + [guid]::NewGuid().ToString('N'))
if (Test-Path $work) { Write-Output "refusing to reuse $work"; exit 2 }
New-Item -ItemType Directory -Path $work | Out-Null
$export = Join-Path $work 'export'
New-Item -ItemType Directory -Path $export | Out-Null
$summaryPath = Join-Path $work 'lab-summary.json'
function Save { $summary | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 $summaryPath }

# Fresh export of exactly the pinned commit, then verify every file's blob id.
$resolved = (git -C $FrameworkGit rev-parse "$Commit^{commit}").Trim()
if ($LASTEXITCODE -ne 0 -or $resolved -ne $Commit) { Write-Output "unknown commit $Commit"; exit 2 }
$tar = Join-Path $work 'export.tar'
git -C $FrameworkGit archive --format=tar -o $tar $Commit
if ($LASTEXITCODE -ne 0) { exit 2 }
tar -xf $tar -C $export
if ($LASTEXITCODE -ne 0) { exit 2 }
Remove-Item $tar
$expected = @{}
foreach ($line in (git -C $FrameworkGit ls-tree -r -z $Commit) -split "`0") {
  if (-not $line) { continue }
  $meta, $path = $line -split "`t", 2
  $mode, $type, $blob = $meta -split ' '
  if ($type -eq 'blob') { $expected[$path] = @($mode, $blob) }
}
$seen = 0
foreach ($file in Get-ChildItem -Path $export -Recurse -Force -File -Attributes !Directory) {
  $rel = $file.FullName.Substring($export.Length + 1).Replace('\', '/')
  if (-not $expected.ContainsKey($rel)) { Write-Output "extra file in export: $rel"; exit 2 }
  $mode, $blob = $expected[$rel]
  if ($mode -eq '120000') {
    $actual = ((Get-Item -Force $file.FullName).Target | git hash-object --stdin).Trim()
  } else {
    $actual = (git hash-object --no-filters -- $file.FullName).Trim()
  }
  if ($actual -ne $blob) { Write-Output "export differs at $rel"; exit 2 }
  $seen++
}
if ($seen -ne $expected.Count) { Write-Output "export has $seen of $($expected.Count) files"; exit 2 }
$summary.export = @{ path = $export; files = $seen; verified = $true }
Save

$env:CARGO_TARGET_DIR = Join-Path $work 'target'
$env:CARGO_INCREMENTAL = '0'
$failed = $false
function Step([string]$name, [string]$rustflags, [string[]]$cargo) {
  $env:RUSTFLAGS = $rustflags
  $log = Join-Path $work "$name.log"
  Push-Location $export
  try { & cargo @cargo *> $log; $code = $LASTEXITCODE } finally { Pop-Location }
  $passed = (Select-String -Path $log -Pattern '^test result: ok' | Measure-Object).Count
  $summary.steps[$name] = @{ exit = $code; rustflags = $rustflags; command = "cargo $($cargo -join ' ')"; ok_results = $passed }
  Save
  if ($code -ne 0) { $script:failed = $true }
  Write-Output "$name exit=$code"
}
$host_tests = @('test', '-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'native_views')
$form_tests = @('test', '-p', 'exact-windows-form', '--test', 'native_views')
Step 'host_views' '' $host_tests
Step 'host_views_native' '--cfg exact_native' $host_tests
Step 'host_views_clips_native' '--cfg exact_native' @('test', '-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'native_views_clips')
Step 'mounted_fields' '' @('test', '-p', 'exact-windows', '--features', 'fields', '--test', 'mounted_fields')
Step 'mounted_fields_native' '--cfg exact_native' @('test', '-p', 'exact-windows', '--features', 'fields,native-views', '--test', 'mounted_fields')
Step 'form_views' '' $form_tests
Step 'form_views_native' '--cfg exact_native' $form_tests
# GBOT-022: head titles lowered into the native scene's document-title rows.
$admission = '--cfg exact_native --cfg exact_scene_admission'
$title_tests = @('test', '-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'native_head_titles')
Step 'head_titles' '' $title_tests
Step 'head_titles_native' '--cfg exact_native' $title_tests
Step 'head_titles_native_admission' $admission $title_tests
Step 'mounted_fields_native_admission' $admission @('test', '-p', 'exact-windows', '--features', 'fields,native-views', '--test', 'mounted_fields')
Step 'host_views_native_admission' $admission $host_tests
Step 'host_views_clips_native_admission' $admission @('test', '-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'native_views_clips')

# Out-of-process UIA against the general host's real window.
$env:RUSTFLAGS = '--cfg exact_native'
Push-Location $export
$json = & cargo test --no-run --message-format=json @('-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'native_views') 2>$null
Pop-Location
$exe = ($json | ForEach-Object { try { $_ | ConvertFrom-Json } catch { $null } } |
  Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'native_views' -and $_.executable } |
  Select-Object -Last 1).executable
$uia = @{ exit = 1 }
if (-not $exe) {
  $uia.error = 'no test executable'
} else {
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  $A = [System.Windows.Automation.AutomationElement]
  $T = [System.Windows.Automation.TreeScope]
  $C = [System.Windows.Automation.ControlType]
  function Find($root, $type, $name) {
    $cond = New-Object System.Windows.Automation.AndCondition(
      (New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, $type)),
      (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name)))
    $root.FindFirst($T::Descendants, $cond)
  }
  function Until([scriptblock]$check) {
    for ($i = 0; $i -lt 100; $i++) { if (& $check) { return $true }; Start-Sleep -Milliseconds 100 }
    $false
  }
  $proc = Start-Process -FilePath $exe -ArgumentList @('--ignored', '--exact', 'win32::general_host_window_for_the_uia_lab', '--nocapture') -PassThru -WorkingDirectory $export
  try {
    $window = $null
    Until { $script:window = $A::RootElement.FindFirst($T::Children, (New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $proc.Id))); $null -ne $script:window } | Out-Null
    if (-not $window) { throw 'the general host window did not open' }
    $button = $null
    Until { $script:button = Find $window $C::Button 'Press'; $null -ne $script:button } | Out-Null
    if (-not $button) { throw 'no provider BUTTON named Press' }
    $uia.button_parent_class = [System.Windows.Automation.TreeWalker]::RawViewWalker.GetParent($button).Current.ClassName
    $label = Find $window $C::Edit 'Button label'
    $pressed = Find $window $C::Edit 'Pressed'
    if (-not $label -or -not $pressed) { throw 'mounted fields missing' }
    $label.SetFocus()
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait('^a')
    [System.Windows.Forms.SendKeys]::SendWait('Lab')
    if (-not (Until { $null -ne (Find $window $C::Button 'Lab') })) { throw 'BUTTON name did not follow the typed label' }
    $button = Find $window $C::Button 'Lab'
    # Keyboard traversal, both directions, by real keys; UIA reports the focus.
    function Focused { [System.Windows.Automation.AutomationElement]::FocusedElement }
    function Expect-Focus($type, $name, $what) {
      if (-not (Until { $f = Focused; $f -and $f.Current.ProcessId -eq $proc.Id -and $f.Current.ControlType -eq $type -and $f.Current.Name -eq $name })) {
        $f = Focused
        throw "${what}: focus is $($f.Current.ControlType.ProgrammaticName) '$($f.Current.Name)'"
      }
    }
    $label.SetFocus()
    Expect-Focus $C::Edit 'Button label' 'start'
    [System.Windows.Forms.SendKeys]::SendWait('{TAB}')
    Expect-Focus $C::Button 'Lab' 'Tab into the provider view'
    $uia.tab_in_parent_class = [System.Windows.Automation.TreeWalker]::RawViewWalker.GetParent((Focused)).Current.ClassName
    if ($uia.tab_in_parent_class -ne 'ExactNativeViewFrame') { throw "focused BUTTON is not in a provider frame: $($uia.tab_in_parent_class)" }
    [System.Windows.Forms.SendKeys]::SendWait('{TAB}')
    Expect-Focus $C::Edit 'Pressed' 'Tab out of the provider view'
    [System.Windows.Forms.SendKeys]::SendWait('+{TAB}')
    Expect-Focus $C::Button 'Lab' 'Shift+Tab into the provider view'
    [System.Windows.Forms.SendKeys]::SendWait('+{TAB}')
    Expect-Focus $C::Edit 'Button label' 'Shift+Tab out of the provider view'
    $uia.keyboard_traversal = 'both directions'
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $value = [System.Windows.Automation.ValuePattern]::Pattern
    if (-not (Until { $pressed.GetCurrentPattern($value).Current.Value -eq 'Lab' })) { throw 'the typed event did not reach the engine' }
    $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
    if (-not $proc.WaitForExit(20000)) { throw 'the host did not exit after close' }
    $uia.exit = $proc.ExitCode
  } catch {
    $uia.error = "$_"
    if (-not $proc.HasExited) { $proc.Kill() }
  }
}
$summary.steps['uia_general_host'] = $uia
if ($uia.exit -ne 0) { $failed = $true }

# GBOT-022: the native window title of the titles fixture, read by UIA.
$env:RUSTFLAGS = $admission
Push-Location $export
$json = & cargo test --no-run --message-format=json $title_tests[1..($title_tests.Count - 1)] 2>$null
Pop-Location
$exe = ($json | ForEach-Object { try { $_ | ConvertFrom-Json } catch { $null } } |
  Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'native_head_titles' -and $_.executable } |
  Select-Object -Last 1).executable
$titled = @{ exit = 1 }
if (-not $exe) {
  $titled.error = 'no test executable'
} else {
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  $A = [System.Windows.Automation.AutomationElement]
  $T = [System.Windows.Automation.TreeScope]
  $proc = Start-Process -FilePath $exe -ArgumentList @('--ignored', '--exact', 'titles_window_for_the_uia_lab', '--nocapture') -PassThru -WorkingDirectory $export
  try {
    $mine = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $proc.Id)
    $window = $null
    for ($i = 0; $i -lt 100 -and -not $window; $i++) { $window = $A::RootElement.FindFirst($T::Children, $mine); if (-not $window) { Start-Sleep -Milliseconds 100 } }
    if (-not $window) { throw 'the titled window did not open' }
    for ($i = 0; $i -lt 100 -and $window.Current.Name -ne 'Home'; $i++) { Start-Sleep -Milliseconds 100 }
    $titled.title = $window.Current.Name
    if ($titled.title -ne 'Home') { throw "window title is '$($titled.title)', not the home route's head title 'Home'" }
    $titled.windows = $A::RootElement.FindAll($T::Children, $mine).Count
    if ($titled.windows -ne 1) { throw "$($titled.windows) top-level windows" }
    $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
    if (-not $proc.WaitForExit(20000)) { throw 'the host did not exit after close' }
    $titled.exit = $proc.ExitCode
  } catch {
    $titled.error = "$_"
    if (-not $proc.HasExited) { $proc.Kill() }
  }
}
$summary.steps['uia_native_head_title'] = $titled
if ($titled.exit -ne 0) { $failed = $true }
# GBOT-023: the generic provider package, linked and run as a real app.
$package_tests = @('test', '-p', 'exact-windows', '--features', 'native-views,fields,directwrite,system-theme', '--test', 'provider_package')
Step 'provider_package' '' $package_tests
Step 'provider_package_native' '--cfg exact_native' $package_tests
Step 'provider_package_native_admission' $admission $package_tests
$env:EXACT_WINDOWS_APP = Join-Path $export 'host\windows\tests\fixtures\package'
Step 'provider_package_build' $admission @('build', '-p', 'exact-windows', '--bin', 'exact-windows-app', '--features', 'provider-package,directwrite,system-theme')
Remove-Item Env:EXACT_WINDOWS_APP
$app = Join-Path $env:CARGO_TARGET_DIR 'debug\exact-windows-app.exe'
$packaged = @{ exit = 1 }
if (-not (Test-Path $app)) {
  $packaged.error = 'no exact-windows-app executable'
} else {
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  $A = [System.Windows.Automation.AutomationElement]
  $T = [System.Windows.Automation.TreeScope]
  $C = [System.Windows.Automation.ControlType]
  function Wait-Until([scriptblock]$check) { for ($i = 0; $i -lt 100; $i++) { if (& $check) { return $true }; Start-Sleep -Milliseconds 100 }; return $false }
  try {
    # A mismatched plan artifact is refused before any window opens.
    $plan = Get-ChildItem -Recurse -Filter app.plan (Join-Path $env:CARGO_TARGET_DIR 'debug\build') | Sort-Object LastWriteTime | Select-Object -Last 1
    $bytes = [System.IO.File]::ReadAllBytes($plan.FullName)
    $bytes[$bytes.Length - 1] = $bytes[$bytes.Length - 1] -bxor 1
    $wrong = Join-Path $work 'mismatched.plan'
    [System.IO.File]::WriteAllBytes($wrong, $bytes)
    $out = Join-Path $work 'mismatched.log'
    $bad = Start-Process -FilePath $app -ArgumentList @('--plan', $wrong) -PassThru -RedirectStandardError $out -WorkingDirectory $export
    $badWindow = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $bad.Id)
    $sawWindow = $false
    while (-not $bad.HasExited) { if ($A::RootElement.FindFirst($T::Children, $badWindow)) { $sawWindow = $true }; Start-Sleep -Milliseconds 50 }
    $packaged.mismatched_exit = $bad.ExitCode
    $packaged.mismatched_error = (Get-Content -Raw $out)
    if ($bad.ExitCode -eq 0 -or $sawWindow -or $packaged.mismatched_error -notmatch 'generated for another plan artifact') { throw 'a mismatched plan artifact was not refused before a window' }

    $proc = Start-Process -FilePath $app -PassThru -WorkingDirectory $export
    $mine = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $proc.Id)
    Wait-Until { $script:window = $A::RootElement.FindFirst($T::Children, $mine); $null -ne $script:window } | Out-Null
    if (-not $window) { throw 'the packaged window did not open' }
    Wait-Until { $window.Current.Name -eq 'Package Ready (0)' } | Out-Null
    $packaged.title = $window.Current.Name
    if ($packaged.title -ne 'Package Ready (0)') { throw "window title is '$($packaged.title)'" }
    function Find($type, $name) {
      $cond = New-Object System.Windows.Automation.AndCondition(
        (New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, $type)),
        (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name)))
      $window.FindFirst($T::Descendants, $cond)
    }
    Wait-Until { $script:check = Find $C::CheckBox 'Ready'; $null -ne $script:check } | Out-Null
    if (-not $check) { throw 'no provider CheckBox named Ready' }
    $packaged.check_parent_class = [System.Windows.Automation.TreeWalker]::RawViewWalker.GetParent($check).Current.ClassName
    if ($packaged.check_parent_class -ne 'ExactNativeViewFrame') { throw "CheckBox parent is $($packaged.check_parent_class)" }
    $check.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    Wait-Until { $window.Current.Name -eq 'Package Ready (1)' } | Out-Null
    $packaged.toggled_title = $window.Current.Name
    $packaged.toggle_state = "$($check.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState)"
    if ($packaged.toggled_title -ne 'Package Ready (1)' -or $packaged.toggle_state -ne 'On') { throw "after Toggle: '$($packaged.toggled_title)' $($packaged.toggle_state)" }
    $field = Find $C::Edit 'Name'
    if (-not $field) { throw 'no mounted Name field' }
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('Go')
    Wait-Until { $window.Current.Name -eq 'Package Go (1)' } | Out-Null
    $packaged.renamed_title = $window.Current.Name
    Wait-Until { $null -ne (Find $C::CheckBox 'Go') } | Out-Null
    $packaged.renamed_check = [bool](Find $C::CheckBox 'Go')
    if ($packaged.renamed_title -ne 'Package Go (1)' -or -not $packaged.renamed_check) { throw "after rename: '$($packaged.renamed_title)' check=$($packaged.renamed_check)" }
    $packaged.windows = $A::RootElement.FindAll($T::Children, $mine).Count
    if ($packaged.windows -ne 1) { throw "$($packaged.windows) top-level windows" }
    $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
    if (-not $proc.WaitForExit(20000)) { throw 'the packaged app did not exit after close' }
    $packaged.exit = $proc.ExitCode
  } catch {
    $packaged.error = "$_"
    if ($proc -and -not $proc.HasExited) { $proc.Kill() }
  }
}
$summary.steps['uia_provider_package'] = $packaged
if ($packaged.exit -ne 0) { $failed = $true }
$summary.finished = (Get-Date).ToString('o')
$summary.native_windows_runtime = $true
Save
Write-Output "summary: $summaryPath"
if ($failed) { exit 1 }
exit 0
