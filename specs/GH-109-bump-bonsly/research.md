# Choix
Une branche par tag isole les reprises de versions différentes. Une branche
unique écraserait les propositions précédentes. La comparaison protège la
fermeture des entrées racine autres que Meloetta, donc `bonsly-private` et
les suivis (`follows`), tout en acceptant la fermeture propre de Meloetta
que `nix flake update` réécrit. La forme `github:monzey/meloetta/<tag>` et
les URL `?ref=refs/tags/v...` sont réécrites vers `?ref=refs/tags/<tag>`.
Prévoir HTTPS et les URL Git SSH via une réécriture Git temporaire pour
utiliser le même accès dédié.
