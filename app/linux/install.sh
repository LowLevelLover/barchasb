#!/bin/sh
# Installs Barchasb for this user, without root: it comes into the menu of
# programs, and a double click on a .barchasb file opens it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin=$HOME/.local/bin
share=${XDG_DATA_HOME:-$HOME/.local/share}

install -D -m 755 "$here/barchasb" "$bin/barchasb"
install -D -m 755 "$here/barchasb-app" "$bin/barchasb-app"
install -D -m 644 "$here/barchasb.svg" "$share/icons/hicolor/scalable/apps/barchasb.svg"
install -D -m 644 "$here/barchasb.xml" "$share/mime/packages/barchasb.xml"
mkdir -p "$share/applications"
# The full path, because the menu may not look for programs in ~/.local/bin.
sed "s|@PROGRAM@|$bin/barchasb-app|" "$here/barchasb.desktop" > "$share/applications/barchasb.desktop"

update-mime-database "$share/mime"
update-desktop-database "$share/applications"
echo "Barchasb is installed. A double click on a .barchasb file opens it."
