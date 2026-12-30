Name:           fedplay
Version:        0.1.0
Release:        1%{?dist}
Summary:        Local audio player for GNOME
License:        GPL-3.0-only
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  pkgconfig(gtk4) >= 4.10
BuildRequires:  pkgconfig(libadwaita-1) >= 1.4
BuildRequires:  pkgconfig(gstreamer-1.0) >= 1.20
BuildRequires:  pkgconfig(gstreamer-play-1.0) >= 1.20
BuildRequires:  desktop-file-utils
BuildRequires:  gettext

Requires:       gstreamer1-plugins-base
Requires:       gstreamer1-plugins-good
Requires:       gstreamer1-plugin-libav

%description
A local audio player with a music library, playlists and metadata editing.

%prep
%autosetup

%build
cargo build --release --locked --offline

%install
DESTDIR=%{buildroot} bash packaging/install-data.sh %{_prefix}

%check
desktop-file-validate data/com.github.fedplay.Fedplay.desktop
cargo test --workspace --locked --offline

%files
%license LICENSE
%doc README.md
%{_bindir}/fedplay
%{_datadir}/applications/com.github.fedplay.Fedplay.desktop
%{_datadir}/icons/hicolor/scalable/apps/com.github.fedplay.Fedplay.svg
%{_datadir}/metainfo/com.github.fedplay.Fedplay.metainfo.xml
%{_datadir}/dbus-1/services/com.github.fedplay.Fedplay.service
%{_datadir}/locale/en/LC_MESSAGES/fedplay.mo
%{_datadir}/locale/pt_BR/LC_MESSAGES/fedplay.mo
