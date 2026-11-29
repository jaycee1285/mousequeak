{
  description = "mousequeak — Logitech G305 terminal configurator";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = "mousequeak";
        version = "0.1.0";
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./crates
            ./LICENSE
            ./THIRD_PARTY_NOTICES.md
            ./packaging
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        cargoBuildFlags = [ "-p" "mousequeak-tui" ];
        cargoTestFlags = [ "--workspace" ];

        postInstall = ''
          install -Dm644 packaging/70-mousequeak.rules \
            $out/lib/udev/rules.d/70-mousequeak.rules
          install -Dm644 LICENSE $out/share/licenses/mousequeak/LICENSE
          install -Dm644 THIRD_PARTY_NOTICES.md \
            $out/share/licenses/mousequeak/THIRD_PARTY_NOTICES.md
        '';

        meta = {
          description = "Logitech G305 DPI and host button remapping in a terminal";
          license = pkgs.lib.licenses.mit;
          mainProgram = "mousequeak";
          platforms = [ system ];
        };
      };

      apps.${system}.default = {
        type = "app";
        program = "${self.packages.${system}.default}/bin/mousequeak";
      };

      # John's NixOS user already belongs to input. Keep runtime access in udev
      # so replacing/replugging the receiver needs no test-launcher ACL grants.
      nixosModules.default = { pkgs, ... }: {
        boot.kernelModules = [ "uinput" ];
        services.udev.packages = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
      };

      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [ cargo rustc rustfmt clippy pkg-config ];
      };
    };
}
