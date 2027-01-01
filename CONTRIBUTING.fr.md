<div align="right">

[Read this page in English](CONTRIBUTING.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/contribute-fr-dark.png">
  <img src="docs/images/readme/contribute-fr.png" width="100%" alt="Viens contribuer. Code, tests, traductions, idées. Un graphique en carrés bleus qui monte, avec un carré orange : Toi.">
</picture>

# Aider Brume

Merci d'être là. Pas besoin de savoir programmer : un problème bien raconté aide autant que du code.

## Qui décide

Une seule personne s'occupe de Brume, sur son temps libre, et elle est la seule à pouvoir modifier le projet. Tu proposes,
elle lit, et elle accepte ou non. Une réponse peut prendre plusieurs jours. Un refus vise le changement, jamais toi.

## Signaler un problème

Regarde d'abord les [tickets ouverts](https://github.com/LinuxAPerte/brume/issues) : quelqu'un l'a peut-être déjà écrit.
Sinon, [ouvres-en un](https://github.com/LinuxAPerte/brume/issues/new/choose) avec :

1. ce que tu as fait, étape par étape ;
2. ce que tu attendais ;
3. ce qui s'est passé, avec une image si elle aide ;
4. ton système et la version de Brume. Sous Linux, `brume --report` les donne.

Cache ton adresse e-mail, ton nom et tes sites privés sur les images.

**Une faille de sécurité ne va jamais dans un ticket.** Suis [SECURITY.fr.md](SECURITY.fr.md).

Tu peux écrire en français ou en anglais.

## Proposer une idée

Même endroit. Raconte ce qui te gêne aujourd'hui, plutôt que le bouton que tu ajouterais : il y a peut-être plus simple.

## Traduire

Brume parle français et anglais. Les textes sont dans [`ui/texts`](ui/texts), et ceux de l'installateur dans
[`installer/src/screens`](installer/src/screens). Pour corriger une phrase, change-la là et propose-la. Pour une nouvelle
langue, ouvre d'abord un ticket : quelques endroits du code doivent l'apprendre.

## Dessiner

Une idée, un geste, un verbe : les couleurs, le trait et le logo sont expliqués dans la [charte](docs/identite/CHARTE.md).
Montre un essai dans un ticket avant de tout dessiner. Les images de cette page se refont avec `scripts/readme/draw.py`.

![Un trait de brume bleu](docs/images/readme/strip.png)

## Envoyer du code

Pour plus que quelques lignes, ouvre un ticket avant de commencer. Tu ne travailleras pas pour rien.

**1. Copie le projet.** Le bouton « Fork » de GitHub fait une copie qui t'appartient.

**2. Construis-le.**

Sous Windows, avec [Rust](https://rustup.rs) 1.92 ou plus récent et les outils C++ de Visual Studio :

```powershell
cargo build --release
target\release\brume.exe
```

Sous Ubuntu 24.04, avec Rust 1.92 ou plus récent :

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libwebkitgtk-6.0-dev bubblewrap xdg-dbus-proxy
cargo build --release --locked --bin brume
target/release/brume
```

**3. Fais ton changement.** [docs/development.md](docs/development.md) (en anglais) explique comment le projet est rangé.

**4. Vérifie-le.**

Sous Windows :

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --test browser downloads::
```

La dernière ligne lance les essais qui touchent à ton changement : mets leur nom à la place de `downloads::`. La série complète passe
une fois, avant de publier une version.

Quelques essais échouent de temps en temps, et c'est connu : ils sont dans [la liste de ce qui reste à
faire](docs/roadmap.md#to-help). Tout autre essai rouge vient du changement.

Sous Linux, les essais demandent `xvfb openbox xdotool dbus`, et seuls ceux-ci marchent :

```sh
cargo fmt --all --check
cargo clippy --locked --bin brume --test linux -- -D warnings
cargo test --locked --bin brume
cargo test --locked --test linux -- --test-threads=3
```

Les essais ouvrent le vrai navigateur, avec son propre dossier de données et ses propres sites, sur ton ordinateur. Les
tiens ne sont pas touchés.

**5. Propose-le.** Envoie-le dans ta copie, puis ouvre une « pull request ». Dis ce qui change pour l'utilisateur, et
comment tu l'as essayé.

### Les règles

Le code, ses commentaires et les messages de commit sont en anglais.

- Un changement par pull request, avec de petits commits au format [Conventional Commits](https://www.conventionalcommits.org).
- Un changement de comportement vient avec un essai. On n'affaiblit jamais un essai pour le faire passer.
- 500 lignes au plus par fichier, et une seule responsabilité par fichier.
- Un commentaire donne une raison, une limite ou un contournement, pas ce que le code dit déjà.
- `unsafe` reste dans `src/engine`, `src/platform`, `installer/src/platform` et les outils des essais, avec un commentaire
  `SAFETY`.
- Hors de `src/engine` et `src/platform`, `src` ne nomme ni le moteur ni le système : chacun a son dossier, avec les mêmes
  fonctions.
- Une erreur que l'utilisateur peut rencontrer s'affiche avec un message clair. Pas de `unwrap()` là.
- Une nouvelle connexion faite par le navigateur lui-même est décrite dans [docs/network.md](docs/network.md), et peut être
  coupée.
- Les adresses visitées ne sont jamais écrites dans un journal.
- Un nouveau texte existe en anglais et en français.
- Pas de code sous GPL ni AGPL. Dis d'où vient le code repris et garde sa mention.

En contribuant, tu acceptes que ton travail soit distribué sous la [Mozilla Public License 2.0](LICENSE).
