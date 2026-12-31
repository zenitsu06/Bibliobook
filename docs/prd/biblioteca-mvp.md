# PRD: BiblioBook, primeira versão

## Objetivo
App de desktop para Windows (Tauri 2 + Rust) que importa livros PDF e DOCX (arquivo ou pasta), descobre o gênero sem internet e sem IA, e mostra uma estante onde o usuário pode buscar, filtrar, corrigir o gênero, abrir e remover livros.

## Fora de escopo
OCR de PDF escaneado, `.doc` antigo, imagem de capa, monitoramento de pastas, instalador, edição do dicionário pela interface.

## Regras de código
- Simplicidade primeiro: sem camadas, traits ou abstrações que a versão não use.
- Nomes de funções, variáveis e comentários em português, sem acentos nos identificadores. Comentários curtos, só onde o "porquê" não é óbvio.
- Funções pequenas, com uma responsabilidade.
- Sem `unwrap()` em caminho que dependa de arquivo do usuário: um arquivo ruim nunca derruba o app nem interrompe a importação dos outros.
- Na interface, texto vindo de arquivos entra só por `textContent` (nunca `innerHTML`).

## Estrutura
```
package.json            devDependency @tauri-apps/cli ^2; scripts "dev": "tauri dev", "build": "tauri build"
.gitignore              node_modules/, src-tauri/target/, src-tauri/gen/
README.md               como rodar, como funciona a classificação, limites
src/                    index.html, style.css, app.js (sem framework, sem bundler)
src-tauri/
  Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/
  categorias.json       dicionário de gêneros (embutido com include_str!)
  src/main.rs           inicialização e comandos Tauri
  src/extrair.rs        lê PDF/DOCX
  src/classificar.rs    decide o gênero
  src/biblioteca.rs     SQLite
  src/importar.rs       percorre pastas e junta as três partes
```
Dependências Rust (adicionar com `cargo add`, versões atuais): tauri 2, tauri-build 2, tauri-plugin-dialog 2, serde (derive), serde_json, rusqlite (bundled), pdf-extract, lopdf (a mesma versão que o pdf-extract usa), zip, quick-xml, sha2, open.
`[profile.dev.package."*"] opt-level = 2` para a leitura de PDF não ficar lenta em desenvolvimento. `panic` permanece `unwind`.

Configuração Tauri: `productName` "BiblioBook", `identifier` "com.bibliobook.app", `build.frontendDist` "../src", `app.withGlobalTauri` true, janela 1100x720, CSP `default-src 'self'; style-src 'self' 'unsafe-inline'`. Capabilities: `core:default`, `dialog:allow-open`.

## extrair.rs
```rust
pub struct Documento { pub titulo: Option<String>, pub autor: Option<String>, pub metadados: String, pub texto: String }
pub fn extrair(caminho: &Path) -> Result<Documento, String>
```
- PDF: carregar com lopdf; ler Title, Author, Subject, Keywords do dicionário Info (strings podem ser UTF-16BE com BOM FE FF; senão tratar byte a byte como Latin-1); texto das primeiras 15 páginas, página a página, com `pdf_extract::output_doc_page` e `PlainTextOutput`. Envolver a leitura em `std::panic::catch_unwind`, porque o pdf-extract pode entrar em pânico com PDFs malformados. PDF criptografado: tentar senha vazia; se falhar, erro.
- DOCX: abrir como zip; `docProps/core.xml` (dc:title, dc:creator, dc:subject, cp:keywords); `word/document.xml`, texto dos `w:t`, quebra de linha a cada `w:p`, parar em 60.000 caracteres.
- Extensão comparada sem diferenciar maiúsculas. Título ausente ou vazio fica `None`.
- `metadados` = assunto + palavras-chave.

## classificar.rs
```rust
pub const SEM_GENERO: &str = "Não classificado";
pub fn generos() -> Vec<String>          // ordem do JSON, mais SEM_GENERO no fim
pub fn classificar(titulo: &str, metadados: &str, texto: &str) -> String
pub fn normalizar(s: &str) -> String     // minúsculas, sem acentos, só letras/dígitos, palavras separadas por um espaço
```
`categorias.json`:
```json
[{ "nome": "Programação", "cdd": ["004", "005"], "palavras": { "algoritmo": 3, "codigo": 1, "linguagem de programacao": 4 } }]
```
Gêneros, com pelo menos 20 termos cada, em português E inglês, pesos 1 a 4, evitando termos genéricos que apareçam em qualquer livro: Programação e Tecnologia (cdd 004, 005, 006), Psicologia e Desenvolvimento Pessoal (150, 155, 158), Religião e Espiritualidade (2), Filosofia (1), Negócios e Economia (33, 65), Direito (34), Matemática (51), Ciências (50, 52, 53, 54, 55, 56, 57, 58, 59), Saúde e Medicina (61), História e Geografia (9), Literatura e Ficção (8).

Pontuação, por gênero:
1. Para cada termo: `peso * (5 * ocorrências em titulo+metadados + ocorrências no texto)`, com as ocorrências do texto limitadas a 5 e as do título+metadados a 2. Ocorrência = palavra ou expressão inteira (nunca pedaço de palavra).
2. Ficha catalográfica: procurar no texto normalizado a palavra `cdd` seguida de um número de 3 dígitos (ex.: "cdd 869.3" normaliza para "cdd 869 3"; "CDD: 005.1" idem). O gênero cujo prefixo `cdd` for o MAIS LONGO que casa com esses 3 dígitos ganha +100 (assim "150" vai para Psicologia e não para Filosofia "1").
3. Vence a maior pontuação se for >= 12 E pelo menos 1,2 vez a segunda. Senão, SEM_GENERO.

Testes (no próprio módulo, `#[cfg(test)]`):
- título "Algoritmos em Rust", texto com "algoritmo linguagem de programacao compilador" -> "Programação e Tecnologia".
- texto "CDD: 869.3" -> "Literatura e Ficção".
- texto "CDD 150" -> "Psicologia e Desenvolvimento Pessoal".
- texto "o gato subiu no telhado" -> SEM_GENERO.
- `normalizar("Ação,  RÁPIDA!") == "acao rapida"`.

## biblioteca.rs
```sql
CREATE TABLE IF NOT EXISTS livros (
  id INTEGER PRIMARY KEY, titulo TEXT NOT NULL, autor TEXT, genero TEXT NOT NULL,
  caminho TEXT NOT NULL, hash TEXT NOT NULL UNIQUE);
```
Funções: `abrir(pasta_dados) -> Connection`, `existe_hash`, `adicionar`, `listar -> Vec<Livro>`, `mudar_genero`, `remover`, `caminho_de(id)`. `Livro { id, titulo, autor, genero, caminho, arquivo_ausente: bool }` (Serialize). `listar` ordena por título sem diferenciar maiúsculas. Hash já existente com caminho antigo inexistente: atualizar o caminho (o arquivo foi movido). Teste com banco `:memory:`.

## importar.rs
```rust
pub struct Resumo { pub adicionados: u32, pub duplicados: u32, pub falhas: Vec<String> }  // Serialize
pub fn listar_livros_em(caminhos: &[PathBuf]) -> Vec<PathBuf>  // arquivos pdf/docx; pastas recursivas; sem seguir links simbólicos; ignora "~$*"; pastas sem permissão são puladas
pub fn importar(conexao: &Mutex<Connection>, arquivos: &[PathBuf], progresso: impl Fn(usize, usize, &str)) -> Resumo
```
Por arquivo: SHA-256 (leitura em blocos) -> se duplicado, contar e não reler -> `extrair` -> `classificar` -> `adicionar`. Sem título: usar o nome do arquivo sem extensão. Falha de extração: registrar "nome: motivo" em `falhas` e seguir. PDF sem texto e sem pista entra como SEM_GENERO. O mutex não fica travado durante a extração.

## main.rs (comandos)
`listar_livros`, `listar_generos`, `importar_caminhos(caminhos: Vec<String>) -> Resumo` (async, `spawn_blocking`, emite evento `progresso` com `{atual,total,nome}`), `mudar_genero(id, genero)` (recusa gênero fora da lista), `remover_livro(id)` (só do banco, nunca apaga o arquivo), `abrir_livro(id)` (`open::that_detached` do caminho vindo do banco). Banco em `app_data_dir()/biblioteca.db`. Erros como `Result<_, String>`. `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`.

## Interface (src/)
- Topo: "Adicionar arquivos", "Adicionar pasta" (`window.__TAURI__.dialog.open` com `multiple`/`directory` e filtro pdf, docx), campo de busca por título/autor.
- Lateral: "Todos" e cada gênero que tem livros, com contagem.
- Centro: grade de cartões no estilo estante; capa é um bloco colorido (cor derivada do título) com o título; abaixo autor, seletor de gênero, "Abrir", "Remover" (com confirmação dizendo que o arquivo não é apagado). Arquivo ausente aparece marcado.
- Barra de status: progresso e resumo da importação, com a lista de falhas. Botões de adicionar desativados durante a importação.
- Estado vazio explicando como começar. Tema claro, fontes do sistema.

## Tarefas
1. Base: package.json, .gitignore, Cargo.toml, build.rs, tauri.conf.json, capabilities, icons (gerar um PNG 1024x1024 simples e rodar `npx tauri icon`), main.rs mínimo, index.html mínimo. Verificação: `npm install` e `cargo build` em src-tauri terminam sem erro.
2. extrair.rs, classificar.rs, categorias.json (declarar `mod` em main.rs). Verificação: `cargo test` passa.
3. biblioteca.rs, importar.rs, comandos em main.rs. Verificação: `cargo test` passa e `cargo build` sem erro.
4. Interface e README. Verificação: `node --check src/app.js`.

## Testes de aceitação
- Testes unitários acima passam; `importar` de uma pasta temporária com um DOCX mínimo gerado no teste adiciona 1 livro, e a segunda importação conta 1 duplicado.
- O app abre, importa um arquivo e uma pasta, e os livros continuam lá após reiniciar.

## Riscos e premissas
- pdf-extract pode falhar ou extrair mal alguns PDFs; alternativa futura: pdfium (exige DLL).
- Ficção e gêneros próximos erram mais; o usuário corrige à mão.
- O app guarda o caminho do arquivo, sem copiar.

## Correções da revisão (prevalecem sobre o texto acima)
1. O plugin dialog substitui `window.confirm` por versão assíncrona. Remover: `if (!(await window.__TAURI__.dialog.confirm(msg))) return;`. Capabilities: `core:default`, `dialog:allow-open`, `dialog:allow-message`.
2. Cada termo do dicionário aparece no singular e no plural (ex.: `"algoritmo": 3, "algoritmos": 3`). O nome do gênero no JSON é o completo ("Programação e Tecnologia").
3. Se a ficha catalográfica (CDD) casar com um gênero, retornar esse gênero direto; só pontuar quando não houver CDD (não existe o bônus +100).
4. `normalizar`: dependência `unicode-normalization`; `nfd()`, descartar U+0300..U+036F, depois minúsculas e filtro.
5. Não depender de `lopdf` diretamente: usar `pdf_extract::{Document, decode_text_string}` (sem glob import: o crate exporta um `Path` próprio). Depois de carregar, `if doc.is_encrypted()` -> erro "PDF protegido por senha" (não chamar `decrypt`). Um `catch_unwind(AssertUnwindSafe(..))` para carregar + metadados e um por página; página ruim é pulada.
6. sha2 0.11 não formata com `{:x}`: `hash.iter().map(|b| format!("{b:02x}")).collect::<String>()`.
7. quick-xml entrega `&amp;`/`&#233;` como `Event::GeneralRef`: tratar `Text` e `GeneralRef` em document.xml e core.xml.
8. Ordenar a listagem em Rust por `normalizar(titulo)`. A lista de funções de biblioteca.rs inclui `atualizar_caminho`; arquivo movido conta como duplicado.
9. `.plugin(tauri_plugin_dialog::init())` explícito. Dentro de `spawn_blocking`, usar um `AppHandle` e chamar `app.state::<Mutex<Connection>>()` dentro do closure.
10. CSP inclui `connect-src ipc: http://ipc.localhost`. Cor da capa via `el.style.backgroundColor`. `bundle.active: false`.
11. Comandos de verificação (Bash) começam com `export PATH="$HOME/.cargo/bin:$PATH"`. Ordem da tarefa 1: `npm install`, gerar PNG com PowerShell `System.Drawing`, `npx tauri icon`, `cargo build`.

## Mudança de 31/12/2026: gênero só automático (prevalece sobre o texto acima)
- O usuário não corrige o gênero na interface: não há seletor por livro nem o comando `mudar_genero` (nem a função em `biblioteca.rs`).
- `listar_generos` continua, para a ordem da lista lateral.
- Livros mal classificados se resolvem ajustando `src-tauri/categorias.json`. O gênero é gravado na importação, então um livro já importado precisa ser removido e adicionado de novo para ser reclassificado.
