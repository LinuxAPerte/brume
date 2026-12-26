# What is typed while Brume opens must never reach the page: the tests that share the keyboard state of a window, then the one that
# uses real keys, a single Brume at a time on each machine. Several machines share the words, and each one is refused if some of its
# own are missing. `former-…` plays the real keys on a former program: without a leak there, they would prove nothing.
param([ValidateSet('web-1', 'web-2', 'native', 'former-web', 'former-native')] $part)
. ./scripts/ci/common.ps1

Remove-Item target\debug\brume.exe, target\debug\deps\browser-*.exe -ErrorAction SilentlyContinue
if ($part -like 'former-*') {
    Step 'build of the former program' { cargo build --locked --bin brume --manifest-path former\Cargo.toml --target-dir target }
    if (!(Test-Path target\debug\brume.exe)) { Stop-Refused 'the former program is not built' }
    Move-Item target\debug\brume.exe former.exe
}
Step 'build of the tests' { cargo test --locked --bin brume --test browser --no-run }
$browser = Find-Program 'browser'
if (-not $browser) { Stop-Refused 'the tests are not built' }

Test-Machine
switch ($part) {
    'web-1' {
        Step 'the keyboard leaves an engine that waits' {
            cargo test --locked --bin brume handover -- --show-output 2>&1 | Tee-Object results\handover.txt | Select-Object -Last 14 | Out-Host
        }
        if ($global:LASTEXITCODE -ne 0) { Deny 'the keyboard does not leave an engine that waits' }
        Test-Typed 'web'
        Test-RealWords 'real-web-1' 'web' 252 0 3000
    }
    # The quick ones are typed as by a human hand, which waits for nothing either.
    'web-2' {
        Test-RealWords 'real-web-2' 'web' 252 0 3000
        Test-RealWords 'real-web-quick' 'web' 92 40 1200
    }
    'native' {
        Test-Typed 'native'
        Test-RealWords 'real-native' 'native' 172 0 2400
        Test-RealWords 'real-native-quick' 'native' 60 40 900
    }
    default {
        # Its leaks are what is looked for.
        $way = $part -replace 'former-'
        $leaks = (Test-RealKeys "former-$way" $way $(if ($way -eq 'web') { 252 } else { 92 }) 0 3000 "$root\former.exe").leaks
        $leaks += (Test-RealKeys "former-$way-quick" $way $(if ($way -eq 'web') { 48 } else { 32 }) 40 900 "$root\former.exe").leaks
        Write-Host "STEP the former program, ${way}, leaks $leaks times: $(if ($leaks) { 'this test sees the flaw' } else { 'THIS TEST DOES NOT PROVE THE CORRECTION' })"
    }
}
Show-Table
Show-Results
if ($refusals.Count) { Stop-Refused }
exit 0
