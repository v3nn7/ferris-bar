Add-Type @"
using System;
using System.Runtime.InteropServices;
public class TbRestore {
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern IntPtr FindWindow(string cls, string name);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
}
"@
$tb = [TbRestore]::FindWindow("Shell_TrayWnd", $null)
if ($tb -ne [IntPtr]::Zero) {
    [TbRestore]::ShowWindow($tb, 5) | Out-Null
    Write-Host "Windows taskbar restored."
}
Stop-Process -Name FerrisBar -Force -ErrorAction SilentlyContinue
