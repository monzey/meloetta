# Modèle de données — GH-46

## Demande de publication

- `commit` requis, SHA complet de HEAD en 40 caractères hexadécimaux minuscules.
- `title` facultatif, chaîne non blanche sur une seule ligne, 200 caractères Unicode au maximum.
- `body` facultatif, chaîne Markdown non blanche de 8 000 caractères Unicode au maximum.
- `summary` et `checks` historiques, chacun une chaîne non blanche de 4 000 caractères Unicode au maximum.
- Fournir exactement `body` ou la paire `summary` et `checks`. Si un champ est fourni, sa valeur doit être du type déclaré.
- `draft` booléen facultatif, avec les règles de publication existantes.

## Description publiée

Le bloc suivi contient lien du ticket, SHA, statut de validation et texte éditorial. Les notes humaines relues avant et après ce bloc appartiennent à la description existante. Une révision actualise les champs modifiés de la même PR.
