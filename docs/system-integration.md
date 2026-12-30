# Integração com o ambiente de trabalho

## MPRIS2

O serviço `org.mpris.MediaPlayer2.Fedplay` expõe os controlos de reprodução, posição, volume, repetição, reprodução aleatória e metadados. A capa é disponibilizada por um URI do cache local quando existe. Alterações de propriedades e saltos de posição são comunicados por sinais D-Bus.

O teste de integração usa uma sessão D-Bus temporária

```bash
dbus-run-session -- cargo test -p fedplay-dbus --test session -- --ignored
```

## Seleção de ficheiros

Os seletores usam `GtkFileDialog` de forma assíncrona. GTK pode apresentar o seletor do portal `org.freedesktop.portal.FileChooser` quando este está disponível e usa o seletor nativo como alternativa. O comportamento depende do ambiente de trabalho e da distribuição.

## Notificações

As mudanças de faixa e os erros de reprodução são enviados por GNotification. A opção pode ser desligada em Preferências. Clicar numa notificação ativa a janela do Fedplay. A apresentação depende das definições de notificações do ambiente de trabalho.

## Validação no Fedora

- Confirmar os controlos e os metadados no painel do GNOME ou KDE.
- Abrir os seletores de músicas, pastas, capas e playlists em Wayland e Flatpak.
- Confirmar cancelamento, seleção e mensagens de erro dos diálogos.
- Confirmar notificações, ativação da janela e a opção de desativação.
