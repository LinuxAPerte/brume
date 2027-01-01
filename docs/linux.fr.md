<div align="right">

[Read this page in English](linux.md)

</div>

# Brume sous Linux

Ce guide va plus loin que le [README](../README.fr.md#installer-sous-linux). Il suppose que tu sais ouvrir un terminal, rien
de plus. Il faut un PC 64 bits (Intel ou AMD).

- [1. Prendre le bon fichier](#1-prendre-le-bon-fichier)
- [2. Vérifier le fichier](#2-vérifier-le-fichier)
- [3. Installer](#3-installer)
- [4. Mettre à jour](#4-mettre-à-jour)
- [5. Désinstaller](#5-désinstaller)
- [6. Quand ça ne va pas](#6-quand-ça-ne-va-pas)
- [7. Ce qui change par rapport à Windows](#7-ce-qui-change-par-rapport-à-windows)
- [8. Ce qui a été essayé](#8-ce-qui-a-été-essayé)

![Un trait de brume bleu](images/readme/strip.png)

## 1. Prendre le bon fichier

Tous les fichiers sont sur la [page de la version](https://github.com/LinuxAPerte/brume/releases/tag/v0.4.6).

| Ton système | Le fichier |
| --- | --- |
| Ubuntu 22.04 ou plus récent, Debian 12 ou 13, Kali, Linux Mint 22 | `brume_0.4.6_amd64.deb` |
| Fedora, openSUSE Tumbleweed | `brume-0.4.6-1.x86_64.rpm` |
| Arch | `PKGBUILD` et `brume-0.4.6-linux-x86_64.tar.gz` |
| Gentoo | `brume-0.4.6-linux.run` |
| Un autre, sans rien installer | `brume-0.4.6-x86_64.AppImage` |
| Avec une fenêtre et sans mot de passe (essayé sous Ubuntu 24.04, Debian 13 et Fedora) | `brume-0.4.6-linux-setup.run` |

Tu ne sais pas quel système tu as ? Tape `cat /etc/os-release` et lis la première ligne.

Le `.deb`, le `.rpm` et le paquet Arch demandent ton mot de passe, et installent aussi ce dont Brume a besoin. Les autres
s'installent pour toi seul. S'il leur manque quelque chose, ils te donnent la commande à copier.

## 2. Vérifier le fichier

Télécharge `SHA256SUMS.txt` dans le même dossier. Ouvre un terminal dans ce dossier, puis :

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

Le nom de ton fichier doit être suivi de `OK` ou de `Réussi`. Sinon, supprime-le et télécharge-le encore une fois.

![Un trait de brume bleu](images/readme/strip.png)

## 3. Installer

Chaque commande se tape dans le dossier où le fichier est arrivé.

### Ubuntu, Debian, Kali, Linux Mint

```sh
sudo apt install ./brume_0.4.6_amd64.deb
```

Garde bien `./` devant le nom : sans lui, `apt` cherche Brume sur Internet et ne trouve rien.

### Fedora

```sh
sudo dnf install ./brume-0.4.6-1.x86_64.rpm
```

### openSUSE Tumbleweed

```sh
sudo zypper install --allow-unsigned-rpm ./brume-0.4.6-1.x86_64.rpm
```

Le paquet n'est pas signé, et `zypper` demande de l'accepter. C'est pour cela que l'étape 2 compte.

### Arch

Mets `PKGBUILD` et l'archive dans un dossier vide. Il faut `base-devel`, que tu as sans doute déjà.

```sh
makepkg -si
```

### Gentoo

En administrateur :

```sh
echo 'net-libs/webkit-gtk:6 wayland gstreamer keyring' >> /etc/portage/package.use/brume
emerge --ask --getbinpkg --noreplace --autounmask=y --autounmask-continue=y net-libs/webkit-gtk:6 sys-apps/bubblewrap sys-apps/xdg-dbus-proxy media-libs/gst-plugins-good:1.0 media-plugins/gst-plugins-libav:1.0 media-plugins/gst-plugins-vpx:1.0 media-plugins/gst-plugins-pulse:1.0
```

Avant de répondre oui, regarde la ligne `webkit-gtk` :

- `[binary` : le moteur arrive déjà construit. C'est rapide.
- `[ebuild` : ton PC va le construire, pendant des heures. Tu peux répondre non.

Si `/etc/portage/package.use` est un fichier et non un dossier, ajoute la première ligne dans ce fichier. N'enlève pas
l'option `seccomp` du moteur : c'est elle qui isole les pages, et Brume refuse de s'ouvrir sans elle.

Puis avec ton compte :

```sh
sh brume-0.4.6-linux.run --install
```

Un Gentoo avec musl ne peut pas lancer Brume.

### Les autres systèmes

```sh
chmod +x brume-0.4.6-x86_64.AppImage
./brume-0.4.6-x86_64.AppImage
```

Rien n'est installé : Brume s'ouvre depuis ce fichier. Ajoute `--install` si tu le veux dans ton menu.

### Avec une fenêtre

<img src="images/readme/installer-fr.png" width="100%" alt="Une fenêtre, un clic, c'est prêt. Capture de l'installateur de Brume sous Linux.">

```sh
sh brume-0.4.6-linux-setup.run
```

Il ne demande pas de mot de passe et installe Brume dans `~/.local/share/brume-app`.

![Un trait de brume bleu](images/readme/strip.png)

## 4. Mettre à jour

Brume te prévient quand une nouvelle version est là, et ouvre sa page. Télécharge le nouveau fichier, vérifie-le, et tape la même commande
qu'à l'installation. Tes favoris et tes réglages restent.

Le moteur qui affiche les pages se met à jour avec ton système. **Fais ces mises à jour** : c'est par elles qu'arrivent les
corrections de sécurité.

## 5. Désinstaller

| Installé avec | Quoi taper |
| --- | --- |
| le `.deb` | `sudo apt purge brume` |
| le `.rpm`, sous Fedora | `sudo dnf remove brume` |
| le `.rpm`, sous openSUSE | `sudo zypper remove brume` |
| Arch | `sudo pacman -Rns brume-bin` |
| la fenêtre d'installation | clic droit sur Brume dans le menu, puis « Désinstaller » |
| le `.run` | `sh brume-0.4.6-linux.run --uninstall` |
| l'AppImage | `./brume-0.4.6-x86_64.AppImage --uninstall`, puis supprime le fichier |

Tes favoris et tes réglages restent dans `~/.local/share/Brume`. Supprime ce dossier pour tout effacer.

![Un trait de brume bleu](images/readme/strip.png)

## 6. Quand ça ne va pas

Commence par ceci. La commande dit ce qui manque, et donne celle à copier :

```sh
brume --check
```

Avec un fichier `.run`, tape `sh brume-0.4.6-linux.run --check`.

| Ce que tu vois | Pourquoi | Quoi faire |
| --- | --- | --- |
| La fenêtre reste noire ou clignote | La carte graphique et le moteur ne s'entendent pas | `brume --software` |
| Une vidéo ne démarre pas, ou la page s'arrête | Il manque de quoi lire la vidéo | Ubuntu, Debian, Kali, Mint : `sudo apt install gstreamer1.0-libav`. Fedora : `gstreamer1-plugin-libav`. Arch : `gst-libav` |
| « Votre système interdit à Brume d'isoler les pages » | Ubuntu protège son système et ne connaît pas l'AppImage ni le `.run` | Tape la commande affichée, ou prends le `.deb`, qui s'en occupe |
| Sous Ubuntu 22.04, une vidéo ne remplit pas l'écran | Le moteur de ce système s'arrête quand une page le fait, donc Brume l'empêche | `F11`, ou un Ubuntu plus récent |
| Spotify, Netflix ou Apple Music ne marche pas | Le moteur ne sait pas lire les vidéos et la musique protégées | Rien pour l'instant |
| Tu es déconnecté de tes sites à chaque fois | Brume oublie tout quand il se ferme, sauf les sites que tu choisis | Dis oui quand Brume le demande, ou clique sur le bouclier de l'adresse, puis « Rester connecté à ce site ». Ce n'est pas là ? Voir [Rester connecté](#rester-connecté) |

Si rien n'y fait, [ouvre un ticket](https://github.com/LinuxAPerte/brume/issues/new/choose) avec le résultat de :

```sh
brume --report
```

Il donne ton système, ton bureau et ce qui manque. Il ne contient ni ton nom, ni tes sites.

## 7. Ce qui change par rapport à Windows

Le moteur est différent : WebKitGTK, un logiciel libre de la même famille que Safari.

- Pas de coffre à mots de passe, pas de VirusTotal, pas de bac à sable pour les fichiers, pas de fenêtre cachée des partages
  d'écran.
- Ce que tu tapes n'est pas retenu avant l'envoi : le moteur ne laisse pas Brume regarder ce qui part.
- Le bloqueur utilise les mêmes listes, mais environ 5 500 filtres sur 141 700 ne marchent pas avec ce moteur. Il ne compte
  pas ce qu'il bloque.
- Un téléchargement ne peut pas être mis en pause.
- Un serveur proxy qui demande un mot de passe ne marche pas.
- Sans carte graphique, la brume d'un nouvel onglet ne bouge pas : le processeur y passerait tout son temps.

### Rester connecté

Quand tu te connectes à un site, Brume te demande si tu veux y rester connecté. C'est la même question et le même réglage que sous
Windows, mais il s'y prend autrement :

- Le moteur n'écrit rien sur le disque, pour aucun site. Brume écrit seulement les **cookies des sites que tu as choisis**, chiffrés, à
  chaque fois qu'ils changent. Il les rend au moteur au démarrage suivant.
- **Un site qui se souvient de toi autrement que par ses cookies n'est pas gardé.** Il faudra t'y reconnecter.
- Retire un site de la liste, et ses cookies quittent le disque tout de suite.
- Une bulle ne garde rien, un site voilé non plus.

Après un arrêt brutal, Brume propose aussi de rouvrir tes onglets. Leurs adresses sont chiffrées de la même façon, et effacées à chaque
fois que tu fermes Brume.

Les deux ont besoin d'un endroit sûr pour la clé : le **trousseau** de ton bureau (trousseau GNOME, KWallet), qui s'ouvre en général
avec ta session. Brume ne te demande jamais de l'ouvrir. S'il n'y en a pas, ou s'il est fermé, par exemple parce que ta session s'ouvre
sans mot de passe, rien n'est écrit et Brume ne propose pas ces deux choses. Le Flatpak n'atteint pas le trousseau : elles n'y sont pas.

Le trousseau te protège d'un disque perdu ou volé, pas d'un autre programme que tu lances toi-même : il peut demander la clé lui aussi.

## 8. Ce qui a été essayé

Le 28 décembre 2026, chaque fichier de la version 0.4.6 a été installé dans un système neuf, sur les machines de GitHub. Une
page a été ouverte, et une photo de l'écran a prouvé qu'elle s'affichait.

| Système | Ce qui a marché |
| --- | --- |
| Ubuntu 24.04 | Le `.deb`, le `.run`, l'AppImage et la fenêtre d'installation, avec la désinstallation. Le Flatpak : installation et une page |
| Debian 12, Kali, Linux Mint 22 | Le `.deb` : installation, mise à jour, désinstallation |
| Ubuntu 22.04 | Le `.deb` : installation et une page. Une page ne peut pas y prendre tout l'écran |
| Debian 13 | Le `.deb`, avec mise à jour et désinstallation, et la fenêtre d'installation |
| Fedora 45 | Le `.rpm`, avec mise à jour et désinstallation, le `.run`, l'AppImage et la fenêtre d'installation |
| Arch | Le paquet, avec mise à jour et désinstallation, et le `.run` |
| openSUSE Tumbleweed | Le `.rpm`, avec mise à jour et désinstallation |
| Gentoo | Les commandes de cette page, avec le moteur reçu déjà construit, puis le `.run` installé dans le menu. La page a été ouverte avec le paquet Gentoo |

**Pas essayé** : un vrai PC, une vraie carte graphique, un bureau complet (GNOME, KDE, Cinnamon), les versions plus
anciennes ou plus récentes de ces systèmes, les processeurs ARM. Les commandes ont répondu « oui » toutes seules : tu
verras une question de plus. Si tu essaies, [raconte-nous](https://github.com/LinuxAPerte/brume/issues/new/choose).

Le détail, pour les curieux et les développeurs, est dans [linux-internals.md](linux-internals.md) (en anglais).
