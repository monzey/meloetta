{ pkgs, ... }:
{
  languages.rust.enable = true;
  packages = [ pkgs.git pkgs.bash pkgs.nodejs_22 ];
}
