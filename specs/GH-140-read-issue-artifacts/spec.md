# GH-140 — Lire les maquettes et documents GitHub

Branche `meloetta/GH-140` · 2026-12-24 · Prêt pour planification

## User Scenarios & Testing
### US1 — Lire une maquette (P1)
Lorsqu’une issue, un commentaire ou une revue référence une maquette HTML autorisée,
l’agent retrouve son texte intact dans le répertoire des pièces correspondant, sans rendu.
### US2 — Retrouver les documents d’une issue (P1)
Avec Issues ou Projects, une tentative expose la maquette intégrée, le document générique
et le plan sous trois chemins distincts même en cas d’homonymie.
### Edge Cases
Une panne laisse les autres fichiers lisibles. Un lien externe ou un contenu binaire est ignoré.

## Requirements
### Functional Requirements
- FR-001 Accepter .html et .htm avec les mêmes restrictions de provenance et de texte.
- FR-002 Lire uniquement à la préparation les corps embedded_html, generic et plan, ignorer link et les types inconnus.
- FR-003 Assainir et indexer les noms, confiner les écritures hors Git sans suivre de lien symbolique et garder les secrets sur l’hôte.
- FR-004 Borner la lecture dans le temps et en volume, signaler les erreurs sans interrompre la tentative.
### Key Entities
Une pièce associe nom, format, état et chemin local au document de l’issue.
## Success Criteria
- SC-001 Les deux parcours restituent les trois documents valides sans exécution ni téléchargement de lien d’artifact.
- SC-002 Au plus 8 téléchargements et 16 entrées, 5 Mio par fichier, texte UTF-8 sans nul. Aucune perte de pièce existante en cas de panne.
## Assumptions
Le corps et les commentaires sont prioritaires. Une seule page d’artifacts est consultée.
Symphony §§11.2, 11.5 et 15 encadrent la lecture et le confinement.
