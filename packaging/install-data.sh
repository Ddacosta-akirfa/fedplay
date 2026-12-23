#!/usr/bin/env bash
set -eu
prefix="${1:-/usr}"
root="${DESTDIR:-}"
install -Dm755 target/release/fedplay "$root$prefix/bin/fedplay"
install -Dm644 data/com.github.fedplay.Fedplay.desktop "$root$prefix/share/applications/com.github.fedplay.Fedplay.desktop"
install -Dm644 data/com.github.fedplay.Fedplay.svg "$root$prefix/share/icons/hicolor/scalable/apps/com.github.fedplay.Fedplay.svg"
install -Dm644 data/com.github.fedplay.Fedplay.metainfo.xml "$root$prefix/share/metainfo/com.github.fedplay.Fedplay.metainfo.xml"
service="$root$prefix/share/dbus-1/services/com.github.fedplay.Fedplay.service"
mkdir -p "$(dirname "$service")"
printf '[D-BUS Service]\nName=com.github.fedplay.Fedplay\nExec=%s/bin/fedplay\n' "$prefix" > "$service"
for language in en pt_BR; do
    destination="$root$prefix/share/locale/$language/LC_MESSAGES"
    mkdir -p "$destination"
    msgfmt "po/$language.po" -o "$destination/fedplay.mo"
done
