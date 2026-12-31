# PRD: capas dos livros

## Objetivo
Mostrar a primeira página de cada PDF como capa na estante. DOCX, PDF protegido ou com erro continuam com o bloco colorido atual.

## Decisão
Usar `Windows.Data.Pdf` (WinRT, já incluso no Windows) pela crate `windows`, em vez do pdfium: não exige DLL nem download, e o app é só para Windows nesta fase.

## Desenho
- Novo `src-tauri/src/capa.rs`: `pub fn gerar_capa(pdf: &Path, destino: &Path) -> Result<(), String>`. `StorageFile::GetFileFromPathAsync` (caminho absoluto, só com `\`) -> `PdfDocument::LoadFromFileAsync` -> `GetPage(0)` -> `RenderWithOptionsToStreamAsync` com `DestinationWidth` 300 (saída PNG) -> ler o stream com `DataReader` -> gravar em `destino.with_extension("tmp")` e renomear para `destino`. Conferir a API real da versão da crate `windows` (espera de operações assíncronas e features `Data_Pdf`, `Storage`, `Storage_Streams`, `Foundation`).
- Arquivo da capa: `app_data_dir()/capas/<hash>.png`. O banco não muda de esquema.
- `biblioteca.rs`: `Livro` ganha `hash: String` e `capa: Option<String>`; `listar` continua sem saber de pastas (retorna `capa: None`), e o comando `listar_livros` preenche `capa` quando o PNG existe. `remover` continua só no banco.
- `main.rs`: novo comando `gerar_capas() -> u32` (async, `spawn_blocking` com `AppHandle`): lista os livros (soltando o mutex antes de renderizar) e gera a capa de cada PDF existente que ainda não tem PNG; falhas são ignoradas; retorna quantas gerou. `remover_livro` apaga também o PNG da capa (é cache do app; o arquivo do livro nunca é apagado).
- `tauri.conf.json`: `app.security.assetProtocol = { "enable": true, "scope": ["$APPDATA/capas/*"] }`; CSP ganha `img-src 'self' asset: http://asset.localhost`. `Cargo.toml`: feature `protocol-asset` do tauri.
- `src/app.js`: se `livro.capa`, criar `<img>` com `src = window.__TAURI__.core.convertFileSrc(livro.capa)` e `alt` = título; se a imagem falhar, voltar ao bloco colorido. Depois de carregar a estante e depois de cada importação, chamar `gerar_capas` (nunca duas ao mesmo tempo; se pedirem durante uma execução, rodar mais uma ao final) e redesenhar se o retorno for > 0. Assim livros já importados também ganham capa.
- `style.css`: a imagem ocupa a mesma área do bloco atual, `object-fit: cover`.
- README: atualizar o texto sobre capas.

## Tarefa única
Arquivos: capa.rs, main.rs, biblioteca.rs, Cargo.toml, tauri.conf.json, app.js, style.css, README.md.
Código simples, identificadores em português, sem `unwrap()` em caminho que dependa de arquivo do usuário.

## Verificação
`export PATH="$HOME/.cargo/bin:$PATH"; cd /d/BiblioBook/src-tauri && cargo test 2>&1 | tail -n 30 && cargo build 2>&1 | tail -n 15`; `node --check D:/BiblioBook/src/app.js`.
Teste novo em capa.rs: gerar num diretório temporário um PDF mínimo válido de uma página (com xref correto), chamar `gerar_capa` e conferir que o PNG começa com a assinatura `\x89PNG`; um arquivo que não é PDF retorna `Err`.

## Riscos
Renderização em PDF muito grande pode demorar; por isso fica separada da importação.

## Correções da revisão (prevalecem sobre o texto acima)
1. `gerar_capas` começa com `fs::create_dir_all(app_data_dir/capas)`.
2. JS: se `gerar_capas` retornar > 0, chamar `carregarLivros()`. Disparar a geração só em `iniciar` e `importar` (não dentro de `carregarLivros`), sem `await` em `importar`, usando `tentar(gerarCapas)`.
3. `biblioteca.rs` ganha `hash_de(conexao, id)`; `remover_livro` lê o hash antes do DELETE e apaga o PNG ignorando erros. `remover_livro` e `listar_livros` recebem `app: AppHandle`.
4. `windows = { version = "0.62", features = ["Data_Pdf", "Foundation", "Storage", "Storage_Streams"] }`; espera com `.join()`. Leitura: `InMemoryRandomAccessStream::new()`, render `.join()`, `DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)`, `LoadAsync(tamanho)?.join()`, `ReadBytes`. Caminho com `std::path::absolute` (nunca `canonicalize`).
5. CSS `img.capa { width: 100%; padding: 0; object-fit: cover; }`. Extensão com `eq_ignore_ascii_case("pdf")`. Lembrar `mod capa;` e `gerar_capas` no `generate_handler!`.
