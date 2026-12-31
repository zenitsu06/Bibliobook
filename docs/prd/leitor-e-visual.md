# PRD: leitor interno, histórico e visual

## Objetivo (pedido do usuário)
1. Botões "Abrir" e "Remover" alinhados entre os cartões de uma mesma linha.
2. Cabeçalho laranja `#E28B39`; coluna lateral azul `#385393`.
3. "Adicionar arquivos" e "Adicionar pasta" sem borda nem fundo, só o texto (mesmas funções).
4. "Abrir" mostra o livro dentro do próprio app, não em outro programa nem navegador.
5. Coluna lateral mostra o último livro aberto (clicável).
6. Se o app for fechado com um livro aberto, ao reabrir volta ao mesmo livro e página.

## Decisões
- PDF: páginas desenhadas pelo `Windows.Data.Pdf` já usado nas capas (sem pdf.js, sem download). Sem seleção de texto, busca ou links nesta versão.
- DOCX: mostrado como texto em parágrafos (sem formatação nem imagens). A "página" salva é o índice do primeiro parágrafo visível.
- Abrir em programa externo deixa de existir: remover o comando `abrir_livro` e a dependência `open`.

## Banco (biblioteca.rs)
```sql
CREATE TABLE IF NOT EXISTS leitura (
  livro_id INTEGER PRIMARY KEY, pagina INTEGER NOT NULL DEFAULT 0,
  ultima_vez INTEGER NOT NULL, aberto INTEGER NOT NULL DEFAULT 0);
```
Funções: `abrir_leitura(id) -> pagina salva` (cria/atualiza a linha, `ultima_vez` = milissegundos desde 1970, `aberto` = 1 só nesta linha), `salvar_posicao(id, pagina)`, `fechar_leitura(id)` (`aberto` = 0), `ultima_leitura() -> Option<Leitura { id, titulo, pagina, aberto }>` (join com livros, maior `ultima_vez`). `remover` apaga também a linha de `leitura` (o SQLite reutiliza ids). Teste com `:memory:` cobrindo essas funções.

## Comandos (main.rs)
- `abrir_leitor(id) -> Leitor { titulo, tipo: "pdf"|"docx", pagina, proporcoes: Vec<f32> (altura/largura de cada página; só PDF), paragrafos: Vec<String> (só DOCX) }`. Async com `spawn_blocking`. Arquivo ausente, PDF protegido ou inválido: `Err` com mensagem em português; a leitura só é registrada se o documento abriu. A página salva é limitada ao total.
- `pagina_pdf(id, pagina, largura) -> tauri::ipc::Response` com os bytes PNG (async, `spawn_blocking`, mutex solto antes de renderizar).
- `salvar_posicao(id, pagina)`, `fechar_leitor(id)`, `ultima_leitura()`.

## PDF e DOCX
- capa.rs passa a se chamar `pdf.rs`: `gerar_capa` (igual), `proporcoes(caminho) -> Vec<f32>` e `renderizar(caminho, pagina, largura) -> Vec<u8>`, com o código de abrir e renderizar compartilhado.
- extrair.rs: expor `paragrafos_docx(caminho) -> Result<Vec<String>, String>` com o documento inteiro (sem o limite de 60.000 caracteres usado na classificação), reaproveitando o leitor de XML existente.

## Interface
- Novo `src/leitor.js` (scripts comuns, carregado antes de app.js) e `<section id="leitor" hidden>` que ocupa o lugar de cabeçalho+conteúdo: barra com "← Voltar", título e "Página X de N" (no DOCX, só título), e a área rolável.
- PDF: um espaço reservado por página com `aspect-ratio` vindo de `proporcoes`, largura `min(100%, 900px)`, centralizado. `IntersectionObserver` (margem de uma tela) carrega a imagem da página (`Blob` -> `URL.createObjectURL`) e descarta (`revokeObjectURL`) as distantes, para não gastar memória. Ignorar respostas que cheguem depois de o leitor ter fechado ou trocado de livro. Renderizar com largura em pixels = largura exibida * devicePixelRatio, no máximo 1800.
- Página atual = a que cruza o meio da área visível. Salvar após 300 ms sem rolar, só depois de a posição inicial ter sido restaurada (para não sobrescrever com 0), e também ao clicar em "Voltar". Tecla Esc também volta.
- Ao abrir, rolar até a página salva. Ao iniciar o app, se `ultima_leitura().aberto`, abrir esse livro (se falhar, chamar `fechar_leitor` e mostrar a estante com o erro).
- Lateral: abaixo dos gêneros, bloco "Último aberto" com título e página (PDF), clicável; atualizar ao voltar do leitor e ao remover.
- CSP: `img-src` ganha `blob:`. `hidden` já é respeitado pela regra `[hidden]` existente.
- Cores: `header` fundo `#E28B39`, texto escuro `#1f1a14` (contraste); botões do cabeçalho `border: none; background: none; font-weight: 600`, com sublinhado no hover e foco visível. `nav` fundo `#385393`, texto branco, item ativo `rgba(255,255,255,0.18)`. A barra do leitor usa o mesmo laranja.
- Alinhamento: tirar `align-items: start` de `#estante` e usar `margin-top: auto` em `.acoes` (cartões da linha com mesma altura). A capa continua inteira, sem corte.
- README atualizado (leitor, limites do DOCX, histórico).

## Tarefa única
Arquivos: src/{index.html,style.css,app.js,leitor.js}, src-tauri/src/{main.rs,biblioteca.rs,pdf.rs,capa.rs (renomear),extrair.rs}, src-tauri/{Cargo.toml,tauri.conf.json}, README.md. Código simples, identificadores em português, `textContent` para texto vindo de arquivos, sem `unwrap()` em caminho que dependa de arquivo do usuário.

## Verificação
`export PATH="$HOME/.cargo/bin:$PATH"; cd /d/BiblioBook/src-tauri && cargo test 2>&1 | tail -n 30`; `cargo check 2>&1 | tail -n 15` sem avisos; `node --check` em app.js e leitor.js. O app do usuário pode estar aberto: não encerrar processos e não usar `cargo build`.
Testes novos: banco (leitura), `proporcoes`/`renderizar` no PDF mínimo do teste existente, `paragrafos_docx` no DOCX mínimo.

## Correções da revisão (prevalecem sobre o texto acima)
1. leitor.js não redeclara nomes de app.js (`invoke` etc.) e só os usa dentro de funções. Verificar também `cat src/leitor.js src/app.js | node --check -`.
2. Posição: `clearTimeout` ao fechar ou trocar de livro, capturando id e página ao agendar; `salvar_posicao` é UPDATE puro. Mostrar o leitor antes de `scrollIntoView({ block: alturaPagina < alturaArea ? "center" : "start" })`. `iniciar()` restaura o livro antes de `gerarCapas()`. Limitar a página com `saturating_sub` (DOCX pode ter 0 parágrafos). Sem tratador de fechamento de janela.
3. `largura = Math.min(1800, Math.round(...))`; `style.aspectRatio = 1 / proporcao`. Observer com `root` = área rolável; `#leitor` é flex em coluna com `flex:1; min-height:0`, e a área `flex:1; min-height:0; overflow-y:auto`. Renderizar uma página por vez, pulando as que já saíram de perto; descartar resposta fora do alcance; ao fechar, desconectar o observer e revogar todas as URLs.
4. `<nav><div id="generos"></div><div id="ultimo-aberto"></div></nav>`; descobrir se é PDF pelo `caminho` em `livros`; mostrar página + 1 (gravada a partir de 0); botões do nav com `color: inherit`.
5. O aviso "Arquivo não encontrado" entra antes de `.acoes`. Cargo.lock pode mudar.

## Ajustes posteriores
- A pedido do usuário, cabeçalho, barra do leitor e lateral usam degradê (laranja e azul), no lugar das cores sólidas.
- A lateral passou a ter o bloco "Último livro aberto", mostrando a capa e a página; o cabeçalho mescla o azul (igual à lateral) com o laranja, e a lateral tem um toque de laranja na parte inferior.
- PDF é renderizado sempre em `min(1800, 900 * devicePixelRatio)` de largura, para não ficar borrado ao ampliar a janela.
