# Tools for the scripts of the Windows machines of GitHub.
$ErrorActionPreference = 'Continue'
$root = (Get-Location).Path
New-Item results -ItemType Directory -Force | Out-Null

# Runs a part, and writes its length and its end in one line that is easy to find. The work sees the variables of this
# function before those of the script: their names must never be used elsewhere.
function Step($stepTitle, $stepWork) {
    Write-Host "##[group]$stepTitle"
    $stepClock = [Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    & $stepWork | Out-Host
    Write-Host '##[endgroup]'
    Write-Host ('STEP {0}: {1:n0} s, exit {2}' -f $stepTitle, $stepClock.Elapsed.TotalSeconds, $global:LASTEXITCODE)
}

# The newest program whose name starts like this: the folders of cargo change with its version.
function Find-Program($start) {
    Get-ChildItem target\debug -Recurse -Filter "$start-*.exe" | Sort-Object LastWriteTime |
        Select-Object -Last 1 -ExpandProperty FullName
}

# Writes the files of the results in the log: they can then be read without downloading anything. A part that is over can
# show its own at once, as the machine stops everything after 30 minutes: each file is written once.
$shownFiles = [Collections.Generic.HashSet[string]]::new()
function Show-Results($names = '*') {
    foreach ($file in Get-ChildItem results -File -Filter $names | Where-Object { $_.Length -lt 4000000 -and $shownFiles.Add($_.Name) }) {
        Write-Host "FILE-BEGIN $($file.Name)"
        Write-Host ([Convert]::ToBase64String([IO.File]::ReadAllBytes($file.FullName), 'InsertLineBreaks'))
        Write-Host 'FILE-END'
    }
}

# The pictures of `final` are small enough for the log once they are PNG. Without the format, a file keeps the one that it was read from,
# whatever its name is.
function Show-Pictures {
    Add-Type -AssemblyName System.Drawing
    foreach ($file in Get-ChildItem results -Filter 'final-*.bmp') {
        $picture = [Drawing.Bitmap]::new($file.FullName)
        $picture.Save([IO.Path]::ChangeExtension($file.FullName, 'png'), [Drawing.Imaging.ImageFormat]::Png)
        $picture.Dispose()
        Remove-Item $file.FullName
    }
}

# Picture of the visible screen.
function Save-Screen($name) {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object Drawing.Bitmap $size.Width, $size.Height
    $paper = [Drawing.Graphics]::FromImage($picture)
    $paper.CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save("$root\results\$name.png")
}

# These tools change the settings of the machine and stop programs: only for the machines of GitHub.
if (-not $env:GITHUB_ACTIONS) { Write-Host 'scripts/ci is only for the machines of GitHub.'; exit 1 }

# Stops what a trial left behind when its time was over: only what it said that it started, by its number.
function Stop-Started($name) {
    foreach ($line in Select-String -Path "results\$name.txt" -Pattern '^STARTED (\d+)' -ErrorAction SilentlyContinue) {
        $number = [int]$line.Matches[0].Groups[1].Value
        $left = Get-Process -Id $number -ErrorAction SilentlyContinue
        # Windows gives the number of a program that ended to another one.
        if ($left -and $left.ProcessName -in 'brume', 'final', 'python') { taskkill /T /F /PID $number | Out-Null }
    }
}

# Runs command lines at the same time without the rights of an administrator, and waits for all of them: `$commands` gives a line
# for each name. Their output goes to results\<name>.txt. The engine refuses a window that an administrator puts on a hidden
# desktop, so the tests of the browser and the measures only work this way. Gives the worst exit code.
function As-Users($commands, $seconds) {
    foreach ($name in $commands.Keys) {
        $output = "results\$name.txt"
        Remove-Item $output -ErrorAction SilentlyContinue
        # The redirection comes first: "0>>" would be read as the number of a file.
        Set-Content "$name.cmd" "@cd /d $root`r`n@$($commands[$name]) > $output 2>&1`r`n@>>$output echo END-OF-WORK %errorlevel%"
        runas /trustlevel:0x20000 "cmd /c $root\$name.cmd" | Out-Null
    }
    $ends = @{}
    foreach ($second in 1..$seconds) {
        Start-Sleep 1
        foreach ($name in @($commands.Keys | Where-Object { !$ends.ContainsKey($_) -and (Test-Path "results\$_.txt") })) {
            $end = Select-String -Path "results\$name.txt" -Pattern '^END-OF-WORK (-?\d+)'
            if ($end) { $ends[$name] = [int]$end.Matches[0].Groups[1].Value }
        }
        if ($ends.Count -eq $commands.Count) {
            $bad = @($ends.Values | Where-Object { $_ -ne 0 })
            $global:LASTEXITCODE = if ($bad.Count) { $bad[0] } else { 0 }
            return
        }
    }
    $late = $commands.Keys | Where-Object { !$ends.ContainsKey($_) }
    Write-Host "$($late -join ', '): not over after $seconds seconds"
    $global:LASTEXITCODE = -99
}
function As-User($command, $name, $seconds) { As-Users @{ $name = $command } $seconds }

# What is made later in these folders follows the same rule.
icacls $root /grant 'Users:(OI)(CI)F' /T /Q | Out-Null

# A screen and settings like those of a real computer. These machines have a screen of 1024x768, and no animations.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Machine {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Mode {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string device;
        public ushort version, driver, size, extra; public uint fields; public int x, y; public uint orientation, output;
        public short color, duplex, resolution, option, collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form;
        public ushort pixels; public uint bits, width, height, flags, frequency;
        public uint a, b, c, d, e, f, g, h;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int index, ref Mode mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref Mode mode, uint flags);
    [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint action, uint number, IntPtr value, uint flags);
    public static string Screen(uint width, uint height) {
        var mode = new Mode(); mode.size = (ushort)Marshal.SizeOf(typeof(Mode));
        for (int index = 0; EnumDisplaySettingsW(null, index, ref mode); index++)
            if (mode.width == width && mode.height == height && mode.bits == 32) return "answer " + ChangeDisplaySettingsW(ref mode, 1);
        return "no such size";
    }
    // SPI_SETCLIENTAREAANIMATION, kept for the next programs.
    public static bool Animations() { return SystemParametersInfoW(0x1043, 0, new IntPtr(1), 3); }
}
'@
Write-Host "screen: $([Machine]::Screen(1920, 1080)); animations: $([Machine]::Animations())"
# The temporary folder of these machines has a short name (RUNNER~1), and shortcuts give the long one back.
$env:TEMP = $env:TMP = (New-Item "$root\results\temp" -ItemType Directory -Force).FullName

# What makes the whole work red: nothing is made for people after it.
$refusals = [Collections.Generic.List[string]]::new()
function Deny($why) { $refusals.Add($why); Write-Host "STEP REFUSED: $why" }
function Stop-Refused($why) {
    if ($why) { Deny $why }
    Write-Host "STEP the end is not played, and no file is made: $($refusals -join '; ')"
    exit 1
}

# No graphics card on these machines: these four always fail there.
$known = 'graphics::a_film_without_sound_goes_on_with_another_graphics_process', 'graphics::the_graphics_process_is_renewed_behind_a_picture',
    'graphics::the_graphics_process_is_renewed_soon_after_the_pages_have_left', 'graphics::the_veil_takes_the_picture_away'

# The lines that say that the page heard something. The key Ctrl alone is not what was typed: it comes before the shortcut.
function Get-Told($lines) { @($lines) -match '^LETTERS ' | Where-Object { ($_ -replace '"/heard\?Control"(, )?') -notmatch 'has heard \[\]' } }

# The tests of a file that failed: their name, and whether letters were lost without anything else. The page then heard nothing:
# it is a defect, counted apart, and written in the limits of README.md.
function Read-Failures($file) {
    $blocks = [Collections.Generic.List[object]]::new()
    $isInside = $false
    foreach ($line in Get-Content $file) {
        if ($line -eq 'failures:') { $isInside = $true }
        elseif ($line -match '^test result') { $isInside = $false }
        elseif ($isInside -and $line -match '^---- (\S+) stdout ----$') {
            $blocks.Add(@{ name = $Matches[1]; lines = [Collections.Generic.List[string]]::new() })
        }
        elseif ($isInside -and $blocks.Count) { $blocks[-1].lines.Add($line) }
    }
    foreach ($block in $blocks) {
        $causes = @($block.lines -match '^(a leak|nobody listened|no window for a key|lost letters)\b')
        $isLost = @($block.lines -match ' panicked at ').Count -eq 1 -and $causes.Count -and !@($causes -notmatch '^lost letters: ').Count -and
            !@(Get-Told $block.lines).Count
        [pscustomobject]@{ name = $block.name; isLost = $isLost }
    }
}

# Refuses everything that failed in these files but the four that need a graphics card, and what never ended.
function Test-Output($what, $files) {
    foreach ($file in $files) {
        if (!(Test-Path $file)) { Deny "${what}: no result"; continue }
        $failures = @(Read-Failures $file)
        $lines = @(Get-Content $file)
        $names = @($lines -cmatch '^test \S+ .*FAILED$')
        if ($names.Count -ne $failures.Count) { Deny "${what}: $($names.Count) tests failed, and $($failures.Count) say why" }
        if (!@($lines -match '^test result').Count -or !@($lines -match '^END-OF-WORK').Count) { Deny "${what}: the tests did not end" }
        $failures | Where-Object isLost | ForEach-Object { Write-Host "STEP ${what}: letters were lost in $($_.name), and the page heard nothing" }
        $failures | Where-Object { !$_.isLost -and $_.name -notin $known } | ForEach-Object { Deny "${what}: $($_.name)" }
    }
}

# Only what was just started here, on a machine that nobody else uses.
function Stop-Tests {
    Get-Process (Split-Path $browser -LeafBase) -ErrorAction SilentlyContinue | ForEach-Object { taskkill /T /F /PID $_.Id | Out-Null }
}

# The same tests again and again, four at a time as in the series: a computer that is not busy proves little about the keyboard.
# `$name` starts the names of the files, `$rounds` is for each of the four.
function Repeat-Tests($name, $before, $filter, $rounds, $seconds) {
    $commands = @{}
    foreach ($lane in 1..4) {
        $commands["$name-$lane"] = "set BRUME_FALSE_DEVICES=1&& $before(for /L %%i in (1,1,$rounds) do @`"$browser`" --test-threads=1 --show-output $filter)"
    }
    As-Users $commands $seconds
    if ($global:LASTEXITCODE -ne -99) { return }
    # Without the end of these loops, they would go on during the series.
    Get-CimInstance Win32_Process -Filter "Name = 'cmd.exe'" | Where-Object CommandLine -Like "*\$name-?.cmd*" |
        ForEach-Object { taskkill /T /F /PID $_.ProcessId | Out-Null }
    Stop-Tests
}

$table = [Collections.Generic.List[object]]::new()
function Add-Row($test, $words, $leaks, $lost) { $table.Add([pscustomobject]@{ test = $test; words = $words; leaks = $leaks; lost = $lost }) }
function Show-Table {
    foreach ($row in $table) { Write-Host "STEP TABLE $($row.test): $($row.words) words, $($row.leaks) leaks, $($row.lost) with lost letters" }
    if ($env:GITHUB_STEP_SUMMARY) {
        '| Test | Words | Leaks | Lost letters |', '| --- | --- | --- | --- |' + ($table | ForEach-Object { "| $($_.test) | $($_.words) | $($_.leaks) | $($_.lost) |" }) |
            Set-Content $env:GITHUB_STEP_SUMMARY
    }
}

# The tests that send their keys to one window, 28 rounds of six words. They say whether Brume had heard the shortcut before the first letter.
function Measure-Letters($name, $rounds) {
    $files = 1..4 | ForEach-Object { "results\$name-$_.txt" }
    $lines = @(Get-Content $files -ErrorAction SilentlyContinue)
    $lines -match '^test \S+ \.\.\. (ok|FAILED)' | Group-Object | Sort-Object Name | ForEach-Object { Write-Host "STEP ${name}: $($_.Count) x $($_.Name)" }
    $letters = @($lines -match '^LETTERS ')
    $told = @(Get-Told $letters)
    $partial = @($letters -notmatch 'the field holds "secret"')
    $unheard = @($letters -match 'heard before the letters: false')
    Write-Host "STEP ${name}: the shortcut was heard before the first letter $($letters.Count - $unheard.Count) times out of $($letters.Count)"
    $told + $partial | Select-Object -Unique -First 20 | ForEach-Object { Write-Host "STEP ${name}: $_" }
    $lines -match '^(SEEN|LATE) ' | Select-Object -First 6 | ForEach-Object { Write-Host "STEP ${name}: $_" }
    Add-Row $name $letters.Count $told.Count $partial.Count
    Test-Output $name $files
    if ($told.Count) { Deny "${name}: the page heard something $($told.Count) times" }
    if ($letters.Count -lt 24 * $rounds) { Deny "${name}: $($letters.Count) words instead of $(24 * $rounds)" }
}

# Without waiting for the end: a test that is cut has said its words.
$realKeys = '--exact --ignored --nocapture --test-threads=1 real_keys::'
# Real keys go to the window in front of the screen: this must work before anything is said about Brume.
function Test-Machine {
    Step 'real keys on this machine' { As-User "set GITHUB_ACTIONS=true&& set BRUME_REAL_KEYS=1&& `"$browser`" ${realKeys}this_machine_gives_real_keys_to_the_window_in_front" 'machine' 60 }
    $isGiven = $global:LASTEXITCODE -eq 0
    Get-Content results\machine.txt -ErrorAction SilentlyContinue | Where-Object { $_ -match '^KEYS|panicked|^  |test result|front' } | ForEach-Object { Write-Host "STEP machine: $_" }
    if (!$isGiven) { Stop-Refused 'this machine does not give real keys to the window in front' }
}

# Real keys. `$program` is empty for the one that was just built. Gives what was counted.
function Test-RealKeys($name, $way, $words, $rhythm, $seconds, $program) {
    $other = if ($program) { "set BRUME_PROGRAM=$program&& " }
    $sets = "set GITHUB_ACTIONS=true&& set BRUME_REAL_KEYS=1&& set BRUME_OPTIONS=--$way&& set BRUME_WORDS=$words&& set BRUME_RHYTHM=$rhythm&& set BRUME_SECONDS=$($seconds - 60)&& $other"
    Step "real keys, $name" { As-User "$sets`"$browser`" ${realKeys}a_word_typed_without_waiting_is_never_for_the_page" $name $seconds }
    if ($global:LASTEXITCODE -eq -99) { Stop-Tests }
    $lines = @(Get-Content "results\$name.txt" -ErrorAction SilentlyContinue)
    $total = $lines -match '^TOTAL ' | Select-Object -Last 1
    $said = @($lines -match '^WORD ' | ForEach-Object { $_.Substring(5) | ConvertFrom-Json })
    # What was counted before a test that never ended still counts.
    $result = if ($total) { $total.Substring(6) | ConvertFrom-Json }
    else { [pscustomobject]@{ words = @($said | Where-Object valid).Count; leaks = @($said | Where-Object leak).Count; lost = @($said | Where-Object { $_.valid -and $_.lost }).Count; void = 0 } }
    foreach ($group in $said | Where-Object valid | Group-Object moment, busy) {
        $waits = @($group.Group.shortcut | Where-Object { $null -ne $_ } | Sort-Object)
        $middle = if ($waits.Count) { "$($waits[[int][Math]::Floor($waits.Count / 2)]) ms, at most $($waits[-1]) ms" } else { 'never told' }
        Write-Host "STEP ${name}, $($group.Name): $($group.Count) words, $(@($group.Group | Where-Object leak).Count) leaks, $(@($group.Group | Where-Object lost).Count) with lost letters; shortcut heard $($waits.Count) times, after $middle"
    }
    # The same words of each kind say enough here: the file has all of them.
    foreach ($kind in 'leak', 'lost', 'valid') {
        $shown = 0
        for ($at = 0; $at -lt $lines.Count -and $shown -lt 5; $at++) {
            if ($lines[$at] -notmatch '^WORD ') { continue }
            $word = $lines[$at].Substring(5) | ConvertFrom-Json
            $isWanted = if ($kind -eq 'valid') { !$word.valid } elseif ($kind -eq 'lost') { $word.lost -and !$word.leak } else { $word.leak }
            if (!$isWanted) { continue }
            $shown++
            $lines[$at..[Math]::Min($at + 2, $lines.Count - 1)] | Where-Object { $_ -match '^(WORD|AFTER|SEEN)' } | ForEach-Object { Write-Host "STEP ${name}: $_" }
        }
    }
    Write-Host "STEP ${name}: $total"
    Add-Row $name $result.words $result.leaks $result.lost
    if ($result.words -lt $words) { Deny "${name}: $($result.words) words instead of $words" }
    $result
}

# In the program that was just built, the page must hear nothing at all.
function Test-Typed($way) {
    Step "the letters typed at the opening, $way" { Repeat-Tests "letters-$way" "set BRUME_OPTIONS=--$way&& " 'names::a_page_does_not_read_an_address' 7 900 }
    Measure-Letters "letters-$way" 7
}
function Test-RealWords($name, $way, $words, $rhythm, $seconds, $program) {
    $result = Test-RealKeys $name $way $words $rhythm $seconds $program
    if ($result.leaks) { Deny "${name}: the page heard something $($result.leaks) times" }
}
