# Embedded in Klick.exe. Paths come from Windows or the parent process, never
# from interpolated PowerShell source. Only the per-user portable copy is ours.
$ErrorActionPreference = 'Stop'
$root = [Environment]::GetFolderPath('LocalApplicationData')
$dir = Join-Path $root 'Programs\Klick'
$exe = Join-Path $dir 'Klick.exe'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Klick'
$startLink = Join-Path $menu 'Klick.lnk'
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
$desktopLink = if ($desktop) { Join-Path $desktop 'Klick.lnk' }
$apps = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$key = "$apps\Klick"
$setupKey = "$apps\{B4E9A21F-6C3D-4B8E-9A12-7E5C4D2F8B01}_is1"
$user = [Microsoft.Win32.Registry]::CurrentUser
$machine = [Microsoft.Win32.Registry]::LocalMachine
$shell = New-Object -ComObject WScript.Shell

function Remove-EmptyFolder($path) {
    # Directory.Delete without recursion preserves user files.
    try { [IO.Directory]::Delete($path) } catch [IO.IOException] {}
}

function Install-Klick {
    $setupKeyWow = $setupKey -replace '^Software\\', 'Software\WOW6432Node\'
    foreach ($pair in @(
        @($user, $setupKey),
        @($user, $key),
        @($machine, $setupKey),
        @($machine, $setupKeyWow)
    )) {
        $existing = $pair[0].OpenSubKey($pair[1])
        if ($existing) {
            $existing.Close()
            throw 'Klick is already registered. Use Klick Setup to repair or upgrade it.'
        }
    }
    $links = @($startLink)
    if ($env:KLICK_DESKTOP -eq '1') {
        if (!$desktopLink) { throw 'Windows could not locate your desktop.' }
        $links += $desktopLink
    }
    foreach ($path in $links) {
        if ([IO.File]::Exists($path)) { throw "Shortcut already exists at $path." }
    }

    $created = @()
    $entry = $null
    $copied = $false
    $newDir = ![IO.Directory]::Exists($dir)
    $newMenu = ![IO.Directory]::Exists($menu)
    try {
        [IO.Directory]::CreateDirectory($dir) | Out-Null
        [IO.File]::Copy($env:KLICK_SOURCE, $exe, $false)
        $copied = $true
        [IO.Directory]::CreateDirectory($menu) | Out-Null
        foreach ($path in $links) {
            $shortcut = $shell.CreateShortcut($path)
            $shortcut.TargetPath = $exe
            $shortcut.WorkingDirectory = $dir
            $shortcut.IconLocation = "$exe,0"
            $shortcut.Save()
            $created += $path
        }
        $entry = $user.CreateSubKey($key)
        $entry.SetValue('DisplayName', 'Klick')
        $entry.SetValue('DisplayVersion', $env:KLICK_VERSION)
        $entry.SetValue('Publisher', 'efeartn')
        $entry.SetValue('InstallLocation', $dir)
        $entry.SetValue('DisplayIcon', "$exe,0")
        $entry.SetValue('UninstallString', ('"{0}" --uninstall' -f $exe))
        $entry.SetValue('EstimatedSize', [int][Math]::Ceiling((Get-Item -LiteralPath $exe).Length / 1KB))
        $entry.SetValue('NoModify', 1)
        $entry.SetValue('NoRepair', 1)
        $entry.Close()
    } catch {
        if ($entry) {
            $entry.Close()
            $user.DeleteSubKey($key, $false)
        }
        foreach ($path in $created) { [IO.File]::Delete($path) }
        if ($copied) { [IO.File]::Delete($exe) }
        if ($newMenu) { Remove-EmptyFolder $menu }
        if ($newDir) { Remove-EmptyFolder $dir }
        throw
    }
}

function Uninstall-Klick {
    $entry = $user.OpenSubKey($key)
    $setup = $user.OpenSubKey($setupKey)
    $target = (Get-Item -LiteralPath $exe).FullName
    if (!$entry -or $entry.GetValue('InstallLocation') -ne $dir -or
        (Get-Item -LiteralPath $env:KLICK_SOURCE).FullName -ne $target -or
        ($setup -and ([string]$setup.GetValue('InstallLocation')).TrimEnd('\') -eq $dir)) {
        throw 'Use the Klick entry in Windows Installed Apps to remove this copy.'
    }
    $entry.Close()
    $owned = foreach ($path in $startLink, $desktopLink) {
        if ($path -and [IO.File]::Exists($path) -and $shell.CreateShortcut($path).TargetPath -eq $target) {
            $path
        }
    }
    # A running instance locks the executable. Retry briefly so a freshly exiting
    # `--uninstall` parent process releases its handle cleanly before failing.
    $unlocked = $false
    for ($attempt = 0; $attempt -lt 5; $attempt++) {
        try {
            [IO.File]::Open($exe, 'Open', 'ReadWrite', 'None').Dispose()
            $unlocked = $true
            break
        } catch [IO.IOException] {
            if ($attempt -eq 4) { throw }
            Start-Sleep -Milliseconds 100
        }
    }
    if (!$unlocked) { throw 'Klick is still running.' }
    [IO.File]::Delete("$exe.klbak")
    foreach ($path in $owned) { [IO.File]::Delete($path) }
    [IO.File]::Delete($exe)
    $user.DeleteSubKey($key, $false)
    Remove-EmptyFolder $menu
    Remove-EmptyFolder $dir
}
