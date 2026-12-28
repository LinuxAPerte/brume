# Signe une version déjà fabriquée, puis la prépare sur GitHub dans un brouillon que toi seul vois. Rien n'est public
# avant la phrase tapée à la fin. Le dossier de la version contient l'installateur, les fichiers de Linux, et ce qui
# change en une à trois lignes dans nouveautes.fr.txt et nouveautes.en.txt.
#   scripts\release\publier.ps1 -Version 0.4.1 -SansEnvoyer    signe et vérifie, sans rien envoyer
#   scripts\release\publier.ps1 -Version 0.4.1
param(
    [Parameter(Mandatory)][string]$Version,
    [string]$Dossier,
    [string]$Cle = "$env:APPDATA\Brume-publication",
    [switch]$SansEnvoyer
)
$ErrorActionPreference = 'Stop'
$projet = Split-Path (Split-Path $PSScriptRoot)
if (-not $Dossier) { $Dossier = "$projet\dist\$Version" }

function Stop-Publication([string]$Raison) {
    Write-Host $Raison
    exit 1
}

$installeur = "$Dossier\brume-$Version-setup.exe"
# Brume annonce chaque version sous Linux aussi : ses fichiers doivent y être.
$linux = 'PKGBUILD', "brume-$Version-1.x86_64.rpm", "brume-$Version-linux-setup.run", "brume-$Version-linux-x86_64.tar.gz",
    "brume-$Version-linux.run", "brume-$Version-x86_64.AppImage", "brume-$Version-x86_64.flatpak", "brume_${Version}_amd64.deb"
foreach ($nom in @("brume-$Version-setup.exe", 'nouveautes.fr.txt', 'nouveautes.en.txt') + $linux) {
    if (-not (Test-Path "$Dossier\$nom")) { Stop-Publication "Il manque $Dossier\$nom." }
}
$fabriquee = (Get-Item $installeur).VersionInfo.ProductVersion
if ($fabriquee -ne $Version) { Stop-Publication "Cet installateur contient Brume $fabriquee, pas Brume $Version." }

cargo run --quiet --locked --manifest-path "$projet\Cargo.toml" -p brume-release -- signer $Dossier $Version $Cle
if ($LASTEXITCODE) { Stop-Publication "La version n'est pas signée. Rien n'a été envoyé." }

$lignes = foreach ($langue in 'fr', 'en') {
    [IO.File]::ReadAllLines("$Dossier\nouveautes.$langue.txt") | Where-Object { $_.Trim() } | ForEach-Object { "- $($_.Trim())" }
    ''
}
[IO.File]::WriteAllLines("$Dossier\nouveautes.md", [string[]]$lignes)
$fichiers = @(Get-ChildItem $Dossier -File | Where-Object Name -NotLike 'nouveautes*')
$etiquette = "v$Version"
Write-Host "Fichiers à donner : $($fichiers.Name -join ', ')"
if ($SansEnvoyer) {
    Write-Host "La version est signée et Brume l'acceptera. Rien n'a été envoyé."
    exit
}

$paquets = (cargo metadata --locked --no-deps --format-version 1 --manifest-path "$projet\Cargo.toml" | ConvertFrom-Json).packages
$depot = ($paquets | Where-Object name -eq 'brume').repository -replace '^https://github.com/'
$connues = gh release list --repo $depot --json tagName --jq '.[].tagName'
if ($LASTEXITCODE) { Stop-Publication 'GitHub ne répond pas. Pour te connecter, tape : gh auth login' }
if ($connues -contains $etiquette) { Stop-Publication "$etiquette est déjà sur GitHub, ou dans un brouillon à effacer d'abord." }
$commit = git -C $projet rev-parse HEAD
gh api "repos/$depot/commits/$commit" --silent
if ($LASTEXITCODE) { Stop-Publication "GitHub n'a pas encore ce code ($commit) : envoie-le d'abord." }
$visibilite = gh repo view $depot --json visibility --jq .visibility

gh release create $etiquette $fichiers.FullName --repo $depot --draft --prerelease --target $commit `
    --title "Brume $Version" --notes-file "$Dossier\nouveautes.md"
if ($LASTEXITCODE) { Stop-Publication "Le brouillon n'est pas complet : efface-le sur GitHub avant de recommencer. Rien n'est public." }

Write-Host "Le brouillon de Brume $Version est prêt, avec $($fichiers.Count) fichiers. Toi seul le vois."
Write-Host "Une fois publiée, cette version sera proposée à tous ceux qui ont Brume."
if ($visibilite -ne 'PUBLIC') { Write-Host "Attention : le projet est privé. Personne ne verra cette version avant qu'il soit public." }
$phrase = "publier $Version"
if ((Read-Host "Pour la publier, écris « $phrase »") -ne $phrase) {
    Write-Host "Rien n'a été publié. Le brouillon reste sur GitHub."
    exit
}
gh release edit $etiquette --repo $depot --draft=false
if ($LASTEXITCODE) { Stop-Publication "GitHub a refusé. Le brouillon est toujours là." }
Write-Host "Brume $Version est publié."
