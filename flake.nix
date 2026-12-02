{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";
    fenix = {
      url = "github:nix-community/fenix/monthly";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };
  outputs = { nixpkgs, fenix, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      f = fenix.packages.${system};
      # botness-runner はコンテナ内で動かすため musl で静的リンクする
      toolchain = f.combine [
        f.stable.cargo f.stable.rustc f.stable.clippy f.stable.rustfmt f.stable.rust-src
        f.targets.x86_64-unknown-linux-musl.stable.rust-std
      ];
    in {
      devShells.${system}.default = pkgs.mkShell {
        packages = [ toolchain pkgs.rust-analyzer pkgs.sqlite pkgs.git ];
      };
    };
}
