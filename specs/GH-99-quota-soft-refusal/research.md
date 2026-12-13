# Choix GH-99

## Priorité dans un même tour

- **Décision** : un quota explicite l’emporte sur un refus headless du même tour. Une authentification reconnue l’emporte encore sur le quota.
- **Raison** : le ticket ne part en bascule que sur `QuotaExhausted`. Le refus est aujourd’hui retenu en premier, donc Grok ne démarre pas. Le conflit authentification puis quota du contrat actuel doit rester un échec d’authentification.
- **Alternatives** : traiter tout texte de quota comme un quota, y compris dans une erreur d’outil ordinaire (écarté : une erreur d’outil ordinaire doit rester transitoire) ; laisser l’orchestrateur réinterpréter un refus (écarté : la règle de bascule ne doit dépendre que du quota).

## Échéance

- **Décision** : conserver l’échéance déjà analysée (« Resets in … »). Sans durée exploitable, transmettre un quota sans date. Le délai de vérification existant s’applique alors dans l’orchestrateur.
- **Raison** : le ticket demande de ne pas inventer un nouveau délai.
- **Alternative** : imposer une échéance fixe de 2 h 43 (écarté : c’est l’exemple du 13 décembre, pas la règle).

## Soft-refus

- **Décision** : reconnaître « soft-denying » à côté de « soft-denied ».
- **Raison** : le journal du 13 décembre écrit « Print mode: soft-denying tool confirmation ». Le refus d’outil `PERMISSION_DENIED` reste reconnu.
- **Alternative** : ne traiter que `PERMISSION_DENIED` (écarté : le ticket cite aussi le soft-refus textuel).

## Orchestrateur et vues

- **Décision** : ne pas modifier l’orchestrateur ni le tableau de bord. Le résultat `QuotaExhausted` produit déjà `agent_suspended`, `agent_quota_exhausted`, l’agent suspendu et `due_at`.
- **Raison** : le défaut est le classement, pas la bascule. Un refus sans quota continue d’être `antigravity_permission_denied` et ne bascule pas.
- **Alternative** : une règle spéciale dans l’orchestrateur pour ce motif de refus (écarté : elle dupliquerait la connaissance du protocole Antigravity hors de l’adaptateur).
