{
  lib,
  rustPlatform,
  makeWrapper,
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
      ./WORKFLOW.md
      ./src
      ./tests
    ];
  };

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ makeWrapper ];
  nativeCheckInputs = [ bash git ];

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
