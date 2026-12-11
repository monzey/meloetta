# Vérifier la reprise

Depuis la racine du dépôt, exécuter cette sélection dans devenv quand il est disponible.

```sh
devenv shell cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Le workflow `nix.yml` exécute la suite complète, dont `github_contract`.

Les fixtures utilisent un tracker local, de vraies copies Git et un agent contrôlé par le test. Les scénarios `restart_` vérifient les échéances futures et échues, l’indisponibilité pour quota au premier cycle, l’évolution des tickets et de leur périmètre, l’apparition d’un bloqueur, la lecture partielle de l’état, la copie d’une tentative interrompue et le suivi de la même publication. L’état est régénéré lors des transitions observées par les tests. Voir le [contrat d’exploitation](contracts/recovery.md) pour son emplacement et ses garanties.
