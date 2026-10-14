{
  description = "ESP32 bare-metal Rust environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    esp-rs-nix.url = "github:leighleighleigh/esp-rs-nix";
  };

  outputs = {
    self,
    nixpkgs,
    esp-rs-nix,
  }: let
    system = "x86_64-linux";
    pkgs = import nixpkgs {inherit system;};
  in {
    devShells.${system}.default = pkgs.mkShell {
      packages = [
        # This attribute provides the patched rustc, cargo, and llvm tools
        esp-rs-nix.packages.${system}.esp-rs
        pkgs.espflash
      ];
    };
  };
}
