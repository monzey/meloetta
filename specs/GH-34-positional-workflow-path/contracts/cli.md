# Contrat — Sélection du workflow en CLI

```text
meloetta [<workflow-path> | --workflow <path>] [--port <0..65535>]
```

| Arguments | Résultat |
| --- | --- |
| Aucun chemin | Charge `./WORKFLOW.md` depuis le répertoire courant. |
| Un chemin positionnel ou `--workflow <path>` | Charge le fichier indiqué. |
| `--port N` avant ou après le choix du fichier | Applique `N` en priorité sur le port configuré. |
| Deux chemins positionnels ou répétition de `--workflow` | Échec avec un diagnostic de chemins multiples. |
| Chemin positionnel et `--workflow`, dans les deux ordres | Échec avec un diagnostic de conflit entre les syntaxes. |
| Fichier absent, quelle que soit sa sélection | Échec avec le chemin demandé et la cause de l’erreur de lecture. |
| `--help` ou `-h` seuls | Affiche la syntaxe et le chemin par défaut, puis quitte avec succès. |

Un chemin positionnel doit être écrit avec un préfixe `./` si son nom commence
par `-`. L’option `--workflow` lit le chemin dans l’argument qui la suit.
