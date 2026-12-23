# Acessibilidade e traduções

O Fedplay usa os controlos nativos GTK4/Libadwaita para navegação, formulários e leitores de ecrã. Os botões de ícone têm nomes acessíveis traduzidos. Os controlos de reprodução mostram o estado atual através das propriedades de acessibilidade.

## Teclado

- Use Tab e Shift+Tab para percorrer os controlos e as setas para navegar nas listas.
- Espaço alterna a reprodução quando o foco não está num botão ou campo de texto.
- R alterna a repetição fora dos campos de texto.
- Ctrl+F abre a pesquisa, Ctrl+E abre o editor da faixa selecionada e Ctrl+vírgula abre as preferências.
- Ctrl+Seta esquerda/direita muda de faixa.

## Traduções

Os catálogos estão em `po/en.po` e `po/pt_BR.po`. Use mensagens em inglês com `i18n::tr` e `i18n::count` para contagens. Para botões de ícone, use `i18n::action_label`.

O build requer `msgfmt` do pacote gettext. Em desenvolvimento, os catálogos são compilados automaticamente para o diretório de build. Para validar mensagens e parâmetros

```bash
python3 scripts/check-i18n.py
```

O idioma segue a configuração regional do sistema. Pode testar com uma locale portuguesa brasileira instalada

```bash
LANG=pt_BR.UTF-8 cargo run -p fedplay-ui
```

## Validação manual no Fedora

- Percorrer a biblioteca, playlists e editor apenas com teclado, incluindo abertura e fecho de diálogos.
- Com o Orca ativo, confirmar os nomes e estados dos botões, o foco e os campos do editor.
- Verificar contraste, foco visível e legibilidade nos temas claro e escuro.
- Verificar inglês e português brasileiro, incluindo contagens e mensagens de erro.

A conformidade WCAG 2.1 AA e a experiência com o Orca exigem esta validação manual.
