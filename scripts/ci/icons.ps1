# Pictures of the visible screen: the icon of Brume and of its installer in their windows and in the taskbar, with the light and
# the dark colours of Windows, in both interfaces. They prove nothing by themselves, somebody looks at them.
$program = "$root\target\package\release\brume.exe"
$setup = Get-ChildItem "$root\target\dist\brume-*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1

# The taskbar only reads these settings when it opens.
function Set-Colors($isLight) {
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    if (!(Test-Path $key)) { New-Item $key -Force | Out-Null }
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty $key $name ([int]$isLight) -Type DWord }
    Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
    Start-Sleep 4
    if (!(Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer; Start-Sleep 4 }
    (New-Object -ComObject Shell.Application).MinimizeAll()
}

# Starts a program without the rights of an administrator, waits for its window, and takes the picture.
function Show-Program($line, $process, $picture) {
    $before = @(Get-Process $process -ErrorAction SilentlyContinue | ForEach-Object Id)
    runas /trustlevel:0x20000 $line | Out-Null
    $new = { @(Get-Process $process -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $before }) }
    foreach ($second in 1..25) {
        Start-Sleep 1
        if (@(& $new | Where-Object MainWindowHandle).Count) { break }
    }
    Start-Sleep 6
    Save-Screen $picture
    $shown = @(& $new)
    Write-Host "STEP ${picture}: $($shown.Count) program, window '$(($shown | Where-Object MainWindowHandle | Select-Object -First 1).MainWindowTitle)'"
    $shown | ForEach-Object { taskkill /T /F /PID $_.Id | Out-Null }
}

foreach ($colors in 'light', 'dark') {
    try {
        Set-Colors ($colors -eq 'light')
        foreach ($way in 'web', 'native') {
            Show-Program "$program --$way --data-dir $root\results\temp\$colors-$way" 'brume' "icon-$colors-$way"
        }
        if ($setup) { Show-Program $setup.FullName $setup.BaseName "icon-$colors-installer" }
    }
    catch { Write-Host "STEP icons, ${colors}: $_" }
}
