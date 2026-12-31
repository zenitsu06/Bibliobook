# PRD: nome do arquivo na classificação e gênero manual

## Decisão do usuário
Sem OCR. Usar o nome do arquivo para classificar. O que não der para classificar com segurança fica "Não classificado", e o usuário classifica à mão. Isto substitui a seção "gênero só automático" de `biblioteca-mvp.md`.

## Classificação
- Na importação, o título passado a `classificar` passa a ser `"{titulo do documento} {nome do arquivo sem extensão}"`. O título gravado no banco continua como hoje.
- Limites de pontuação não mudam (quem empata continua "Não classificado").
- `categorias.json`: acrescentar em "Programação e Tecnologia" `refatoracao`, `codigo limpo`, `codigo legado`, `clean code`, `software craftsman` (peso 4); em "Matemática" `estatistica` (peso 3), se ainda não existirem. Não acrescentar termos para forçar o livro "Competente o Suficiente".
- Testes: título vazio + nome de arquivo "Trabalho Eficaz com Código Legado" e texto vazio resulta em Programação; "Competente-o-Suficiente-ebook" com texto vazio resulta em SEM_GENERO.

## Reclassificar os já importados (uma vez)
`PRAGMA user_version` guarda a versão do classificador (`VERSAO_CLASSIFICADOR = 1`). Comando `reclassificar_pendentes() -> u32` (async, `spawn_blocking`, mutex solto durante a extração): se `user_version` for menor, reextrai e reclassifica somente os livros "Não classificado" cujo arquivo existe (falha de extração: classifica só com título e nome do arquivo), grava a nova versão e retorna quantos mudaram. A atualização de um livro só vale se ele ainda estiver "Não classificado" (não sobrescreve escolha manual). O JS chama após `restaurarLeitura()` em `iniciar`, sem bloquear a interface, e recarrega os livros se retornar > 0.

## Gênero manual
- Recriar `mudar_genero(id, genero)` (banco e comando; recusa gênero fora de `listar_generos`).
- No cartão de livro "Não classificado": botão "Classificar", antes de `.acoes` (Abrir/Remover continuam alinhados). Em qualquer livro, clique com o botão direito na capa abre a mesma janela, para corrigir um gênero errado.
- Janela `<dialog id="escolher-genero">`, filha direta de `body`, com o mesmo visual da janela de filtros (degradê animado, borda azul-marinho, pílulas): título com o nome do livro (`textContent`) e um botão por gênero de `generos` (inclui "Não classificado"), o atual destacado. Escolher grava, recarrega e fecha. Esc e clique no fundo fecham (mesma regra do mousedown da janela de filtros). Reaproveitar o CSS e o código da janela de filtros em vez de duplicar.
- O bloco "Último livro aberto" não muda.
- README: atualizar (nome do arquivo, classificação manual, sem OCR).

## Arquivos
src-tauri/src/{main.rs,biblioteca.rs,importar.rs,classificar.rs}, src-tauri/categorias.json, src/{index.html,style.css,app.js}, README.md.

## Fora de escopo
OCR; corrigir a decodificação dos PDFs cujo texto sai vazio.

## Verificação
`export PATH="$HOME/.cargo/bin:$PATH"; cd /d/BiblioBook/src-tauri && cargo test 2>&1 | tail -n 30; cargo check 2>&1 | tail -n 10`; `cat src/leitor.js src/app.js | node --check -`. Não usar `cargo build` nem encerrar processos.

## Correções da revisão (prevalecem sobre o texto acima; src/leitor.js entra nos arquivos)
1. Uma função compartilhada monta o título para classificar: acrescenta o nome do arquivo só se o título normalizado ainda não o contiver (sem metadados o título já é o nome). Teste: arquivo "A história de Ana", sem metadados e sem texto -> SEM_GENERO.
2. `mostrarLeitor` fecha as duas janelas; o Esc do leitor não age se houver `dialog[open]`.
3. `contextmenu` fica no cartão em `criarCartao`, filtrando `evento.target.closest(".capa")`, com `preventDefault()`; `criarCapa` não muda.
4. A reclassificação fica em importar.rs recebendo `&Mutex<Connection>`; guardar a lista num `let` antes do laço (senão há deadlock); gravar com `WHERE id AND hash AND genero = SEM_GENERO`; `user_version` por `pragma_update` ao final. Testes: gênero manual mantido, arquivo ausente pulado, segunda execução retorna 0, `mudar_genero` recusa gênero desconhecido.
5. CSS das janelas por classes compartilhadas (não por ID), `display: flex` só com `[open]`. A verificação do JS roda em /d/BiblioBook: `cd /d/BiblioBook && cat src/leitor.js src/app.js | node --check -`.
