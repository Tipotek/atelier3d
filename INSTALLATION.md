# Installation d'Atelier3D v0.1.0

Atelier3D est un logiciel local : texte ou image → image → modèle 3D (GLB). Il inclut Sculta pour les retouches, les exports (STL, STEP, 3MF, OBJ, SVG) et l'animation de rotation.

## Contenu du dossier

Depuis GitHub, le dossier décompressé s'appelle `atelier3d-main` ; les binaires `bin/linux` et `bin/windows` ne sont que dans les archives de release. Sans binaire, `install.sh` (ou `install.ps1`) compile le programme avec Rust (`cargo`).

```
atelier3d/
  src/ web/ tools/         code source et script TripoSR
  bin/linux/atelier3d      programme précompilé (6,9 Mo, Linux x86_64) — archives
  bin/linux/sculta         moteur de retouche Sculta v0.4.7 (4,1 Mo, Linux x86_64) — archives
  bin/windows/atelier3d.exe  programme précompilé (5,2 Mo, Windows x64) — archives
  install.sh  start.sh     installation et lancement (Linux)
  install.ps1 start.bat    installation et lancement (Windows)
  setup_triposr.sh / .ps1  moteur 3D de secours sur processeur (optionnel, ~3,2 Go)
  INSTALLATION.md          ce fichier
```

## Linux

```bash
cd atelier3d                # ou atelier3d-main depuis GitHub
chmod +x install.sh start.sh setup_triposr.sh
./install.sh                  # installe dans ~/.local (binaire + lanceur)
./setup_triposr.sh            # optionnel : moteur 3D sur processeur (~3,2 Go)
~/.local/bin/atelier3d-start  # puis ouvrir http://localhost:3003
```

`install.sh` copie `atelier3d` et `sculta` dans `~/.local/bin`, le script TripoSR dans `~/.local/share/atelier3d`, et crée le lanceur `atelier3d-start`. Les projets sont enregistrés dans `~/Atelier3D/projects`.

## Windows (PC avec carte graphique)

1. Installer Rust : https://rustup.rs (ou `winget install Rustlang.Rustup`). Inutile si `bin\windows\atelier3d.exe` est présent : le script le copie.
2. Ouvrir PowerShell dans le dossier `atelier3d` :
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\install.ps1
   ```
   Le script installe `atelier3d.exe` (copié depuis `bin\windows`, ou compilé avec le code source), télécharge Sculta pour Windows et crée `%LOCALAPPDATA%\Atelier3D\start.bat`.
3. Optionnel, secours sans GPU :
   ```powershell
   powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Atelier3D\setup_triposr.ps1"
   ```
   Il faut Python 3 installé (python.org, cocher « Add python.exe to PATH »).
4. Double-cliquer sur `start.bat` : le navigateur ouvre http://localhost:3003.

## Réglages au lancement

Le lanceur choisit par défaut :

| Étape | Backend | Remarque |
| --- | --- | --- |
| Texte | `mock` | prompt anglais local, sans clé. `openai` possible (clé). |
| Image | `horde` | AI Horde, gratuit, sans clé ; file d'attente 10 à 30 min. |
| 3D | `triposr` | processeur, sans GPU, ~40 s par modèle. |
| Retouche | Sculta | local, sans GPU. |

Pour utiliser un GPU sur ton PC, définir des variables avant de lancer :

```bash
# Linux / macOS
export ATELIER_MESH_BACKEND=trellis
export ATELIER_TRELLIS_URL=http://127.0.0.1:8080
~/.local/bin/atelier3d-start
```

```bat
:: Windows (invite de commandes)
set ATELIER_MESH_BACKEND=trellis
set ATELIER_TRELLIS_URL=http://127.0.0.1:8080
"%LOCALAPPDATA%\Atelier3D\start.bat"
```

Autres variables : `PORT` (défaut 3003), `ATELIER_TRIPOSR_RES` (48 à 256), `ATELIER_DATA_DIR` (dossier des projets), `ATELIER_PYTHON` (`python3` sous Linux, `python` sous Windows), `ATELIER_SCULTA_BIN`, `ATELIER_IMAGE_BACKEND` (`horde|cloudflare|mold|mock`), `ATELIER_TEXT_BACKEND` (`openai|mock`).

## Vérifier l'installation

```bash
~/.local/bin/atelier3d doctor
```

Doit afficher `sculta : trouve`. `trellis-server : indisponible` est normal sans GPU.

## Désinstaller

- Linux : supprimer `~/.local/bin/atelier3d`, `~/.local/bin/atelier3d-start`, `~/.local/bin/sculta`, `~/.local/share/atelier3d`, et `~/Atelier3D`.
- Windows : supprimer le dossier `%LOCALAPPDATA%\Atelier3D` et `%USERPROFILE%\Atelier3D`.

## Ce qui reste à faire sur le PC avec GPU

- Installer `trellis-server` (TRELLIS.2) et ses modèles, puis choisir `ATELIER_MESH_BACKEND=trellis`. Voir le README et le dépôt de TRELLIS.2.
- Tester `mold` (local) ou `cloudflare` / `openai` (clés). Voir le README.

## Taille sur disque

| Élément | Taille |
| --- | --- |
| Logiciel + Sculta | environ 11 Mo |
| TripoSR (optionnel) | environ 3,2 Go |
| Chaque projet | 2 à 4 Mo |
| `trellis` / `mold` (modèles) | plusieurs Go, non mesurés ici |
