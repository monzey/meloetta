{
  description = "Meloetta, a Codex orchestrator for GitHub issues";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
    in
    {
      packages = nixpkgs.lib.genAttrs systems (
        system: {
          default = nixpkgs.legacyPackages.${system}.callPackage ./package.nix { };
        }
      );
      checks = nixpkgs.lib.genAttrs systems (system: {
        meloetta = self.packages.${system}.default;
      });
    };
}
