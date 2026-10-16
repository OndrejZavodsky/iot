{pkgs ? import <nixpkgs> {}}:
pkgs.mkShell {
  packages = [
    (pkgs.python3.withPackages (python-pkgs: [
      python-pkgs.pyserial
    ]))
  ];

  shellHook = ''
    echo "Python environment loaded!"
    echo "Run the monitor: python monitor.py --port /dev/ttyUSB0 --output capture.log"
  '';
}
