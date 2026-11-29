{ pkgs ? import <nixpkgs> {} }:

let
  runtimeLibs = import /home/john/repos/config/lib/runtime-libs.nix { inherit pkgs; };
in
pkgs.mkShell {
  packages = with pkgs; [
    cargo
    rustc
    rustfmt
    clippy
    pkg-config
  ];

  buildInputs = runtimeLibs.cli;
}
