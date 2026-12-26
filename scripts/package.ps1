# Builds what is given to users, in target\dist: an archive with the licences of everything it contains,
# and the installer made from the same files.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    # Error messages contain the paths of the sources. The name of the user must not be in them.
    $flags = "'--remap-path-prefix=$env:USERPROFILE=~', '--remap-path-prefix=$root=brume'"
    cargo build --release --locked --workspace --exclude brume-release --target-dir target\package `
        --config "target.x86_64-pc-windows-msvc.rustflags=[$flags]"
    if ($LASTEXITCODE) { throw 'The build failed.' }

    $metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
    $metadata = $metadata | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'brume').version
    $name = "brume-$version-windows-x64"
    $folder = Join-Path $root "target\dist\$name"
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
    New-Item "$folder\licenses" -ItemType Directory -Force | Out-Null

    Copy-Item target\package\release\brume.exe, LICENSE, README.md, README.fr.md $folder
    Copy-Item licenses\*.txt "$folder\licenses"

    # The metadata also lists the libraries of the tests, which are not in the program.
    $used = cargo tree --locked --workspace --exclude brume-release --edges normal,build --target x86_64-pc-windows-msvc --prefix none --format '{p}' |
        ForEach-Object { ($_ -split ' ')[0, 1] -join ' ' }
    $packages = $metadata.packages |
        Where-Object { $_.source -and "$($_.name) v$($_.version)" -in $used }
    $text = foreach ($package in $packages | Sort-Object name) {
        "=" * 80
        "$($package.name) $($package.version) - $($package.license) - $($package.repository)"
        ""
        $source = Split-Path $package.manifest_path
        $files = @(Get-ChildItem $source -File |
            Where-Object Name -Match '^(licen[cs]e|copying|copyright|notice|unlicense)')
        # Some libraries are published without the text of their licence.
        if (-not $files) { $files = @(Get-Item "licenses\crates\$($package.name).txt") }
        $files | ForEach-Object { [IO.File]::ReadAllText($_.FullName) }
    }
    [IO.File]::WriteAllLines("$folder\licenses\rust-crates.txt", [string[]]$text)

    $archive = "$folder.zip"
    Compress-Archive $folder $archive -Force

    # The files are written after the program. installer\src\package.rs reads and describes this format.
    $files = @(Get-ChildItem $folder -Recurse -File)
    $setup = New-Object IO.MemoryStream
    $writer = New-Object IO.BinaryWriter $setup
    $writeText = {
        $bytes = [Text.Encoding]::UTF8.GetBytes($args[0])
        $writer.Write([uint16]$bytes.Length)
        $writer.Write($bytes)
    }
    $writer.Write([IO.File]::ReadAllBytes("$root\target\package\release\brume-setup.exe"))
    $start = $setup.Position
    & $writeText $version
    $writer.Write([uint32]$files.Count)
    foreach ($file in $files) {
        & $writeText $file.FullName.Substring($folder.Length + 1).Replace('\', '/')
        $bytes = [IO.File]::ReadAllBytes($file.FullName)
        $writer.Write([uint64]$bytes.Length)
        $writer.Write($bytes)
    }
    $writer.Write([uint64]($setup.Position - $start))
    $writer.Write([uint32]1)
    $writer.Write([Text.Encoding]::ASCII.GetBytes('BRUMESET'))
    $hash = [Security.Cryptography.SHA256]::Create().ComputeHash($setup.ToArray())
    $writer.Write($hash)
    $installer = "$root\target\dist\brume-$version-setup.exe"
    [IO.File]::WriteAllBytes($installer, $setup.ToArray())

    # Installs and uninstalls it in a folder of its own, without touching the ones of the user.
    $places = "$root\target\dist\check"
    if (Test-Path $places) { Remove-Item $places -Recurse -Force }
    $installed = "$places\Local\Programs\Brume"
    $run = {
        $process = Start-Process $args[0] "--quiet --places `"$places`"" -Wait -PassThru
        if ($process.ExitCode) { throw "$($args[0]) failed." }
    }
    & $run $installer
    foreach ($file in $files) {
        $copy = $installed + $file.FullName.Substring($folder.Length)
        if ((Get-FileHash $copy).Hash -ne (Get-FileHash $file.FullName).Hash) { throw "$copy is wrong." }
    }
    & $run "$installed\uninstall.exe"
    if (Test-Path $installed) { throw 'The uninstaller left files.' }
    Remove-Item $places -Recurse -Force

    Get-FileHash $archive, $installer -Algorithm SHA256 | Select-Object Hash, Path | Format-List
}
finally {
    Pop-Location
}
