# Crée la clé qui signe les versions de Brume. Elle reste sur ce PC, hors du projet : Windows la chiffre pour ton
# compte, et seul ton compte peut ouvrir son dossier. Le script ne montre que la clé publique, celle que Brume connaît.
param([string]$Dossier = "$env:APPDATA\Brume-publication")
$ErrorActionPreference = 'Stop'
$projet = Split-Path (Split-Path $PSScriptRoot)

if (Test-Path "$Dossier\cle-privee.bin") {
    Write-Host "Il y a déjà une clé dans $Dossier. Rien n'a été changé."
    exit 1
}
& "$PSScriptRoot\dossier-de-la-cle.ps1" $Dossier

$publique = cargo run --quiet --locked --manifest-path "$projet\Cargo.toml" -p brume-release -- nouvelle-cle $Dossier
if ($LASTEXITCODE) { throw "La clé n'a pas pu être créée." }

Write-Host "La clé est dans $Dossier. La clé publique, à mettre dans src\updates\brume.pub :"
$publique
Write-Host "Si ce compte Windows disparaît, la clé est perdue : les Brume déjà installés ne pourront plus se mettre à jour seuls."
Write-Host "Fais-en tout de suite une copie sur une clé USB : scripts\release\cle-de-secours.ps1"
