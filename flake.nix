{
  description = "Barchasb, a label designer";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs =
    { nixpkgs, ... }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;

      # The programs of a release, linked to the libraries of Nix. They are not
      # built here, so the window can tell if there is a newer release.
      barchasb = pkgs.stdenv.mkDerivation (package: {
        pname = "barchasb";
        # Both change after every release: rule 14 in roadmap/README.md.
        version = "0.6.0";
        src = pkgs.fetchurl {
          url = "https://github.com/LowLevelLover/barchasb/releases/download/v${package.version}/barchasb-linux-x86_64.tar.gz";
          sha256 = "19783066a09af2acfca239b2a171f4b35406b35530a7eedf162e814906cb4310";
        };

        nativeBuildInputs = [
          pkgs.autoPatchelfHook
          pkgs.wrapGAppsHook3 # collects the GSettings schemas, for file dialogs
        ];
        buildInputs = [
          pkgs.webkitgtk_4_1
          pkgs.gtk3
          pkgs.libsoup_3
          pkgs.glib-networking # HTTPS, to ask for a newer release
          pkgs.stdenv.cc.cc.lib
        ];

        dontBuild = true;
        dontStrip = true;
        installPhase = ''
          runHook preInstall
          install -D -m 755 -t $out/bin barchasb barchasb-app
          install -D -m 644 barchasb.svg $out/share/icons/hicolor/scalable/apps/barchasb.svg
          install -D -m 644 -t $out/share/mime/packages barchasb.xml
          mkdir -p $out/share/applications
          sed "s|@PROGRAM@|$out/bin/barchasb-app|" barchasb.desktop > $out/share/applications/org.barchasb.designer.desktop
          runHook postInstall
        '';
        # The checksum of the program as it is in the release: linking changes it.
        preFixup = ''
          gappsWrapperArgs+=(
            --set BARCHASB_CHECKSUM "$(sha256sum < barchasb-app | cut -d ' ' -f 1)"
            --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.cups ]}
          )
        '';

        meta = {
          description = "Label designer for TSPL label printers";
          homepage = "https://github.com/LowLevelLover/barchasb";
          license = pkgs.lib.licenses.gpl3Plus;
          platforms = [ "x86_64-linux" ];
          mainProgram = "barchasb-app";
        };
      });
    in
    {
      packages.x86_64-linux.default = barchasb;

      devShells.x86_64-linux.default = pkgs.mkShell {
        nativeBuildInputs = [
          pkgs.pkg-config
          pkgs.wrapGAppsHook4 # collects the GSettings schemas, for file dialogs
        ];

        buildInputs = [
          pkgs.gtk4 # draws the window
        ];

        packages = [
          pkgs.rustup
          pkgs.zbar # reads barcodes in the tests
          # zxing-cpp reads the codes that zbar cannot.
          (pkgs.python3.withPackages (python: [ python.zxing-cpp python.pillow ]))
          pkgs.cups # lp
          pkgs.sway # hidden screen for the tests of the real window
          pkgs.grim # its screenshots
          pkgs.libxkbcommon # xkbcli, for its keyboard layouts
          pkgs.shared-mime-info # this and the next one: app/linux/install.sh
          pkgs.desktop-file-utils
        ];

        # The hook only collects the schemas, the shell has to hand them on.
        shellHook = ''
          export XDG_DATA_DIRS="$GSETTINGS_SCHEMAS_PATH:$XDG_DATA_DIRS"
        '';
      };
    };
}
