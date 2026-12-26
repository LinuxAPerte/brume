# What the Windows machines of GitHub do, each one its part.
#   series     the whole series, to its end, and no measure at the same time
#   drawn      the tests inside the programs, the bars drawn in Rust by families, then the pictures of the presentation
#   installer  the file to give, once nothing was refused on the other machines
# What fails is played again alone, with its own words, but the first answer stays the one that counts.
param([ValidateSet('series', 'drawn', 'installer')] $part)
$whole = [Diagnostics.Stopwatch]::StartNew()
. ./scripts/ci/common.ps1
# Seconds left before the limit of the machine, with some room for the results.
function Get-Left { [int](80 * 60 - $whole.Elapsed.TotalSeconds) }
function Show-Failures($name) {
    Select-String -Path "results\$name.txt" -Pattern '\.\.\. FAILED$', '^test result', 'panicked at', '^error' | ForEach-Object { Write-Host "STEP ${name}: $($_.Line)" }
}
function Get-Failed($name) {
    @(Select-String -Path "results\$name.txt" -Pattern '^test (\S+) .*FAILED$' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Where-Object { $_ -notin $known })
}
Remove-Item target\debug\brume.exe, target\debug\deps\browser-*.exe -ErrorAction SilentlyContinue
Step 'build of the tests' { cargo test --locked --workspace --no-run }
$browser = Find-Program 'browser'
if (-not $browser) { Stop-Refused 'the tests are not built' }

if ($part -eq 'series') {
    Step 'the answers of VirusTotal' { Repeat-Tests 'virustotal' '' 'virustotal::each_answer_has_its_words' 3 420 }
    Select-String -Path 'results\virustotal-*.txt' -Pattern '^test result', 'a page failed', 'requests that failed' | ForEach-Object { Write-Host "STEP virustotal: $($_.Line)" }
    Show-Results 'virustotal*'
    Test-Output 'virustotal' (1..4 | ForEach-Object { "results\virustotal-$_.txt" })

    Step 'the whole series' { As-User "set BRUME_FALSE_DEVICES=1&& `"$browser`"" 'series' 1800 }
    $isWhole = $global:LASTEXITCODE -ne -99
    Write-Host "STEP the series went to its end: $isWhole"
    Show-Failures 'series'
    Show-Results 'series*'
    if (!$isWhole) { Stop-Tests }
    Test-Output 'the series' 'results\series.txt'

    $failed = Get-Failed 'series'
    if ($failed.Count) {
        Step "the $($failed.Count) that failed, alone" {
            As-User "set BRUME_FALSE_DEVICES=1&& `"$browser`" --exact --test-threads=1 --show-output $($failed -join ' ')" 'again' 240
        }
        if ($global:LASTEXITCODE -eq -99) { Stop-Tests }
        Show-Failures 'again'
        Show-Results 'again*'
    }
}
elseif ($part -eq 'drawn') {
    Step 'tests inside the programs, and the installer' {
        cargo test --locked --workspace --bins --lib --test setup -- --include-ignored --skip measures::measures 2>&1 | Tee-Object results\inside.txt | Select-Object -Last 5 | Out-Host
    }
    if ($global:LASTEXITCODE -ne 0) { Deny 'the tests inside the programs, or the ones of the installer' }
    Show-Failures 'inside'
    Show-Results 'inside*'

    $families = 'permissions::', 'downloads::', 'harmful_files::', 'fullscreen::', 'vault::a_form_is_filled_from_the_drawn_panel', 'popups::',
        'tabs::', 'keyboard::', 'dialogs::', 'menu::', 'sealed::', 'sign_in::', 'navigation::', 'links::', 'names::'
    $seconds = [Math]::Min(1200, (Get-Left) - 300)
    Step 'the bars drawn in Rust, by families' {
        As-User "set BRUME_FALSE_DEVICES=1&& set BRUME_OPTIONS=--native&& `"$browser`" $($families -join ' ')" 'drawn' $seconds
    }
    Write-Host "STEP the bars drawn in Rust went to their end: $($global:LASTEXITCODE -ne -99)"
    if ($global:LASTEXITCODE -eq -99) { Stop-Tests }
    Test-Output 'the bars drawn in Rust' 'results\drawn.txt'
    Show-Failures 'drawn'
    Show-Results 'drawn*'
    $failed = Get-Failed 'drawn'
    $seconds = [Math]::Min(180, (Get-Left) - 30)
    if ($failed.Count -and $seconds -gt 30) {
        Step "the $($failed.Count) that failed on the bars drawn in Rust, alone" {
            As-User "set BRUME_FALSE_DEVICES=1&& set BRUME_OPTIONS=--native&& `"$browser`" --exact --test-threads=1 --show-output $($failed -join ' ')" 'drawn-again' $seconds
        }
        Show-Failures 'drawn-again'
    }

    # Last, once nothing is proved any more: real pictures for the page that presents the project.
    $seconds = [Math]::Min(240, (Get-Left) - 20)
    if ($seconds -gt 60) {
        Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`r`n127.0.0.1 boutique.example facture.example pisteur.example"
        # A service of this machine keeps the port 80. Without it, the addresses of the pictures show another port.
        net stop http /y 2>&1 | Out-Host
        foreach ($try in 1, 2) {
            Step 'the pictures of the presentation' {
                As-User "set BRUME_PICTURES=$root\results\pictures&& `"$browser`" --exact --ignored --show-output portraits::the_program_as_it_is" "portraits-$try" $seconds
            }
            if ($global:LASTEXITCODE -eq 0) { break }
            Stop-Tests
        }
        Show-Results 'portraits*'
        Add-Type -AssemblyName System.Drawing
        foreach ($file in Get-ChildItem results\pictures -Filter *.bmp -ErrorAction SilentlyContinue) {
            $picture = [Drawing.Bitmap]::new($file.FullName)
            $picture.Save("$root\results\$($file.BaseName).png", [Drawing.Imaging.ImageFormat]::Png)
            $picture.Dispose()
        }
        Show-Results '*.png'
    }
}
else {
    Test-Machine
    Step 'the installer' {
        try { ./scripts/package.ps1 2>&1 | Tee-Object results\package.txt | Select-Object -Last 12 | Out-Host }
        catch { Write-Host "STEP the installer: $_"; $global:LASTEXITCODE = 1 }
    }
    if ($global:LASTEXITCODE -ne 0) { Show-Results; Stop-Refused 'the installer was not made' }
    # The program that people get is not built as the one of the tests.
    foreach ($way in 'web', 'native') { Test-RealWords "real-given-$way" $way 40 0 500 "$root\target\package\release\brume.exe" }
    Show-Table
    # The first commands of README.md.
    Step 'the commands of the page' {
        Push-Location target\dist
        Get-FileHash brume-0.4.0-setup.exe | Format-List | Out-Host
        Get-ChildItem | Select-Object Length, Name | Out-Host
        Pop-Location
    }
    if ($env:GITHUB_REF_NAME -notlike 'ci/installer*') { Step 'the icons' { ./scripts/ci/icons.ps1 } }
    Show-Results 'icon*'
}
Get-ChildItem results\*.dmp -ErrorAction SilentlyContinue | Remove-Item
Show-Results
Write-Host "STEP all: $([int]$whole.Elapsed.TotalSeconds) s"
if ($refusals.Count) { Stop-Refused }
exit 0
