# Prépare un dossier que seul ce compte Windows peut ouvrir.
param([Parameter(Mandatory)][string]$Dossier)
$ErrorActionPreference = 'Stop'
New-Item $Dossier -ItemType Directory -Force | Out-Null
$compte = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
icacls $Dossier /inheritance:r /grant:r "*${compte}:(OI)(CI)F" | Out-Null
if ($LASTEXITCODE) { throw "Les droits du dossier $Dossier n'ont pas pu être réglés." }
