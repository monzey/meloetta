# Implementation Plan — GH-109

## Summary
Déclencher la proposition depuis Meloetta et laisser à Bonsly la validation et la fusion.

## Technical Context
Runner Ubuntu, actions checkout et install-nix déjà utilisées, épinglées par SHA.
Python standard pilote Nix et contrôle les fichiers. Le contrôle du lock
compare les fermetures des entrées racine. create-pull-request v8.1.4,
épinglée par SHA, gère la branche et la PR inter-dépôts.
Les tests locaux simulent Nix sans réseau.

## Constitution Check
Avant et après conception, I–IV restent inchangés (CI externe, aucun adaptateur,
service Rust ou environnement modifié). V est couvert par tests de succès et
d'échec. Le README précise les droits et la reprise.

## Project Structure
Phase 0 dans research.md. Phase 1 dans data-model.md, contracts/ et quickstart.md.
Livrer .github/workflows/bump-bonsly.yml, le script .github/scripts/bump-bonsly.py,
tests/test_bump_bonsly.py et README.md.
