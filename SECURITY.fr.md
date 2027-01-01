<div align="right">

[Read this page in English](SECURITY.md)

</div>

# Sécurité

![Un trait de brume bleu](docs/images/readme/strip.png)

Brume est une version d'essai. **Ne l'utilise pas pour ta banque ni pour tes comptes importants.**

## Tu as trouvé une faille

**Ne l'écris pas dans un ticket public.** Quelqu'un pourrait s'en servir avant qu'elle soit fermée.

1. Ouvre le [formulaire privé](https://github.com/LinuxAPerte/brume/security/advisories/new). Seule la personne qui s'occupe
   de Brume le lit. Il faut un compte GitHub.
2. Dis quelle version de Brume et quel système tu utilises.
3. Donne les étapes, une par une, et ce qu'un attaquant y gagne.

Essaie seulement sur ton propre ordinateur, avec de faux comptes et de faux mots de passe. N'envoie jamais de vrai virus.

Brume est un projet personnel, fait sur du temps libre : aucun délai n'est promis, et il n'y a pas de récompense. Tu auras une
réponse, et ton nom dans les notes de la version si tu le veux. Seule la dernière version reçoit des corrections.

## Ce qui compte le plus

- Une page qui commande l'interface de Brume, ou qui lit ce que tu y tapes.
- Une fausse adresse, ou un faux cadenas, dans la barre d'adresse.
- Un fichier ouvert ou un programme lancé sans ton accord.
- Une connexion qui passe à côté du mode Mullvad.
- Un pisteur des listes qui est joint alors que le bloqueur est allumé.
- Des données d'un site qui restent après la fermeture de Brume.
- Une nouvelle version que Brume installe sans ton clic, ou que notre clé n'a pas signée.

## Ce que nous savons déjà

Pas besoin de signaler ceci. C'est encore ouvert, ou c'est un choix.

| Limite | Où |
| --- | --- |
| De rares chemins mènent encore à un pisteur des listes : le moteur ne les montre pas à Brume | Windows |
| Un site décidé peut cacher assez bien ce que tu tapes pour l'envoyer à un autre | Windows |
| Ce que tu tapes n'est pas retenu du tout | Linux |
| L'ancienne page peut rester à l'écran environ une seconde pendant que la nouvelle arrive | Windows et Linux |
| Une page qui se bloque exprès peut rester à l'écran sous la nouvelle adresse. Elle ne lit pas tes touches, mais ce qu'elle affiche peut tromper | Linux |
| Des lettres tapées derrière `Ctrl+L` pendant l'ouverture de la fenêtre peuvent se perdre. Aucune n'est allée à la page sur 652 mots d'essai | Windows |
| Des lettres tapées avant que la recherche `Ctrl+K` soit affichée peuvent aller à la page | Linux |
| Un site d'appels peut voir ton adresse sur Internet, sauf avec le mode Mullvad | Windows et Linux |
| Une extension que tu ajoutes voit les pages que sa carte annonce, et peut envoyer ce qu'elle y lit. Le bloqueur n'arrête pas ce qu'une extension envoie d'elle-même, traceurs compris. Personne ne répond de son fichier, et Brume ne vérifie pas ce qu'elle fait. Brume ne cherche pas ses nouvelles versions : une faille corrigée par son auteur reste tant que tu n'ajoutes pas le nouveau fichier. Ses réglages restent sur le disque, parfois avec des adresses de sites | Windows |
| Refuser le suivi est une demande faite aux sites. Le bloqueur arrête les pisteurs, pas elle | Windows |
| SmartScreen est coupé, pour que Microsoft ne reçoive pas tes adresses. Une liste de faux sites, comparée sur ton ordinateur, prend une partie de sa place : elle ne les connaît pas tous, ne regarde pas les cadres dans une page, et arrive quelques secondes après le tout premier démarrage. Une telle page n'est jamais montrée, mais sur un ordinateur très chargé, le moteur peut la demander avant d'entendre le refus : le site apprend alors que quelqu'un est venu | Windows |
| Les données des sites sont sur le disque tant que Brume est ouvert. Elles sont ensuite supprimées, pas réécrites | Windows |
| Après un arrêt brutal, ou si Windows est éteint pendant que Brume est ouvert, les données des sites et les adresses chiffrées des onglets restent sur le disque jusqu'au prochain démarrage de Brume. Il efface les données avant d'ouvrir quoi que ce soit ; s'il est arrêté à ce moment précis, le démarrage suivant continue. Avec « Rouvrir mes onglets au démarrage », éteint au départ, les adresses chiffrées restent aussi après une fermeture normale | Windows |
| Un autre programme qui tourne sous ton compte peut lire ce que Brume garde | Windows et Linux |
| Quelqu'un qui prendrait la clé qui signe les versions, et notre compte GitHub, pourrait proposer une fausse version à tous. La clé n'est jamais sur GitHub | Windows |
| Le mode Mullvad fait confiance à tout proxy qui répond à l'adresse choisie | Windows et Linux |
| `--remote-debugging-port` donne le navigateur aux programmes de l'ordinateur. L'option est éteinte, et ne sert qu'aux essais | Windows |
| `--native` est une interface qui n'est pas finie. Elle est éteinte | Windows et Linux |
| Après une mise à jour, Brume peut mettre plus d'une minute à redémarrer | Windows |

## Comment une nouvelle version est vérifiée

Chaque version vient avec une description, `update.json` : son numéro, la taille et l'empreinte SHA-256 de chaque fichier. Elle est
signée, au format de [minisign](https://jedisct1.github.io/minisign/), avec une clé qui n'est pas sur GitHub, et Brume n'en connaît que la moitié publique, `src/updates/brume.pub`. Brume refuse une
signature fausse, un fichier différent de sa description, une version qui n'est pas plus récente, et une adresse hors de GitHub.
L'installateur n'est pas téléchargé avant ton clic, et il est vérifié encore une fois juste avant d'être lancé, sans qu'un autre
programme puisse le changer entre les deux.

## Ce qui n'est pas entre nos mains

Le moteur qui affiche les pages n'est pas de nous. Une faille dans ce moteur se signale à
[Microsoft](https://msrc.microsoft.com) pour WebView2, ou à [WebKitGTK](https://webkitgtk.org/security.html). Windows ou ton
système Linux le met à jour : installe ces mises à jour.
