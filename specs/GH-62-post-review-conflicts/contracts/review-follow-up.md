# Contrat — Suivi après remise en revue

Le suivi utilise la configuration existante de publication et de remise. Les PR dans le périmètre sont recherchées périodiquement. Seule une PR confirmée en conflit sur la révision Meloetta de la copie propriétaire peut entraîner une réactivation.

Le ticket conserve ses autres conditions de routage et de dépendances. Une relance en cours ou une révision en cours réserve le ticket. Après synchronisation, la réactivation convertit la PR en brouillon et rétablit le label configuré. La même PR et le nouveau SHA parcourent ensuite la publication et la remise en revue existantes. Une réponse temporairement indisponible entraîne un nouveau contrôle.
