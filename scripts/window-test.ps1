# Purpose: prove the window of iClick without touching the screen of the person at the computer.
# Usage:   powershell -ExecutionPolicy Bypass -File scripts/window-test.ps1     (after cargo build --release)
# Hidden:  iClick runs on its own Windows desktop that is never shown. Clicks are messages posted to its window,
#          his mouse and keyboard stay his. APPDATA of the child is a fresh temp folder.
# Output:  ok/FAIL lines, pictures in .artifacts/. Exit 1 on a FAIL.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\release\iClick.exe'
if (-not (Test-Path $exe)) { Write-Output "FAIL no $exe - run cargo build --release first"; exit 1 }
$art = Join-Path $root '.artifacts'
New-Item -ItemType Directory -Force $art | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System; using System.Text; using System.Threading; using System.Diagnostics; using System.Drawing; using System.Runtime.InteropServices;
public class App { public IntPtr Process, Window; public int Pid; public double Ms; public int Width, Height; }
public static class Hidden {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public int cb; public string r; public string desktop; public string title; public int x,y,xs,ys,xc,yc,fill,flags; public short show, cb2; public IntPtr r2,i,o,e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p,t; public int pid,tid; }
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int L,T,R,B; }
  [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr CreateDesktopW(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
  [DllImport("user32.dll",SetLastError=true)] static extern bool SetThreadDesktop(IntPtr h);
  [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
  [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr d, EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessW(string a, StringBuilder c, IntPtr p, IntPtr t, bool i, uint f, IntPtr e, string d, ref SI s, out PI o);
  [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint c);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

  static IntPtr desk; static string name;

  public static void Open(string n) {
    name = n; desk = CreateDesktopW(n, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desk == IntPtr.Zero) throw new Exception("no desktop " + Marshal.GetLastWin32Error());
  }
  public static void Close() { CloseDesktop(desk); }

  // Messages do not cross desktops: each call runs on a new thread that moves to the hidden one first.
  static void On(Action job) {
    Exception error = null;
    var t = new Thread(() => {
      try {
        SetThreadDpiAwarenessContext((IntPtr)(-4));
        if (!SetThreadDesktop(desk)) throw new Exception("no thread desktop " + Marshal.GetLastWin32Error());
        job();
      } catch (Exception e) { error = e; }
    });
    t.Start(); t.Join();
    if (error != null) throw new Exception(error.Message);
  }

  public static App Start(string exe) {
    var app = new App();
    On(() => {
      var si = new SI(); si.cb = Marshal.SizeOf(typeof(SI)); si.desktop = name; PI pi;
      var clock = Stopwatch.StartNew();
      if (!CreateProcessW(exe, new StringBuilder("\"" + exe + "\""), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref si, out pi))
        throw new Exception("no process " + Marshal.GetLastWin32Error());
      CloseHandle(pi.t); app.Process = pi.p; app.Pid = pi.pid;
      EnumProc find = (h, l) => {
        int pid; GetWindowThreadProcessId(h, out pid);
        if (pid != app.Pid || !IsWindowVisible(h)) return true;
        var s = new StringBuilder(64); GetClassNameW(h, s, 64);
        if (s.ToString() != "iClickWindow") return true;
        app.Window = h; return false;
      };
      while (app.Window == IntPtr.Zero && clock.ElapsedMilliseconds < 10000 && WaitForSingleObject(app.Process, 0) != 0) {
        EnumDesktopWindows(desk, find, IntPtr.Zero);
        if (app.Window == IntPtr.Zero) Thread.Yield();
      }
      app.Ms = clock.Elapsed.TotalMilliseconds;
      if (app.Window != IntPtr.Zero) { RECT r; GetWindowRect(app.Window, out r); app.Width = r.R - r.L; app.Height = r.B - r.T; }
    });
    if (app.Window == IntPtr.Zero) { Kill(app); throw new Exception("window did not appear"); }
    return app;
  }

  public static int[] Size(App app) {
    var size = new int[3];
    On(() => { RECT r; GetWindowRect(app.Window, out r); size[0] = r.R - r.L; size[1] = r.B - r.T; size[2] = (int)GetDpiForWindow(app.Window); });
    return size;
  }

  static void Post(App app, uint msg, int w, int l) {
    if (!PostMessageW(app.Window, msg, (IntPtr)w, (IntPtr)l)) throw new Exception("post failed " + msg);
  }
  public static void Click(App app, int x, int y) {
    On(() => { int at = (y << 16) | (x & 0xFFFF); Post(app, 0x0201, 1, at); Thread.Sleep(40); Post(app, 0x0202, 0, at); });
  }
  public static void Send(App app, int msg, int w) { On(() => Post(app, (uint)msg, w, 0)); }

  public static string Shot(App app, string png) {
    string said = "";
    On(() => {
      RECT r; GetWindowRect(app.Window, out r);
      using (var b = new Bitmap(r.R - r.L, r.B - r.T)) {
        bool ok;
        using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); ok = PrintWindow(app.Window, dc, 2); g.ReleaseHdc(dc); }
        b.Save(png, System.Drawing.Imaging.ImageFormat.Png);
        var seen = new System.Collections.Generic.HashSet<int>();
        for (int y = 0; y < b.Height; y += 3) for (int x = 0; x < b.Width; x += 3) seen.Add(b.GetPixel(x, y).ToArgb());
        said = (ok ? "" : "PrintWindow refused, ") + b.Width + " x " + b.Height + ", " + seen.Count + " colours";
      }
    });
    return said;
  }

  // Exit code, or -1 when the process did not end by itself in 15 s. ms: how long the end took.
  public static int Quit(App app, out double ms) {
    var clock = Stopwatch.StartNew();
    Send(app, 0x0010, 0);
    bool ended = WaitForSingleObject(app.Process, 15000) == 0;
    ms = clock.Elapsed.TotalMilliseconds;
    uint code = 0;
    if (ended) { GetExitCodeProcess(app.Process, out code); CloseHandle(app.Process); app.Process = IntPtr.Zero; }
    else Kill(app);
    return ended ? (int)code : -1;
  }
  public static void Kill(App app) {
    if (app.Process == IntPtr.Zero) return;
    if (WaitForSingleObject(app.Process, 0) != 0) { TerminateProcess(app.Process, 1); WaitForSingleObject(app.Process, 2000); }
    CloseHandle(app.Process); app.Process = IntPtr.Zero;
  }
}
"@

$script:failed = 0
$script:apps = @()
function Check($ok, $text) {
  if ($ok) { Write-Output "ok   $text" } else { Write-Output "FAIL $text"; $script:failed++ }
}
function Start-Clicker {
  $a = [Hidden]::Start($exe)
  $script:apps += $a
  $a
}
function Stop-Clicker($a) {
  $ms = 0.0
  $code = [Hidden]::Quit($a, [ref]$ms)
  New-Object psobject -Property @{ Code = $code; Ms = $ms }
}
function End-Check($q) {
  Check ($q.Code -eq 0 -and $q.Ms -lt 1000) ("close: exit code {0} after {1:N0} ms, wanted 0 under 1000 ms" -f $q.Code, $q.Ms)
}
function Size-Check($a, $points, $what) {
  $s = [Hidden]::Size($a)
  $scale = $s[2] / 96.0
  $w = [int][Math]::Round(240 * $scale, [MidpointRounding]::AwayFromZero)
  $h = [int][Math]::Round($points * $scale, [MidpointRounding]::AwayFromZero)
  Check ($s[0] -eq $w -and $s[1] -eq $h) "$what $($s[0]) x $($s[1]) px, wanted $w x $h (240 x $points at scale $scale)"
}
# Point of the layout to a message at that place. y below 0 counts from the lower edge.
function Click-At($a, [double]$x, [double]$y) {
  $s = [Hidden]::Size($a)
  $scale = $s[2] / 96.0
  $py = [int]($y * $scale)
  if ($y -lt 0) { $py = [int]($s[1] + $y * $scale) }
  [Hidden]::Click($a, [int]($x * $scale), $py)
  Start-Sleep -Milliseconds 100
}
function Read-Settings($dir) {
  $map = @{}
  $file = Join-Path $dir 'iClick\settings.txt'
  if (Test-Path $file) { foreach ($line in Get-Content $file) { $p = $line.Split('='); if ($p.Count -eq 2) { $map[$p[0]] = $p[1] } } }
  $map
}
function File-Check($dir, $want) {
  $got = Read-Settings $dir
  $seen = @(); $ok = $true
  foreach ($k in ($want.Keys | Sort-Object)) { $seen += "$k=$($got[$k])"; if ("$($got[$k])" -ne "$($want[$k])") { $ok = $false } }
  Check $ok "settings file: $($seen -join ' ')"
}
function New-Home {
  $d = Join-Path ([IO.Path]::GetTempPath()) ('iclick-test-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Force $d | Out-Null
  $d
}

$oldAppData = $env:APPDATA
$homes = @()
[Hidden]::Open("iclick-qa-$PID")
try {
  # 1. Start time and a clean end
  $homes += New-Home; $env:APPDATA = $homes[-1]
  $times = @(); $ends = @(); $codes = @()
  for ($i = 0; $i -lt 10; $i++) {
    $a = Start-Clicker
    $times += $a.Ms
    Start-Sleep -Milliseconds 200
    $q = Stop-Clicker $a
    $ends += $q.Ms; $codes += $q.Code
  }
  $sorted = @($times | Sort-Object)
  Check ($times.Count -eq 10) ("start to visible window, 10 starts: median {0:N0} ms, max {1:N0} ms" -f (($sorted[4] + $sorted[5]) / 2), $sorted[9])
  $bad = @($codes | Where-Object { $_ -ne 0 }).Count
  $slow = ($ends | Measure-Object -Maximum).Maximum
  Check ($bad -eq 0 -and $slow -lt 1000) ("WM_CLOSE: exit codes {0}, slowest end {1:N0} ms" -f ($codes -join ','), $slow)

  # 2. Closed window, open it, switch three rows
  $homes += New-Home; $data = $homes[-1]; $env:APPDATA = $data
  $a = Start-Clicker
  Start-Sleep -Milliseconds 400
  Size-Check $a 148 'closed window'
  Write-Output ("     picture closed: " + [Hidden]::Shot($a, (Join-Path $art 'window-closed.png')))
  Click-At $a 120 -12
  Start-Sleep -Milliseconds 600
  Size-Check $a 360 'after the handle'
  Click-At $a 120 211
  Click-At $a 120 245
  Click-At $a 120 279
  Start-Sleep -Milliseconds 300
  $q = Stop-Clicker $a
  End-Check $q
  File-Check $data @{ open = 1; auto = 1; on_top = 0; right = 1; min = 8; max = 12 }

  # 3. Start again, idle, type a number
  $a = Start-Clicker
  $s = [Hidden]::Size($a)
  $full = [int][Math]::Round(360 * $s[2] / 96.0, [MidpointRounding]::AwayFromZero)
  Check ($a.Height -eq $full) "height at the first moment $($a.Height) px, wanted $full"
  Start-Sleep -Milliseconds 1500
  Write-Output ("     picture open: " + [Hidden]::Shot($a, (Join-Path $art 'window-open.png')))
  Start-Sleep -Milliseconds 500
  $p = [Diagnostics.Process]::GetProcessById($a.Pid)
  $before = $p.TotalProcessorTime
  Start-Sleep -Seconds 5
  $p.Refresh()
  $used = ($p.TotalProcessorTime - $before).TotalMilliseconds
  # Windows counts CPU time in steps of 15.6 ms. One step can be the end of the start.
  Check ($used -le 16) ("idle 5 s: CPU time {0:N3} ms" -f $used)
  Write-Output ("     private memory {0:N1} MB, exe {1:N0} bytes ({2:N2} MB)" -f ($p.PrivateMemorySize64 / 1MB), (Get-Item $exe).Length, ((Get-Item $exe).Length / 1MB))
  $p.Dispose()
  Click-At $a 152 145
  [Hidden]::Send($a, 0x0102, [int][char]'9')
  [Hidden]::Send($a, 0x0100, 0x0D)
  Start-Sleep -Milliseconds 300
  $q = Stop-Clicker $a
  End-Check $q
  File-Check $data @{ min = 9; max = 12 }
}
catch { Check $false "stopped: $($_.Exception.Message)" }
finally {
  foreach ($a in $script:apps) { [Hidden]::Kill($a) }
  [Hidden]::Close()
  $env:APPDATA = $oldAppData
  foreach ($d in $homes) { Remove-Item -Recurse -Force $d -ErrorAction SilentlyContinue }
}
if ($script:failed) { Write-Output "$($script:failed) FAIL"; exit 1 }
Write-Output 'all ok'
