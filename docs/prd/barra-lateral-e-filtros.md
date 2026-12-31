# PRD: barra lateral, janela de filtros e busca em lupa

## Objetivo (pedido do usuário)
1. A lista de gêneros sai da lateral.
2. Um botão "Filtros" abre uma janela modal: cabeçalho só com um campo de busca de filtro; corpo com os filtros espalhados.
3. "Adicionar arquivos" e "Adicionar pasta" passam para a lateral.
4. A busca de livros vira só uma lupa; ao passar o mouse abre com animação e ao tirar o mouse fecha.
5. Título "BiblioBook" cerca de 15px maior (de 20px para 35px).

## Desenho (src/index.html, src/style.css, src/app.js; README.md se citar a lateral)
- `header`: `h1` (35px) e, à direita (`margin-left: auto`), `<div id="caixa-busca">` com o `input#busca` (mesmo id) e `<button id="lupa" aria-label="Buscar">` com SVG de lupa em linha, branco.
- Busca: o campo tem largura 0, opacidade 0 e sem padding/borda quando fechado; abre para `min(280px, 45vw)` com `transition` de 0.3s em `#caixa-busca:hover` e `:focus-within`. Também fica aberta enquanto houver texto (classe `com-texto` posta pelo JS no evento `input`), para o filtro não ficar escondido. Clicar na lupa foca o campo. Ao tirar o mouse com o campo vazio, o JS tira o foco (`mouseleave` -> `busca.blur()` se vazio), para fechar mesmo depois de clicado.
- `nav`: botões "Adicionar arquivos" e "Adicionar pasta" (mesmos ids) e "Filtros" (`id="abrir-filtros"`), depois `#ultimo-aberto`. O texto do botão Filtros mostra o filtro ativo: "Filtros" ou "Filtros: <gênero>".
- `<dialog id="filtros">` com `<header class="filtros-topo">` contendo só `<input id="busca-filtro" type="search" placeholder="Pesquisar filtro">` e `<div id="generos">` (flex-wrap, gap) com os botões "Todos" e cada gênero que tem livros, com contagem; o ativo destacado em azul `#385393`. Atenção: as regras CSS de `header` e `nav button` atuais não podem vazar para a janela (usar uma `div`, não `header`).
- Abrir: `showModal()`, limpar a busca de filtro e focar nela. Fechar: ao escolher um filtro, com Esc (nativo) ou clique no fundo (`evento.target === dialog`, com o conteúdo num elemento interno que ocupa todo o dialog). A busca de filtro ignora acentos e maiúsculas (`semAcentos`); sem resultado, mostrar "Nenhum filtro encontrado".
- Atualizar o texto do estado vazio se necessário. O cabeçalho continua com o degradê; a emenda azul `230px` continua alinhada à lateral.
- `importar` continua desativando os dois botões durante a importação (agora na lateral; visual de desativado visível sobre o azul).

## Fora de escopo
Nenhuma mudança em Rust.

## Verificação
`cat src/leitor.js src/app.js | node --check -`; capturas em Edge headless com `window.__TAURI__` simulado.

## Correções da revisão (prevalecem sobre o texto acima; src/leitor.js entra nos arquivos permitidos)
1. Substituir a regra `#busca { margin-left:auto; flex: 0 1 280px }` por `flex: none; min-width: 0`; `margin-left: auto` vai para `#caixa-busca`. O estado fechado (largura, padding, borda, opacidade) usa o seletor `#busca`.
2. O topo da janela é `<div class="filtros-topo">` (nunca `<header>`); `<dialog id="filtros">` é filho direto de `body`; `display` só em `#filtros[open]`.
3. `mostrarLeitor` fecha a janela de filtros; o tratador de Esc do leitor não age se a janela estiver aberta.
4. `desenharGeneros` aplica o texto de `#busca-filtro` e a mensagem "Nenhum filtro encontrado" a cada chamada.
5. Fechar pelo fundo só se o `mousedown` também começou no próprio dialog; dialog com `padding: 0; border: 0` (conteúdo em elemento interno).
6. Conferir a largura mínima 480px: sem rolagem horizontal com o título de 35px e a busca aberta.
