# Validação de release

Este roteiro destina-se à validação pelo responsável pela versão. Registe a versão do Fedora, o ambiente gráfico, o hardware, o commit e os resultados. Marque cada item apenas depois de o verificar.

## Preparação

Tenha Rust com suporte à edição 2024, GTK 4.10+, Libadwaita 1.4+, GStreamer 1.20+, os plugins de áudio e gettext. Para os pacotes, instale `rpm-build`, `flatpak` e `flatpak-builder` e os SDKs necessários.

## Verificações locais

- [x] Conferir a formatação com `cargo fmt --all -- --check`.
- [x] Verificar a compilação de desenvolvimento com `cargo check --workspace --locked`.
- [x] Executar os testes com `cargo test --workspace --locked`.
- [x] Executar a integração D-Bus numa sessão temporária com `dbus-run-session -- cargo test -p fedplay-dbus --test session -- --ignored`.
- [x] Verificar as traduções com `python3 scripts/check-i18n.py`.
- [x] Validar o ficheiro desktop com `desktop-file-validate data/com.github.fedplay.Fedplay.desktop`.
- [x] Validar o AppStream com `appstreamcli validate --no-net data/com.github.fedplay.Fedplay.metainfo.xml`.

## Interface no Fedora

- [x] Importar MP3 e M4A por ficheiro, pasta e arrastar e largar. Reiniciar e conferir a atualização da biblioteca após adicionar ou apagar ficheiros.
- [x] Reproduzir, pausar, mudar de faixa, procurar posição e ajustar volume e silêncio.
- [x] Editar tags de uma faixa e de várias faixas selecionadas. Reabrir os ficheiros e conferir os valores e as capas.
- [x] Criar, reordenar, importar e exportar playlists com várias faixas. Conferir a ordem e os caminhos após reimportar.
- [x] Conferir busca, ordenação, favoritos, histórico e navegação entre artistas, álbuns, playlists e letras.
- [x] Abrir letras LRC locais e conferir a sincronização. Pesquisar no LRCLIB, guardar uma letra e verificar o ficheiro ao lado da música.
- [x] Abrir a pesquisa de capas no navegador e aplicar uma imagem no editor. Conferir os casos sem resultados ou sem rede e a opção de desativar pesquisas online.
- [x] Conferir os atalhos, o foco com teclado, os nomes acessíveis com Orca e os temas claro, escuro e do sistema.
- [x] Mudar o idioma para inglês e português brasileiro e reiniciar para conferir as traduções.
- [x] Verificar os controlos MPRIS2, os diálogos de ficheiros e as notificações em Wayland.

## Pacotes

- [x] Preparar a fonte RPM com o nome e a estrutura esperados pelo spec e construir o RPM num ambiente Fedora. O spec executa a compilação release e os testes.
- [x] Preparar as fontes Flatpak com `bash packaging/prepare-flatpak.sh`. Instalar o runtime GNOME 50, o SDK e a extensão Rust 25.08 antes de construir com `flatpak-builder`. O Flatpak foi construído e exportado.
- [ ] Instalar cada pacote, confirmar o ícone e a entrada no menu e repetir reprodução, edição, seleção de ficheiros e integração com o ambiente de trabalho. O Flatpak foi instalado e os ficheiros do menu foram exportados. A instalação RPM ficou pendente.
- [x] Conferir as permissões e a escrita de tags e letras no Flatpak usando ficheiros de teste.

## Desempenho e critérios globais

- [ ] Medir o arranque a frio, a memória em repouso, a CPU durante reprodução e o tempo de resposta. A amostra abaixo usa arranque do processo e resposta MPRIS. Falta medir o arranque a frio e a resposta da interface nas condições da spec.
- [x] Avaliar acessibilidade com teclado e Orca, incluindo contraste e foco nos dois temas. Marcado pelo responsável pela validação manual. A amostra automática encontrou nomes AT-SPI, mas não confirmou o foco.
- [ ] Atingir 70% de cobertura e registar a revisão por outro programador e os resultados de estabilidade prolongada. A cobertura medida está limitada ao núcleo.

## Registo

| Campo                     | Resultado |
| ------------------------- | --------- |
| Commit e versão           | `79d0312` com alterações locais, versão 0.1.0 |
| Fedora e ambiente gráfico | Fedora 45, GNOME em Wayland |
| Hardware e biblioteca     | Intel Core i7-8565U, 8 threads, 7,5 GiB de RAM. Biblioteca vazia e uma faixa de teste |
| Comandos e resultados     | `rpmbuild -ba` e `flatpak-builder` concluídos. Logs em `target/release-validation-rpm/build.log` e `target/release-validation-flatpak/build.log` |
| Falhas e observações      | A verificação de instalação RPM recusou o pacote local sem assinatura. Desempenho e revisão externa continuam por concluir |
| Responsável e data        | Validação automática e marcações manuais do responsável, 2026-12-30 |

## Resultados automatizados

| Verificação                            | Resultado                                                                                                                           |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Workspace Rust                         | 35 testes passaram. Dois foram ignorados por defeito e executados separadamente                                                     |
| D-Bus                                  | Passou numa sessão temporária                                                                                                       |
| Traduções                              | 184 mensagens verificadas em cada idioma                                                                                            |
| Desktop, AppStream e manifesto Flatpak | Passaram na validação local. O AppStream assinalou maiúsculas no ID como sugestão pedante                                           |
| Tags e capas                           | Cópias MP3 e M4A foram gravadas e reabertas. Em duas faixas, os títulos e as capas foram preservados após alterar o álbum e o ano   |
| Consulta de playlists                  | Com 10 000 faixas, 10 leituras completas demoraram 1,22 s e 10 consultas da lista demoraram 5,88 ms, numa execução em modo de teste |
| Cobertura do núcleo                    | LLVM registou 1 300 de 1 922 linhas (67,64%) em `fedplay-core/src`. O objetivo de 70% ainda não foi demonstrado                     |

Os testes de tags do workspace usam diretamente as funções de leitura e escrita. A seleção múltipla pela janela GTK está marcada como validada manualmente. No Flatpak, a interface gravou o título de uma cópia MP3 com a capa preservada e guardou uma letra ao lado de uma cópia M4A.

## Resultados dos pacotes e desempenho

O RPM foi gerado com os testes do spec aprovados. A lista de ficheiros inclui o executável, o ícone, o ficheiro desktop, o AppStream e as traduções. A verificação de instalação local devolveu `no signature`. O RPM não foi instalado.

O Flatpak GNOME 50 foi instalado no âmbito do utilizador. O ficheiro desktop e o ícone foram exportados. A aplicação abriu, reproduziu a faixa de teste e gravou tags e letras na pasta de músicas. As instâncias temporárias foram encerradas.

A amostra do binário release usou uma pasta pessoal temporária, uma faixa de 60 segundos e núcleos separados dos usados pelo build Flatpak. A cache do sistema não foi limpa. O arranque até ao MPRIS demorou 7,18 s. Em repouso foram observados 141,5 MiB de RSS e 119,4 MiB de memória proporcional. A CPU durante 5 s de reprodução foi 6,20% de um núcleo. Seis mudanças de estado MPRIS tiveram média de 249,2 ms e máximo de 256,3 ms.

Os limites da spec são 1,5 s de arranque a frio, 50 MB em repouso, 3% de CPU e 100 ms de resposta da interface. A amostra de memória e CPU ficou acima desses limites. O tempo até ao MPRIS e a resposta MPRIS são aproximações e não comprovam os tempos da janela. A estabilidade de 24 horas e a revisão por outro programador continuam pendentes.
