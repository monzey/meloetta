# Contrat — Sélection du mode et du modèle Antigravity

## Entrée du workflow

```yaml
agent:
  kind: antigravity
antigravity:
  mode: accept-edits
  model: gemini-3.1-pro-high
```

La validation suit les contraintes du [profil](../data-model.md). Le mode local `default` reste accessible par la configuration de la CLI lorsque `antigravity.mode` est omis. Les deux champs sont utilisables pour l’agent principal et l’agent de repli.

## Lancement de la CLI

Les arguments de transport restent `--input-format stream-json --output-format stream-json`. Le processus reçoit `--mode <valeur>` si le mode est configuré et `--model <valeur>` si le modèle est configuré. Chaque nom de drapeau et sa valeur occupent deux arguments distincts. Un champ omis n’ajoute aucun argument.

## Rechargement

Le contrôle de dispatch revalide le workflow. Un profil valide s’applique au prochain lancement ou à la prochaine relance. Un échec de validation bloque le dispatch et laisse la réconciliation utiliser le dernier état valide.
