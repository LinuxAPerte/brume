<div align="right">

[Read this page in English](README.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/banner-fr-dark.png">
  <img src="docs/images/readme/banner-fr.png" width="100%" alt="Voici Brume. Un navigateur privé et sécurisé. Un grand B bleu, tracé d'un seul geste sur une page quadrillée.">
</picture>

> [!WARNING]
> **Brume est une version d'essai.** Il peut planter et il reste des défauts. Garde ton navigateur habituel pour ta banque,
> tes impôts et tes comptes importants.

<p align="center">
  <a href="https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-setup.exe"><img src="docs/images/readme/download-windows-fr.png" height="54" alt="Télécharger pour Windows"></a>
  <a href="#installer-sous-linux"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/download-linux-fr-dark.png"><img src="docs/images/readme/download-linux-fr.png" height="54" alt="Télécharger pour Linux"></picture></a>
</p>

<p align="center">
  <a href="https://cdn.jsdelivr.net/gh/LinuxAPerte/brume@main/docs/video/brume.mp4"><img src="docs/images/readme/trailer.webp" width="100%" alt="Le début du film : Voici Brume, un navigateur privé et sécurisé. Clique pour le voir en entier."></a>
  <br><br><a href="https://cdn.jsdelivr.net/gh/LinuxAPerte/brume@main/docs/video/brume.mp4"><img src="docs/images/readme/watch-fr.png" height="54" alt="Voir le trailer"></a>
  <br>54 secondes. Mets le son : la musique est de <a href="https://www.youtube.com/@roy.2.4/">Roy</a>, un vrai beatmaker.
</p>

![Un trait de brume bleu](docs/images/readme/strip.png)

<img src="docs/images/readme/filters-fr.png" width="100%" alt="Plus de 140 000 filtres contre les pubs et les pisteurs. Un trait barre une pub. Capture des réglages de Brume, avec le nombre de filtres.">

Il cache aussi la plupart des bandeaux de cookies, sans répondre à ta place. Sur un article, le livre ouvert de la barre
d'adresse ne montre que ses mots et ses images. Un site marche mal ? Tu coupes le bloqueur
pour lui, dans la barre d'adresse.

<img src="docs/images/readme/typed-fr.png" width="100%" alt="Ce que tu tapes reste dans la page. Un gribouillage cache une adresse e-mail. Capture : Brume a empêché un autre site de recevoir l'adresse e-mail tapée dans un formulaire.">

Des sites envoient ton e-mail ailleurs avant même que tu cliques. Brume le retient et te dit qui le voulait.
**Windows seulement**, et [pas encore dans tous les cas](#ce-que-brume-ne-fait-pas-encore).

<img src="docs/images/readme/file-fr.png" width="100%" alt="Un fichier dangereux ne se lance jamais tout seul. Un trait entoure un fichier jaune, facture.pdf.exe. Capture : Brume a mis de côté un programme qui se faisait passer pour une facture.">

Tu vois d'où il vient et s'il est signé. C'est toi qui décides.

<img src="docs/images/readme/erased-fr.png" width="100%" alt="Tu fermes, tout s'efface. Un trait gomme une page. Capture des réglages : cookies, cache et historique partent à la fermeture.">

Tu peux rester connecté à un site. Sous Linux, il faut pour cela le trousseau de ton bureau.

**Tes extensions, sous Windows.** Dans les réglages, choisis le fichier d'une extension, `.crx` ou `.zip`, donné par son auteur. Avant
de l'ajouter, Brume te dit en mots simples ce qu'elle pourra faire. Il ne demande rien aux magasins de Chrome et d'Edge, et ne met pas
une extension à jour tout seul. Sous Linux, ce n'est qu'un essai.

**Garder une page.** `Ctrl+Maj+S` prend ce que tu vois, une partie ou toute la page, à copier ou à enregistrer.

![Un trait de brume bleu](docs/images/readme/strip.png)

## Deux styles, au choix

Tu choisis à l'installation, tu peux essayer avant, et tu changes quand tu veux dans les réglages.

| Simple | Pixel |
| --- | --- |
| <img src="docs/images/readme/style-simple-fr.webp" alt="Brume dans le style Simple : les onglets rangés par groupes de couleur sur le côté, et la carte de Belle-Île sur OpenStreetMap."> | <img src="docs/images/readme/style-pixel-fr.webp" alt="La même carte dans le style Pixel, en sombre : les mêmes groupes, avec des carrés, des coins coupés et du bleu."> |

<sub>Vraies captures de Brume, sur un vrai site. Carte : © les contributeurs d’[OpenStreetMap](https://www.openstreetmap.org/copyright).</sub>

![Un trait de brume bleu](docs/images/readme/strip.png)

## Et à côté des autres ?

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/compare-fr-dark.png">
  <img src="docs/images/readme/compare-fr.png" width="100%" alt="Mémoire utilisée, moins c'est mieux. Sans site ouvert : Brume 244 Mo, Brave 305, Edge 508, Firefox 725. Avec dix sites ouverts, après 7 minutes : Brume 1 159 Mo, Brave 1 170, Edge 1 316, Firefox 1 680. Mesuré avec Brume 0.2, le 24 décembre 2026, sur un seul PC sous Windows 11.">
</picture>

Avec dix sites, Brume et Brave sont à égalité. Brume s'ouvre plus vite qu'Edge (0,9 s contre 1,2 s), mais ouvre un nouvel
onglet moins vite (0,07 s contre 0,03 s). [Toutes les mesures](docs/speed.md), en anglais.

![Un trait de brume bleu](docs/images/readme/strip.png)

## Installer sous Windows

Il faut Windows 10 ou 11, en 64 bits. Brume n'a été essayé que sous Windows 11 et Windows Server 2025.

1. **Télécharge** [brume-0.4.6-setup.exe][exe].
2. **Vérifie-le.** Dans le dossier Téléchargements, fais un clic droit dans le vide, puis « Ouvrir dans le Terminal ». Tape :

   ```powershell
   Get-FileHash brume-0.4.6-setup.exe
   ```

   La longue suite affichée doit être celle-ci, que [la page de la version][version] donne aussi. **Sinon, supprime le fichier.**

   ```text
   063A04D48F168E5862F5211CE2B313B1DBCB58F035CBFACEE97A9E1425E63755
   ```
3. **Ouvre-le.** Windows ne connaît pas encore Brume, et le fichier n'est pas signé : un écran bleu s'affiche sans doute.

<img src="docs/images/readme/smartscreen-fr.png" width="100%" alt="Dessin de l'écran bleu de Windows. Clique d'abord sur Informations complémentaires, puis sur Exécuter quand même.">

4. **Choisis ton style, puis clique sur « Installer ».** Pas de mot de passe : Brume s'installe pour toi seul.

<p align="center"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/setup-fr-dark.webp">
  <img src="docs/images/readme/setup-fr.webp" width="640" alt="L'installateur de Brume : « Choisissez votre style », avec une vraie image de Simple et de Pixel, et les boutons Installer, Essayer d'abord et Annuler.">
</picture></p>

Pour mettre à jour, clique sur « Installer » quand Brume te dit qu'une nouvelle version est là. Jusqu'à Brume 0.3, reviens
prendre le nouveau fichier une dernière fois. Pour désinstaller, passe par les Paramètres de Windows.

## Installer sous Linux

Il faut un PC 64 bits. Télécharge ton fichier, puis ouvre un terminal dans le dossier où il est arrivé.

| Ton système | Le fichier | Quoi taper |
| --- | --- | --- |
| **Ubuntu, Debian, Kali, Mint** | [.deb][deb] | `sudo apt install ./brume_0.4.6_amd64.deb` |
| **Fedora** | [.rpm][rpm] | `sudo dnf install ./brume-0.4.6-1.x86_64.rpm` |
| **Arch** | [PKGBUILD][arch] et [l'archive][tar] | `makepkg -si` |
| **Gentoo, openSUSE** | | [Les commandes sont dans le guide](docs/linux.fr.md#3-installer) |
| **Un autre** | [AppImage][appimage] | `chmod +x brume-0.4.6-x86_64.AppImage`, puis `./brume-0.4.6-x86_64.AppImage` |
| **Avec une fenêtre** | [setup.run][setup] | `sh brume-0.4.6-linux-setup.run` |

Vérifier le fichier, mettre à jour, désinstaller, réparer, et la liste de ce qui a été essayé : tout est dans le
**[guide Linux](docs/linux.fr.md)**. Si Brume ne s'ouvre pas, tape `brume --check`.

[deb]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume_0.4.6_amd64.deb
[rpm]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-1.x86_64.rpm
[arch]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/PKGBUILD
[tar]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-linux-x86_64.tar.gz
[appimage]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-x86_64.AppImage
[setup]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-linux-setup.run
[exe]: https://github.com/LinuxAPerte/brume/releases/download/v0.4.6/brume-0.4.6-setup.exe
[version]: https://github.com/LinuxAPerte/brume/releases/tag/v0.4.6

![Un trait de brume bleu](docs/images/readme/strip.png)

## Ce que Brume ne fait pas encore

- **Il manque** la synchronisation et une version pour téléphone. Sous Linux, il manque aussi le coffre à mots de passe, et Brume n'installe pas lui-même ses mises à jour.
- **Certaines extensions ne marchent pas.** Tampermonkey ne lance aucun script, par exemple. Celles de Firefox ne s'ajoutent pas.
- **Sous Linux, attends que la recherche `Ctrl+K` soit affichée avant de taper.** Sinon, des lettres peuvent se perdre.
- **Sous Ubuntu 22.04, une vidéo ne remplit pas tout l'écran** : le moteur de ce système s'arrête quand une page le fait. Les
  autres systèmes que nous avons essayés n'ont pas ce défaut.
- **« Barres rapides » n'est qu'un essai**, éteint au départ dans les réglages, et seulement pour le style Simple.
- **Regarde l'adresse avant de taper un mot de passe.** Quand tu changes de site, l'ancienne page peut rester à l'écran
  environ une seconde, parfois plus.
- **Un arrêt brutal laisse des traces jusqu'au prochain démarrage.** Sous Windows, Brume efface alors les données des sites avant
  d'ouvrir quoi que ce soit, et propose de rouvrir vos onglets.
- **Une mise à jour peut mettre plus d'une minute à redémarrer** sous Windows. Attends que Brume revienne tout seul.
- **Quelques pisteurs passent encore**, et un site décidé peut faire sortir ce que tu tapes.
- **Brume ne te rend pas invisible.** Un site voit ton adresse sur Internet, sauf derrière un VPN. Un site d'appel vidéo peut la
  voir par un autre chemin.
- **Brume ne protège pas un PC déjà infecté.** Et l'avertissement SmartScreen de Microsoft y est coupé, pour ne pas lui envoyer
  les adresses que tu visites.
- **Un seul vrai PC sous Linux** a lancé Brume, sous Kali, avec une version d'avant. Le reste a été essayé dans des machines virtuelles.

Tu as trouvé une faille ? Ne l'écris pas en public : suis [SECURITY.fr.md](SECURITY.fr.md).

![Un trait de brume bleu](docs/images/readme/strip.png)

## Questions fréquentes

**Pourquoi Rust ?** Un navigateur lit des choses écrites par des inconnus. Dans d'autres langages, une petite erreur de
mémoire suffit parfois pour qu'une page prenne la main. Rust refuse la plupart de ces erreurs avant même que le programme
existe. Environ 82 % de Brume est en Rust. Le reste, ce sont les boutons et les menus, dans les deux styles.

**Quel moteur affiche les pages ?** Pas le nôtre. Sous Windows, celui d'Edge, qui est à Microsoft et n'est pas libre. Sous
Linux, WebKitGTK, un moteur libre, de la même famille que celui de Safari.

**Quelles données partent ?** Rien ne vient chez nous : pas de compte, pas de statistiques. Une recherche va à
DuckDuckGo, ou au moteur que tu as choisi, quand tu appuies sur Entrée. Une fois par jour, Brume prend ses listes de
filtres. À chaque démarrage, puis une fois par jour, il demande à GitHub s'il y a une nouvelle version : ça s'éteint dans
les réglages. Sous Windows, le moteur de Microsoft parle aussi à Microsoft. [Tout le détail](docs/network.md), en anglais.

**C'est gratuit ?** Oui, et le code est libre.

![Un trait de brume bleu](docs/images/readme/strip.png)

## Viens contribuer

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/contribute-fr-dark.png">
  <img src="docs/images/readme/contribute-fr.png" width="100%" alt="Viens contribuer. Code, tests, traductions, idées. Un graphique en carrés bleus qui monte, avec un carré orange : Toi.">
</picture>

Pas besoin de savoir programmer. [Raconte un problème ou une idée](https://github.com/LinuxAPerte/brume/issues/new/choose), corrige
une [traduction](ui/texts), ou [envoie du code](CONTRIBUTING.fr.md). Je suis seul sur le projet : une réponse peut prendre
plusieurs jours.

<a href="https://github.com/LinuxAPerte/brume"><img src="docs/images/readme/star-fr.png" width="100%" alt="Brume te plaît ? Laisse une étoile. Une grande étoile pleine, la nuit, au-dessus de la côte."></a>

<a href="https://www.star-history.com/?repos=LinuxAPerte%2Fbrume&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=LinuxAPerte/brume&type=date&theme=dark&legend=top-left">
    <img src="https://api.star-history.com/chart?repos=LinuxAPerte/brume&type=date&legend=top-left" width="100%" alt="La courbe des étoiles de Brume, sur Star History">
  </picture>
</a>

<p align="center"><b>Made in France</b></p>

<sub>Code et dessins sous [Mozilla Public License 2.0](LICENSE). Les licences des polices et des listes sont dans
[`licenses`](licenses). Brume n'est lié ni à Microsoft, ni à Mullvad, ni aux auteurs des listes.</sub>
