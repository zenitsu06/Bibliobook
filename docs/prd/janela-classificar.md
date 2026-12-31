# PRD: janela "Adicionar filtros" e filtros criados pelo usuário

## Pedido do usuário
Ao clicar em "Classificar" (ou botão direito na capa): mostrar a capa do livro e, ao lado, uma página em branco com o título "Adicionar filtros", a seção "Filtros existentes" e, abaixo, a seção "Adicionar novo filtro", onde se cria um filtro e o livro já entra nele.

## Janela (`#escolher-genero`)
- Aparência de livro aberto: à esquerda a capa (`criarCapa(livro)`, inteira, sem corte) sobre o fundo em degradê animado atual; à direita a "página" branca. Mantém borda azul-marinho, cantos arredondados e pílulas. Largura `min(720px, 92vw)`, altura até 85vh; a página rola se os filtros não couberem. Em janela estreita (480px) continua lado a lado com a capa menor, sem rolagem horizontal.
- Página: `h2` "Adicionar filtros"; `h3` "Filtros existentes" com uma pílula por filtro de `generos` (todos, inclusive os sem livros e "Não classificado"), o atual destacado; `h3` "Adicionar novo filtro" com um `<form>`: campo (`maxlength="40"`, placeholder "Nome do filtro") e botão "Criar e adicionar". Enter envia.
- O título do livro fica como `aria-label`/`title` (sempre via `textContent`/atributo, nunca `innerHTML`).
- Fechamento: como hoje (Esc, clique no fundo com a regra do mousedown). Erro (nome vazio etc.) aparece dentro da página, em texto vermelho, porque a barra de status fica atrás da janela.
- A janela de filtros da lateral (`#filtros`) não muda de aparência.

## Backend
- Tabela `generos_usuario (nome TEXT PRIMARY KEY)`, criada em `abrir`.
- `listar_generos`: os do dicionário, depois os do usuário (ordem alfabética por `normalizar`), e "Não classificado" por último.
- Comando `criar_genero_e_mover(id, nome) -> String`: remove espaços das pontas e repetidos; recusa vazio ou mais de 40 caracteres; se já existir um filtro com o mesmo `normalizar(nome)` (dicionário, usuário ou "Não classificado"), usa o existente; senão grava; move o livro; retorna o nome usado. Nome sem nenhuma letra ou número é recusado.
- `mudar_genero` passa a aceitar os filtros do usuário.
- Filtros do usuário não têm palavras-chave: a classificação automática nunca os escolhe e a reclassificação não os altera (só mexe em "Não classificado").
- O JS recarrega `generos` depois de criar, para o filtro aparecer na janela de filtros.
- Testes em Rust: criar e mover; duplicado sem diferenciar acento/maiúscula reaproveita; nome vazio/só símbolos recusado; `mudar_genero` aceita filtro do usuário; a lista mantém "Não classificado" no fim.

## Fora de escopo
Renomear ou apagar filtros criados.

## Arquivos
src-tauri/src/{biblioteca.rs,main.rs}, src/{index.html,style.css,app.js}, README.md.

## Verificação
`export PATH="$HOME/.cargo/bin:$PATH"; cd /d/BiblioBook/src-tauri && cargo test 2>&1 | tail -n 30; cargo check 2>&1 | tail -n 10`; `cd /d/BiblioBook && cat src/leitor.js src/app.js | node --check -`. O app do usuário pode estar aberto: não usar `cargo build`, não encerrar processos, não escrever no banco em %APPDATA%.

## Correções da revisão (prevalecem sobre o texto acima)
1. A tabela entra no lote de `criar_tabela` (chamado por `abrir` e pelos testes).
2. A comparação de filtros duplicados ignora só maiúsculas, acentos e espaços extras, mantendo símbolos ("C++", "C#" e "C" são diferentes; incluir teste).
3. O `submit` chama `preventDefault()` (nunca `method="dialog"`). Criar e escolher pílula têm `try/catch` próprios que escrevem o erro na página; limpar erro e campo a cada abertura.
4. Funções de `biblioteca` recebem `&Connection`; um único `travar` por comando; `listar_generos` passa a receber o banco e retornar `Result`. Inserir + mover numa transação, falhando se o UPDATE afetar 0 linhas. Limite de 40 com `chars().count()`.
5. Todo CSS novo fica sob `#escolher-genero` (altura 85vh, layout em linha, `h2` escuro, `.pilulas` com `flex: none; overflow: visible`, padding 0 no próprio dialog). Trocar `aria-labelledby` por `aria-label`. Recarregar `generos` antes de `carregarLivros()`. Manter o nome `janelaGenero`.
