# Atelier3D

Atelier3D est un logiciel local et gratuit de création 3D : **texte ou image → image → modèle 3D**, avec retouches, exports et animations. Il est écrit en Rust et se pilote dans le navigateur (http://localhost:3003).

Tout reste sur votre ordinateur. Pas d'abonnement, pas de clé API obligatoire.

## 1. Pourquoi ce logiciel existe

Les plateformes de 3D par IA font payer un abonnement chaque mois et gardent les modèles sur leurs serveurs. Atelier3D fait le même chemin (texte ou image → image → modèle 3D) avec des briques gratuites, sans clé, et les fichiers restent chez vous.

Il est fait pour les petits développeurs, les étudiants, les associations et toutes les personnes qui n'ont pas le budget pour ces grosses plateformes. C'est un projet jeune, publié en GPL-3.0 : chacun peut le lire, l'améliorer et le partager.

Honnêteté avant tout : ce qui a été **testé** ici, ce qui est **écrit mais pas encore lancé** (faute de carte graphique ou de clé), et ce qui **reste à coder** sont séparés dans les parties 2 et 3.

## 2. Ce que le logiciel sait faire

### Testé et vérifié

- **Interface web en français** : modèle 3D à gauche, image (générée ou importée) à droite, un projet par objet, projets conservés sur disque.
- **Texte → image réelle** avec **AI Horde** : gratuit, sans clé, anonyme (clé `0000000000`), file d'attente de 10 à 30 minutes.
- **Importer une image** PNG ou JPEG (20 Mo maximum) depuis l'interface, la ligne de commande ou l'API. Le JPEG est converti en PNG ; l'image doit montrer l'objet complet.
- **Image → vrai modèle 3D** avec **TripoSR sur processeur** : 128 ou 256 pixels, 40 à 80 s, 20 000 à 50 000 faces, couleurs par sommet, dans un fichier GLB.
- **Retouches avec [Sculta](https://github.com/wrong-nebula/sculta)** (v0.4.7, GPL-3.0, sans GPU) :
  - 10 préréglages : alléger, très léger, remesh fin, socle rond, coupe, agrandir, scène, finitions céramique, métal, plastique ;
  - script Sculta-Pipe modifiable (exemple : `load("model.glb") | decimate(ratio=0.2)`) ;
  - formats de sortie : GLB, STL, STEP, 3MF, OBJ, plan SVG, aperçu PNG 4 vues.
- **Animation** : GIF de rotation (24 images rendues par Sculta, ~30 à 50 s) et GLB animé avec une animation glTF de rotation 360° (6 s), lue automatiquement par le lecteur 3D.
- **Ligne de commande** : `atelier3d serve`, `run`, `doctor`, `list`.
- **Paquet d'installation Linux** (binaires précompilés) et **exécutable Windows précompilé** (`bin/windows/atelier3d.exe`, compilé pour Windows x64, pas encore essayé sur une vraie machine Windows). Les scripts Windows (`install.ps1`, `start.bat`, `setup_triposr.ps1`) n'ont pas encore été exécutés sur Windows.

### Écrit, mais pas encore lancé ici

Ces moteurs sont codés et configurés par variables `ATELIER_*`, mais n'ont pas pu être testés dans notre environnement (pas de carte graphique, pas de clé) :

| Rôle | Backend | Ce qu'il faut |
| --- | --- | --- |
| Image | `cloudflare` | compte Cloudflare Workers AI (palier gratuit) |
| Image | `mold` | `mold` local (FLUX, Qwen-Image…), carte graphique |
| Texte | `openai` | tout point d'accès compatible OpenAI (Groq, OpenRouter, Ollama local…) |
| 3D | `trellis` | `trellis-server` (TRELLIS.2 de Microsoft), carte NVIDIA 16 Go ou plus |
| 3D | `mold` | Hunyuan3D 2.0 mini via `mold`, carte graphique |

Sans réglage, le logiciel démarre en **mode démo** (`mock`) : image de test et cube de test. Les lanceurs `start.sh` / `start.bat` choisissent déjà `horde` pour l'image, `triposr` pour la 3D et `mock` pour le texte.

### Démarrage rapide

```bash
# Linux : paquet ou dépôt
chmod +x install.sh start.sh setup_triposr.sh
./install.sh
./setup_triposr.sh            # optionnel : moteur 3D sur processeur (~3,2 Go)
~/.local/bin/atelier3d-start  # ouvrir http://localhost:3003
```

```powershell
# Windows (PowerShell dans le dossier)
powershell -ExecutionPolicy Bypass -File .\install.ps1
powershell -ExecutionPolicy Bypass -File "$env:LOCALAPPDATA\Atelier3D\setup_triposr.ps1"  # optionnel
```

Détails, variables et dépannage : [INSTALLATION.md](INSTALLATION.md).

## 3. Ce qui reste à ajouter

Classé par ordre d'importance à nos yeux :

1. **La vraie qualité 3D.** Brancher et tester `trellis` (TRELLIS.2, 1024 px, textures, ~20 min sur GPU) à la place de TripoSR, qui reste un secours processeur de basse résolution.
2. **Tester les moteurs avec clé ou GPU** : `mold`, `cloudflare`, `openai`. Ils sont écrits mais jamais lancés.
3. **La sculpture à la souris** : tirer, lisser, gonfler une forme directement dans l'interface. Aujourd'hui on retouche par préréglages et scripts.
4. **Textures PBR en image** : relief (normal), rugosité, métal peints. Aujourd'hui seuls couleur, métal et rugosité uniformes existent.
5. **Texte → 3D direct**, sans passer par une image.
6. **Squelette (rig) et animations de personnage** (marcher, sauter…). Aujourd'hui seule la rotation 360° existe.
7. **Vidéo par IA**.
8. **Valider Windows sur une vraie machine** : l'exécutable `atelier3d.exe` est compilé, mais les scripts Windows et le lancement n'ont jamais été essayés sur Windows.

## 4. Appel à testeurs et retours

**Ce logiciel a besoin d'être essayé sur du vrai matériel.** Nous n'avons pas de carte graphique ici, donc la partie la plus prometteuse (TRELLIS.2, Hunyuan3D) n'a jamais tourné.

Vous pouvez aider si vous avez :

- une **carte NVIDIA de 16 Go de VRAM ou plus** (TRELLIS.2, Hunyuan3D via `mold`) ;
- une **carte graphique de 24 Go** (pour les modèles les plus lourds) ;
- ou simplement un PC récent, même sans GPU, pour tester TripoSR et AI Horde ;
- ou une **clé gratuite Cloudflare Workers AI** / un accès compatible OpenAI.

Ce qui nous aide le plus :

1. **Tester** : installer, lancer, générer un animal ou un objet, essayer les retouches Sculta, le GIF et le GLB animé.
2. **Ouvrir une Issue** ([onglet Issues](../../issues)) pour dire ce qui marche, ce qui casse, ce qui est lent ou laid. Précisez votre système, votre carte graphique, le backend utilisé et joignez une capture si possible.
3. **Proposer du code** : choisissez un point de la liste « Ce qui reste à ajouter », ouvrez une Issue pour en parler, puis une Pull Request. Même petit, c'est utile.

Les retours reçus seront résumés ici pour guider la suite du développement. Merci d'avance : c'est ce qui fera passer ce projet de prototype à outil vraiment utile.

## Licence

GPL-3.0 (voir [LICENSE](LICENSE)). Sculta (GPL-3.0) est utilisé comme moteur de retouche ; TripoSR (MIT) est téléchargé séparément par `setup_triposr`.
