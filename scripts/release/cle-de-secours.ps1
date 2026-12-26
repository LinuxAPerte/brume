# Fait une copie de la clé qui signe les versions de Brume, protégée par une phrase que toi seul connais, ou rend la clé à
# partir de cette copie. La phrase se tape dans une fenêtre : elle n'est ni affichée, ni écrite, ni gardée. Sans elle, la
# copie ne sert à rien, et personne ne peut la retrouver.
#   scripts\release\cle-de-secours.ps1            fait la copie, par exemple sur une clé USB
#   scripts\release\cle-de-secours.ps1 -Rendre    rend la clé, sur un autre PC ou un autre compte
param(
    [switch]$Rendre,
    [string]$Copie,
    [string]$Cle = "$env:APPDATA\Brume-publication"
)
$ErrorActionPreference = 'Stop'
$projet = Split-Path (Split-Path $PSScriptRoot)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()

# Une nouvelle phrase a une longueur minimum, et se tape deux fois.
function Read-Phrase([string]$Titre, [string]$Texte, [int]$Minimum) {
    $fenetre = New-Object Windows.Forms.Form -Property @{
        Text = $Titre; ClientSize = '460,250'; StartPosition = 'CenterScreen'; TopMost = $true
        FormBorderStyle = 'FixedDialog'; MaximizeBox = $false; MinimizeBox = $false
        Font = New-Object Drawing.Font 'Segoe UI', 10
    }
    $explication = New-Object Windows.Forms.Label -Property @{ Text = $Texte; Location = '20,16'; Size = '420,64' }
    $champs = foreach ($rang in 0..[int]($Minimum -gt 0)) {
        New-Object Windows.Forms.TextBox -Property @{
            Location = "20,$(88 + 36 * $rang)"; Size = '420,28'; MaxLength = 200; UseSystemPasswordChar = $true
        }
    }
    $etat = New-Object Windows.Forms.Label -Property @{ Location = '20,164'; Size = '420,24' }
    $valider = New-Object Windows.Forms.Button -Property @{
        Text = 'Continuer'; Location = '240,200'; Size = '100,32'; DialogResult = 'OK'; Enabled = $false
    }
    $annuler = New-Object Windows.Forms.Button -Property @{
        Text = 'Annuler'; Location = '350,200'; Size = '90,32'; DialogResult = 'Cancel'
    }
    $verifier = {
        $manque = if (-not $Minimum) { '' }
        elseif ($champs[0].Text.Length -lt $Minimum) { "Encore $($Minimum - $champs[0].Text.Length) signes au moins." }
        elseif ($champs[0].Text -cne $champs[1].Text) { 'Tape la même phrase dans les deux lignes.' }
        $etat.Text = $manque
        $valider.Enabled = -not $manque -and $champs[0].Text
    }.GetNewClosure()
    foreach ($champ in $champs) { $champ.add_TextChanged($verifier) }
    & $verifier
    $fenetre.Controls.AddRange(@($explication) + $champs + @($etat, $valider, $annuler))
    $fenetre.AcceptButton = $valider
    $fenetre.CancelButton = $annuler
    $reponse = $fenetre.ShowDialog()
    $octets = [Text.Encoding]::UTF8.GetBytes($champs[0].Text)
    $fenetre.Dispose()
    if ($reponse -ne 'OK') { Write-Host "Rien n'a été fait."; exit 1 }
    , $octets
}

function Select-Copie([string]$Fenetre, [string]$Titre) {
    $choix = New-Object "Windows.Forms.$Fenetre" -Property @{
        Title = $Titre; FileName = 'brume-cle-de-secours.txt'; Filter = 'Copie de la clé (*.txt)|*.txt'
    }
    # La fenêtre moderne peut ne jamais s'ouvrir, selon le programme qui lance ce script.
    $choix.AutoUpgradeEnabled = $false
    if ($Fenetre -eq 'SaveFileDialog') { $choix.OverwritePrompt = $false }
    if ($choix.ShowDialog() -ne 'OK') { Write-Host "Rien n'a été fait."; exit 1 }
    $choix.FileName
}

# Les dossiers se comprennent depuis l'endroit où la commande est tapée, et cargo travaille dans celui du projet.
$Cle = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Cle)
if ($Copie) { $Copie = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Copie) }
$presente = Test-Path "$Cle\cle-privee.bin"
if ($Rendre -and $presente) { Write-Host "Il y a déjà une clé dans $Cle. Rien n'a été changé."; exit 1 }
if (-not $Rendre -and -not $presente) { Write-Host "Il n'y a pas de clé dans $Cle."; exit 1 }

# Avant la phrase : une erreur ici ne la fait pas taper pour rien.
Push-Location $projet
try { cargo build --quiet --release --locked -p brume-release } finally { Pop-Location }
if ($LASTEXITCODE) { throw "L'outil n'a pas pu être préparé." }

if ($Rendre) {
    if (-not $Copie) { $Copie = Select-Copie OpenFileDialog 'Où est la copie de la clé ?' }
    $octets = Read-Phrase 'Brume : rendre la clé' 'Tape la phrase de cette copie.' 0
    & "$PSScriptRoot\dossier-de-la-cle.ps1" $Cle
    $demande = 'rendre', $Copie, $Cle
} else {
    $minimum = 16
    if (-not $Copie) { $Copie = Select-Copie SaveFileDialog 'Où mettre la copie de la clé ? Choisis ta clé USB.' }
    if (Test-Path $Copie) { Write-Host "Il y a déjà un fichier $Copie. Choisis un autre nom."; exit 1 }
    $octets = Read-Phrase 'Brume : copie de secours de la clé' ("Choisis une phrase d'au moins $minimum signes, par " +
        "exemple cinq mots au hasard, et tape-la deux fois. Sans elle, la copie ne servira à rien. Garde-la loin de la clé USB.") $minimum
    $demande = 'copier', $Cle, $Copie
}

# La phrase passe directement d'un programme à l'autre : elle n'est ni dans la commande, ni dans un fichier.
$depart = New-Object Diagnostics.ProcessStartInfo cargo -Property @{
    UseShellExecute = $false; RedirectStandardInput = $true; WorkingDirectory = $projet
}
# Une barre oblique juste avant un guillemet se double.
$depart.Arguments = 'run --quiet --release --locked -p brume-release -- {0} "{1}" "{2}"' -f (
    $demande | ForEach-Object { $_ -replace '\\+$', '$0$0' })
$outil = [Diagnostics.Process]::Start($depart)
$outil.StandardInput.BaseStream.Write($octets, 0, $octets.Length)
$outil.StandardInput.Close()
[Array]::Clear($octets, 0, $octets.Length)
$outil.WaitForExit()
exit $outil.ExitCode
