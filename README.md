# Fedplay

Reprodutor de áudio local para Linux com GTK4, Libadwaita e GStreamer. A biblioteca e as playlists são guardadas em SQLite.

## Executar em desenvolvimento

São necessários Rust com suporte à edição 2024, GTK 4.10+, Libadwaita 1.4+, GStreamer 1.20+, gettext e os plugins de descodificação MP3/AAC. No Fedora, instale também os pacotes de desenvolvimento correspondentes.

```bash
cargo run -p fedplay-ui
cargo test --workspace
```

## Utilização

- Importe uma pasta pelo botão de pasta ou arraste ficheiros e pastas para a janela.
- Use a pesquisa para filtrar por título, artista, álbum ou género.
- Clique numa faixa em All Music ou use Enter para a reproduzir.
- Selecione uma faixa e abra o editor para alterar as tags e a capa. Os botões de desfazer e refazer mantêm o histórico de edições de texto durante a sessão.
- Na página de playlists pode criar, renomear, excluir e ordenar listas, importar e exportar M3U8.
- O botão de estrela guarda a faixa nas favoritas. As listas automáticas mostram favoritas e histórico.
- As preferências permitem escolher o tema, o idioma, as pastas de música e a opção de pesquisa online.
- Na vista de letras, abra ou cole letras, ou pesquise no LRCLIB. A pesquisa de capas abre o Google Images no navegador para escolher uma imagem e aplicá-la no editor.

Os atalhos incluem Espaço, Ctrl+Seta direita, Ctrl+Seta esquerda, Ctrl+F, Ctrl+E, Ctrl+I, Ctrl+vírgula, R, M e A. Ctrl+I abre os metadados da faixa no leitor. M alterna o silêncio e A abre as letras.

## Estrutura

- `fedplay-core` contém a biblioteca, os metadados, a fila e a persistência.
- `fedplay-audio` controla o pipeline GStreamer.
- `fedplay-dbus` expõe o leitor por MPRIS2.
- `fedplay-ui` contém a interface GTK4/Libadwaita.

Os dados ficam em `$XDG_DATA_HOME/fedplay` e as capas em cache em `$XDG_CACHE_HOME/fedplay/covers`, com os valores padrão XDG quando estas variáveis não estão definidas.

## Validação

```bash
cargo fmt --all -- --check
cargo test --workspace --offline
dbus-run-session -- cargo test -p fedplay-dbus --test session -- --ignored
```

O teste D-Bus requer uma sessão local. Os testes de metadados usam pequenos tons de referência gerados para o projeto.

As instruções de tradução e validação de acessibilidade estão em [docs/accessibility-i18n.md](docs/accessibility-i18n.md).
Os detalhes de integração estão em [docs/system-integration.md](docs/system-integration.md).
O roteiro de validação e a checklist de distribuição estão em [docs/release-validation.md](docs/release-validation.md).

## Empacotamento

Os ficheiros em `packaging/rpm` e `packaging/flatpak` são pontos de partida para a distribuição. O RPM requer as dependências Cargo disponíveis localmente para o build offline. Para preparar as fontes do Flatpak, execute `packaging/prepare-flatpak.sh` e use o manifesto com flatpak-builder. A preparação descarrega dependências Cargo quando não estão em cache.

A publicação em Copr ou Flathub requer um processo de distribuição separado. A validação em Fedora com Wayland, os testes de acessibilidade e as medições de desempenho continuam necessários antes de uma versão final.

## Licença

GPL-3.0-only. Consulte [LICENSE](/LICENSE).

## Referências de design

As seis capturas Stitch e os tokens visuais estão em [docs/design/stitch](docs/design/stitch/README.md). A interface usa os componentes GTK e dados da biblioteca local.
