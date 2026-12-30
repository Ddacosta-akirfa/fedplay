#!/usr/bin/env python3
"""Valida os catálogos gettext e as mensagens literais da interface."""
import gettext
import re
import string
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
messages = set()
for source in (ROOT / "fedplay-ui/src").rglob("*.rs"):
    text = source.read_text()
    messages.update(re.findall(r'i18n::tr\(\s*"([^"]+)"', text))
    messages.update(re.findall(r'i18n::action_label\(\s*&?\w+(?:\.\w+)*\s*,\s*"([^"]+)"', text))
messages.update({
    "Repeat off", "Repeat all tracks", "Repeat current track", "Shuffle enabled",
    "Shuffle playback", "Favorite this track", "Remove from favorites",
    "Move track up", "Move track down", "Previous section", "Next section",
    "SMART PLAYLISTS", "MY PLAYLISTS", "Title", "Artist", "Album",
    "Add to playlist", "Choose playlist", "Or create a new playlist",
    "New playlist name", "Added to playlist: {name}",
    "Could not load playlists: {error}", "Could not add track to playlist: {error}",
    "{n} track exported",
    "Add lyrics", "Search lyrics online", "Search cover online", "Show lyrics",
    "Back to All Music", "Synchronized Lyrics", "Add or open LRC file",
    "Auto-scroll", "No LRC file found next to this track", "LRC lyrics",
    "Lyrics added for {title}", "Could not add lyrics: {error}",
    "Could not open search: {error}", "Duration", "Format",
    "Paste lyrics", "Save lyrics",
    "Pasted lyrics are saved as plain text without synchronization",
    "Enter lyrics before saving", "Lyrics saved for {title}",
    "Could not save lyrics: {error}",
})

def fields(value):
    return {field for _, field, _, _ in string.Formatter().parse(value) if field}

with tempfile.TemporaryDirectory() as temp:
    for language in ("en", "pt_BR"):
        output = Path(temp) / (language + ".mo")
        subprocess.run(["msgfmt", "--check", "-o", output, ROOT / "po" / (language + ".po")], check=True)
        with output.open("rb") as file:
            catalog = gettext.GNUTranslations(file)
        catalog_messages = {
            key if isinstance(key, str) else key[0]
            for key in catalog._catalog
        }
        missing = sorted(message for message in messages if message not in catalog_messages)
        if missing:
            raise SystemExit(f"{language}: mensagens em falta: {missing}")
        for key, value in catalog._catalog.items():
            if isinstance(key, tuple):
                key = key[0]
            if key and fields(key) != fields(value):
                raise SystemExit(f"{language}: parâmetros diferentes em {key!r}")
        assert catalog.ngettext("{n} track", "{n} tracks", 1) != catalog.ngettext("{n} track", "{n} tracks", 2)
        assert catalog.ngettext("{n} track exported", "{n} tracks exported", 1) != catalog.ngettext("{n} track exported", "{n} tracks exported", 2)
        print(f"{language}: {len(messages)} mensagens verificadas")
