{
  lib,
  rustPlatform,
  makeWrapper,
  nodejs_22,
  importNpmLock,
  bash,
  git,
}:

let
  manifest = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
in
rustPlatform.buildRustPackage {
  inherit (manifest) version;
  pname = manifest.name;

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./build.rs
      ./WORKFLOW.md
      ./.github/workflows/release.yml
      ./dashboard/index.html
      ./dashboard/package.json
      ./dashboard/package-lock.json
      ./dashboard/src
      ./dashboard/vite.config.js
      ./src
      ./tests
      ./.specify/scripts/bash
      ./.specify/templates
    ];
  };

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ makeWrapper nodejs_22 importNpmLock.npmConfigHook ];
  nativeCheckInputs = [ bash git ];

  npmRoot = "dashboard";
  npmDeps = importNpmLock { npmRoot = ./dashboard; };

  preBuild = ''
    npm --prefix dashboard run build
  '';

  postPatch = ''
    patchShebangs tests
  '';

  postInstall = ''
    wrapProgram "$out/bin/meloetta" \
      --prefix PATH : ${lib.makeBinPath [ bash git ]}
  '';

  meta = {
    description = "Orchestrate Codex sessions from GitHub issues";
    mainProgram = "meloetta";
    platforms = lib.platforms.linux;
  };
}
