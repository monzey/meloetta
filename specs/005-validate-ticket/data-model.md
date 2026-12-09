# Modèle GH-16

- **Configuration de validation** — `command` contient des arguments fixes et commence par un chemin d’exécutable absolu. `timeout_ms` est strictement positif.
- **Demande** — le SHA complet doit être égal au HEAD courant. Le ticket et le chemin de sa copie proviennent de la tentative active.
- **Résultat de validation** — réussite pour le SHA demandé, échec de suite ou empêchement avec motif. Chaque nouvelle exécution annule la réussite précédente.
- **Suspension** — marqueur dans la racine gérée par Meloetta, identifié par la clé de la copie. Le créneau est libéré au terme de la tentative. Seule la reprise explicite efface le marqueur.
