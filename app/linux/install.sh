#!/bin/sh
# Installs Barchasb for this user, without root: it comes into the menu of
# programs, and a double click on a .barchasb file opens it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin=$HOME/.local/bin
share=${XDG_DATA_HOME:-$HOME/.local/share}

# Nothing is copied to a system where the window cannot start. Without ldd, go on.
if command -v ldd > /dev/null && ldd -r "$here/barchasb-app" 2>&1 | grep -qE '=> not found|undefined symbol'; then
    echo "Barchasb needs GTK 4.14 or newer (Ubuntu 24.04, Debian 13, Fedora 40): package libgtk-4-1, on Fedora gtk4." >&2
    echo "For an older system take version 0.6.0: https://github.com/LowLevelLover/barchasb/releases/tag/v0.6.0" >&2
    exit 1
fi

install -D -m 755 "$here/barchasb" "$bin/barchasb"
install -D -m 755 "$here/barchasb-app" "$bin/barchasb-app"
install -D -m 644 "$here/barchasb.svg" "$share/icons/hicolor/scalable/apps/barchasb.svg"
install -D -m 644 "$here/barchasb.xml" "$share/mime/packages/barchasb.xml"
mkdir -p "$share/applications"
# The full path, because the menu may not look for programs in ~/.local/bin.
# The name is the app id of the window, so that KDE finds its icon.
sed "s|@PROGRAM@|$bin/barchasb-app|" "$here/barchasb.desktop" > "$share/applications/org.barchasb.designer.desktop"
# The name up to 0.6.0: left there, the menu shows Barchasb twice.
rm -f "$share/applications/barchasb.desktop"

update-mime-database "$share/mime"
update-desktop-database "$share/applications"
echo "Barchasb is installed. A double click on a .barchasb file opens it."
