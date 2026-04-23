{
  description = "Holded MCP Server - AI agent bridge to Holded accounting platform";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";
    treefmt-nix = {
      url = "github:numtide/treefmt-nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      treefmt-nix,
      ...
    }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      forEachSystem = nixpkgs.lib.genAttrs supportedSystems;

      mkPkgs =
        system:
        import nixpkgs {
          inherit system;
          overlays = [ self.overlays.default ];
        };
    in
    {
      overlays.default = final: prev: {
        holded-mcp = final.rustPlatform.buildRustPackage {
          name = "holded-mcp";
          src = ./.;

          nativeBuildInputs = [
            final.pkg-config
            final.cmake
            final.perl
          ];

          buildInputs = [
            final.pdfium-binaries
          ];

          PDFIUM_LIB_PATH = "${final.pdfium-binaries}/lib";

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          postFixup = ''
            patchelf --add-rpath ${final.pdfium-binaries}/lib $out/bin/holded-mcp
          '';

          doCheck = true;
        };
      };

      packages = forEachSystem (
        system:
        let
          pkgs = mkPkgs system;
        in
        {
          default = pkgs.holded-mcp;
        }
      );

      devShells = forEachSystem (
        system:
        let
          pkgs = mkPkgs system;
          treefmt = treefmt-nix.lib.evalModule pkgs {
            projectRootFile = "Cargo.toml";
            programs.nixfmt.enable = true;
            programs.rustfmt.enable = true;
          };
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              rust-analyzer
              clippy
              pkg-config
              cmake
              perl
              pdfium-binaries
              treefmt.config.build.wrapper
            ];

            LD_LIBRARY_PATH = "${pkgs.pdfium-binaries}/lib";
            PDFIUM_LIB_PATH = "${pkgs.pdfium-binaries}/lib";
          };
        }
      );

      formatter = forEachSystem (
        system:
        let
          pkgs = mkPkgs system;
          treefmt = treefmt-nix.lib.evalModule pkgs {
            projectRootFile = "Cargo.toml";
            programs.nixfmt.enable = true;
            programs.rustfmt.enable = true;
          };
        in
        treefmt.config.build.wrapper
      );

      checks = forEachSystem (
        system:
        let
          pkgs = mkPkgs system;
          treefmt = treefmt-nix.lib.evalModule pkgs {
            projectRootFile = "Cargo.toml";
            programs.nixfmt.enable = true;
            programs.rustfmt.enable = true;
            settings.global.excludes = [
              "target"
              ".git"
            ];
          };
        in
        {
          formatting = treefmt.config.build.check ./.;
        }
      );
    };
}
