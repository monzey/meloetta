# Implementation Plan — GH-131
## Summary
Réunir les tickets dans une projection locale, ajouter l’inspecteur, sécuriser les actions et intégrer la télémétrie.
## Technical Context
SolidJS et Vite existants, état éphémère, sélection par identifiant stable, tests Node et Playwright.
## Constitution Check
Avant et après conception, §13.7 respecté. Service Rust, adaptateurs et API inchangés, aucune dépendance ajoutée. Validation avec devenv, Cargo hors sockets localement et suite complète en CI. Guide dashboard.
## Project Structure
Phase 0 dans research.md, phase 1 dans data-model.md, contracts/ et quickstart.md. Vue dans dashboard/src, parcours navigateur dans dashboard/e2e.
