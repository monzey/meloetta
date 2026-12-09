{ pkgs, ... }:
{
  languages.rust.enable = true;
  packages = [
    pkgs.git
    pkgs.bash
    pkgs.coreutils
    pkgs.bubblewrap
    pkgs.python3
  ];
}
