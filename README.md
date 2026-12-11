# BatteryCheck

L'état de santé de la batterie d'un portable, en un clic. Application de bureau native, locale et légère (Windows, macOS, Linux). Aucune connexion réseau, aucun droit administrateur.

Conçu par **Harouna** · v1.0.0 · Licence MIT

**[Télécharger BatteryCheck](https://harounambaye.github.io/BatteryCheck/)** · [Toutes les versions](https://github.com/harounambaye/BatteryCheck/releases) · [Signaler un problème](https://github.com/harounambaye/BatteryCheck/issues)

![BatteryCheck](docs/assets/resultat.png)

## Utiliser sur un autre ordinateur (Windows 10 / 11)

Un seul fichier suffit : `BatteryCheck.exe` (environ 7 Mo). Rien à installer.

1. Copiez `BatteryCheck.exe` sur l'autre PC (clé USB, e-mail, partage réseau…).
2. Double-cliquez dessus.
3. Au premier lancement, Windows peut afficher « Windows a protégé votre ordinateur » (l'application n'est pas signée) : cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. Ce message n'apparaît qu'une fois.

Cliquez sur **Analyser ma batterie** (ou appuyez sur Entrée) : le verdict s'affiche en moins de 3 secondes.

L'exécutable embarque tout ce dont il a besoin (y compris le runtime C++ de Microsoft) : il fonctionne sur un Windows « neuf ». Chaque PC garde son propre historique.

- macOS : `BatteryCheck.app` (à compiler sur un Mac, voir plus bas)
- Linux : `./BatteryCheck` (à compiler sur Linux)

## Compiler

Prérequis : [Rust](https://rustup.rs) stable (1.85 ou plus, édition 2024).
- Windows : outils de compilation C++ de Visual Studio (MSVC).
- Linux : `sudo apt install libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev`

```sh
cargo build --release      # exécutable : target/release/BatteryCheck.exe
cargo test                 # tests unitaires des règles de calcul (calc.rs)
```

Application macOS : `cargo install cargo-bundle`, puis `cargo bundle --release`.

## Où se trouve l'historique

Chaque analyse est enregistrée automatiquement dans un petit fichier JSON (quelques Ko). Pour qu'il ne grossisse pas :

- **une seule mesure par jour** est gardée : relancer l'analyse plusieurs fois remplace la mesure du jour ;
- les mesures de **plus de 2 ans** sont supprimées automatiquement ;
- le bouton **Effacer l'historique** (écran Historique, double clic de confirmation) vide tout.

Emplacement :

| Système | Emplacement |
|---|---|
| Windows | `%APPDATA%\BatteryCheck\data\history.json` |
| macOS | `~/Library/Application Support/BatteryCheck/history.json` |
| Linux | `~/.local/share/batterycheck/history.json` |

Si ce fichier est illisible, il est renommé en `history.json.bak` et un nouvel historique démarre. Supprimer le dossier `BatteryCheck` revient au même que le bouton d'effacement.

## Organisation du code

| Fichier | Contenu |
|---|---|
| `src/main.rs` | Fenêtre, écrans (accueil, analyse, résultat, historique), thème |
| `src/battery.rs` | Lecture des données (`starship-battery`) et addition des batteries |
| `src/calc.rs` | Santé, verdict, autonomies, projection, conseils, résumé (sans dépendance système) |
| `src/history.rs` | Lecture et écriture du fichier JSON |
| `src/ui.rs` | Jauge, cartes, barres d'autonomie, courbe, détails |
| `src/texts.rs` | Tous les textes affichés (traduction future) |
| `src/icon.rs` | Logo dessiné par le code (fenêtre et icône de l'exécutable) |
| `build.rs` | Intègre l'icône et l'auteur dans l'exécutable Windows |

## Publier une nouvelle version

1. Changez `version` dans `Cargo.toml` (par exemple `1.1.0`) et committez.
2. `git tag v1.1.0` puis `git push origin main --tags`.

GitHub compile alors automatiquement Windows, macOS et Linux, et publie les fichiers dans *Releases*. Le bouton de la page de téléchargement pointe toujours vers la dernière version.

Les consommations par usage (7, 10, 20, 40 W) sont dans la constante `USAGE_WATTS` de `calc.rs`, et la durée de vie de référence (500 cycles) dans `REFERENCE_CYCLES`.
