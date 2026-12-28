# Préparer une release de Ritsu Rust

Depuis la racine du dépôt, ouvrir PowerShell 7.3 ou ultérieur. Les scripts lisent la version du client dans Cargo.toml via Cargo. Ils ne créent aucun tag et ne déclenchent aucune GitHub Action.

## Répéter en local sur Windows

Installer Rust stable MSVC, les outils C++ de Visual Studio, le SDK Windows et le SDK .NET 10. Le script Windows installe Velopack depuis NuGet si nécessaire. Pour utiliser un exécutable existant, passer `-Vpk <chemin>`.

```powershell
./Package.ps1 -Plan
./Package.ps1 -Platforms win-x64
./Package.ps1 -Platforms linux-x64
./Package.ps1 -SkipPublish
```

Les deux commandes de compilation peuvent être remplacées par une seule, `./Package.ps1 -Platforms win-x64,linux-x64`. Le résultat se trouve dans `artifacts/trial-X.Y.Z/<plateforme>`. Pour recommencer sans écraser un essai, passer par exemple `-ReleaseDirectory ./artifacts/essai-2` à chaque étape. Avec `-SkipPublish`, Package relit les paquets déjà signés et régénère l’aperçu sans recompiler ni signer. Préciser les mêmes plateformes si un seul canal existe.

Linux x64 utilise Ubuntu-24.04 dans WSL par défaut. Prévoir Rust, Python 3.11+, .NET 10, ALSA de développement, squashfs-tools et vpk dans le PATH de la distribution. Utiliser `-Distribution` pour changer de distribution ou `-LinuxTools` pour le répertoire Linux des outils préinstallés décrit dans [les prérequis](../docs/local-packages.md).

Pour exécuter les étapes séparément sur un dossier neuf, utiliser les commandes suivantes.

```powershell
./Build-Release.ps1 -Local -Platforms win-x64,linux-x64
./Sign-Release.ps1 -Local
./Sign-Release.ps1 -Local -VerifyOnly
./Publish-Release.ps1 -Local
```

Sur la machine de compilation, `./Verify.ps1 -Local` vérifie le canal natif et lance les tests Rust de mise à jour avec son paquet signé. Pour vérifier une version de distribution, retirer `-Local`. La commande `./tools/test-release.ps1` teste les refus sur des fichiers temporaires.

Le compte Windows conserve une clé RSA de test dans CNG. Les paquets de test peuvent afficher un avertissement Windows. Ne pas les distribuer. Le passage à la clé définitive nécessite une nouvelle installation de confiance.

## Préparer une version distribuable

1. Choisir la version stable dans `[workspace.package]`, synchroniser Cargo.lock et renseigner la section correspondante de CHANGELOG.md.
2. Une seule fois, si aucune paire officielle n’existe, créer la paire RSA sur le poste de signature avec `./New-RitsuUpdateKey.ps1 -PrivateKeyPath "$HOME/keys/ritsu-rust.key.pem"`. Sauvegarder la clé privée hors du dépôt. Seul `tools/ritsu-update.pub.pem` doit être partagé avec les autres postes de compilation. Réutiliser la même paire entre versions.
3. Configurer la commande Authenticode de Windows dans `$env:RITSU_SIGN_TEMPLATE`. Elle doit contenir `{{file}}` à l’emplacement du fichier à signer. La signature du catalogue de mise à jour est distincte.

```powershell
./Build-Release.ps1 -Platforms win-x64,linux-x64 -WindowsSignTemplate $env:RITSU_SIGN_TEMPLATE
./Sign-Release.ps1 -PrivateKeyPath "$HOME/keys/ritsu-rust.key.pem"
./Sign-Release.ps1 -VerifyOnly
./Publish-Release.ps1
```

Sans certificat Authenticode, comme pour les versions 0.5.0 à 0.5.2 Windows x64, utiliser `./Build-Release.ps1 -Platforms win-x64 -WithoutAuthenticode` à la place de la première commande. Windows peut afficher un éditeur inconnu. La signature RSA du catalogue reste obligatoire.

Pour ajouter des plateformes, terminer toutes les compilations avant de signer. Les canaux prévus sont win-x64, win-arm64, linux-x64, linux-arm64, osx-x64 et osx-arm64. Utiliser une machine et des dépendances adaptées à chaque cible. Sur Mac, lancer par exemple `./Build-Release.ps1 -Platforms osx-arm64` avec la même version et la même clé publique. Rapatrier le dossier complet de chaque canal sous `artifacts/release-X.Y.Z/`, y compris build.json. La signature Apple et la notarisation restent à intégrer et à vérifier avant toute distribution macOS. ARM et macOS restent à valider.

La signature RSA SHA-256 couvre les octets exacts du catalogue JSON Velopack, qui contient le nom, la taille et le SHA-256 du paquet complet. Les scripts vérifient également les fichiers .sha256. Toute modification du paquet nécessite de régénérer le catalogue puis de signer à nouveau. Vérifier la mise à niveau et le redémarrage sur une installation jetable.

## Contrôler le brouillon

Sans option, `./Publish-Release.ps1` vérifie les canaux présents, extrait les notes du changelog et affiche les pièces jointes sans contacter GitHub. Vérifier que la liste couvre toutes les plateformes distribuées. Seuls les téléchargements destinés aux joueurs sont joints à la release. Les fichiers .sha256 restent locaux.

## Distribuer les mises à jour

Après signature, `./Publish-Updates.ps1 -Platforms win-x64` exporte le catalogue signé et le paquet dans un dossier de préparation local. Passer le même `-ReleaseDirectory` que pour la compilation. L’option `-Push` publie sur la branche indépendante `updates` et rend la mise à jour immédiatement accessible aux clients installés, même si la release est encore en brouillon. Ne l’utiliser qu’après accord de diffusion, avec un tag distant correspondant au commit courant.

Le client vérifie la signature de `windows/x64.json`, puis le SHA-256 du paquet versionné sous `windows/x64/`. Les versions précédentes restent disponibles. Les paquets doivent rester sous 100 Mio et alourdissent les clones qui récupèrent toutes les branches. Pour travailler uniquement sur le code, utiliser `git clone --single-branch --branch main https://github.com/ritsuniverse/ritsu-rust.git`.

## Créer le brouillon

Uniquement après accord, avec GitHub CLI connecté et le tag distant vX.Y.Z déjà présent, `./Publish-Release.ps1 -Draft` crée un brouillon dans `ritsuniverse/ritsu-rust`. Les essais locaux et versions antérieures à 0.5.0 sont refusés. La publication finale reste manuelle.
