# Appended to the embedded helper by the Windows test. Redirect every path
# and both registrations before calling the production functions.
$root = $env:KLICK_TEST_ROOT
if (!$root -or ![IO.Directory]::Exists($root)) { throw 'Missing test directory' }
$dir = Join-Path $root 'Programs\Klick'
$exe = Join-Path $dir 'Klick.exe'
$menu = Join-Path $root 'Start Menu\Klick'
$startLink = Join-Path $menu 'Klick.lnk'
$desktopLink = Join-Path $root 'Klick.lnk'
$key = 'Software\Klick-Test-' + [guid]::NewGuid()
$setupKey = "$key-Inno"
$env:KLICK_SOURCE = Join-Path $root 'portable.exe'
$env:KLICK_VERSION = '1.0.0'
$env:KLICK_DESKTOP = '1'
[IO.File]::WriteAllText($env:KLICK_SOURCE, 'portable')

try {
    # Force the second shortcut to fail after the first was saved.
    $env:KLICK_DESKTOP = '1'
    $desktopLink = Join-Path $root 'missing\Klick.lnk'
    $failed = $false
    try { Install-Klick } catch { $failed = $true }
    if (!$failed -or [IO.File]::Exists($exe) -or [IO.File]::Exists($startLink) -or $user.OpenSubKey($key)) {
        throw 'Failed install left a partial installation'
    }
    $desktopLink = Join-Path $root 'Klick.lnk'
    Install-Klick
    $entry = $user.OpenSubKey($key)
    if ($entry.GetValue('UninstallString') -ne ('"{0}" --uninstall' -f $exe)) { throw 'Wrong command' }
    $entry.Close()
    foreach ($path in $startLink, $desktopLink) {
        $actual = $shell.CreateShortcut($path).TargetPath
        if ($actual -ne (Get-Item -LiteralPath $exe).FullName) { throw "Wrong target for $path" }
    }
    $keep = Join-Path $dir 'keep.txt'
    [IO.File]::WriteAllText($keep, 'personal file')
    [IO.File]::WriteAllText("$exe.klbak", 'backup')
    $other = $shell.CreateShortcut($desktopLink)
    $other.TargetPath = $env:KLICK_SOURCE
    $other.Save()
    $source = $env:KLICK_SOURCE
    $env:KLICK_SOURCE = $exe
    $lock = [IO.File]::OpenRead($exe)
    try {
        $failed = $false
        try { Uninstall-Klick } catch { $failed = $true }
        if (!$failed -or !$user.OpenSubKey($key) -or ![IO.File]::Exists($startLink)) {
            throw 'Locked app lost its registration or shortcut'
        }
    } finally { $lock.Dispose() }
    Uninstall-Klick
    if ($user.OpenSubKey($key) -or [IO.File]::Exists($exe) -or [IO.File]::Exists("$exe.klbak") -or
        [IO.Directory]::Exists($menu)) { throw 'Uninstall left app files or registration' }
    foreach ($path in $source, $keep, $desktopLink) {
        if (![IO.File]::Exists($path)) { throw "Uninstall removed $path" }
    }
    $env:KLICK_SOURCE = $source
    $env:KLICK_DESKTOP = '0'
    Install-Klick
    if ($shell.CreateShortcut($desktopLink).TargetPath -ne (Get-Item -LiteralPath $source).FullName) {
        throw 'Desktop shortcut changed'
    }
    $env:KLICK_SOURCE = $exe
    Uninstall-Klick
} finally {
    $user.DeleteSubKey($key, $false)
}
