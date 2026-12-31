# BiblioBook

Organizador de livros digitais para Windows, como uma estante pessoal de Kindle. Você adiciona uma pasta ou um arquivo (PDF ou DOCX), o app lê o documento, escolhe o gênero por palavras-chave e mostra as capas. Assim você não precisa mais criar pastas para os seus livros digitais. Funciona sem internet e sem IA.

![Tela principal do BiblioBook](docs/screenshot.png)

## A ideia

Quem tem muitos livros digitais costuma acumulá-los em pastas espalhadas pelo computador, difíceis de encontrar e de organizar.

O BiblioBook resolve isso de forma leve, com uma estante única para todos os seus arquivos. Ele é feito com Rust e Tauri, e tudo fica guardado no próprio computador.

## Principais recursos

- Importar um arquivo ou uma pasta inteira (com subpastas).
- Classificação automática por gênero.
- Filtros manuais e filtros personalizados.
- Leitor embutido que retoma na mesma página.
- Acesso rápido ao último livro aberto.
- Busca.

## Como rodar

Requisitos: [Node.js](https://nodejs.org), [Rust](https://rustup.rs), Visual Studio Build Tools (C++) e WebView2 (já vem no Windows 11).

```
npm install
npm run dev
```

`npm run build` gera o executável em `src-tauri/target/release/bibliobook.exe` (sem instalador).

Testes: `cargo test` dentro de `src-tauri`.

## Como usar

- "Adicionar arquivos" ou "Adicionar pasta" (inclui as subpastas).
- A capa de cada PDF é a primeira página, gerada em segundo plano. DOCX e PDFs que não puderem ser lidos mostram um bloco colorido com o título.
- "Abrir" mostra o livro dentro do próprio app. "← Voltar" ou a tecla Esc voltam para a estante.
- A lateral mostra o último livro aberto. Se o app for fechado com um livro aberto, ele reabre no mesmo livro e página.
- Livros "Não classificado" têm o botão "Classificar". Em qualquer livro, o botão direito do mouse na capa permite trocar o gênero.
- Na janela "Adicionar filtros" também dá para criar um filtro novo, e o livro já entra nele. A classificação automática não usa os filtros criados. Ainda não é possível renomeá-los ou apagá-los.
- "Remover" tira o livro da biblioteca, sem apagar o arquivo.

O app não copia os livros: guarda o caminho de cada um. Se um arquivo for movido, importe-o de novo para atualizar o caminho.

## Como funciona a classificação

1. São lidos o título, o nome do arquivo, o assunto, as palavras-chave e o começo do texto (15 páginas no PDF, 60.000 caracteres no DOCX).
2. Se houver ficha catalográfica com código CDD (ex.: `CDD 869.3`), ele define o gênero.
3. Senão, cada gênero soma pontos pelos termos do dicionário `src-tauri/categorias.json`. Termos no título, no nome do arquivo e nos metadados valem mais.
4. Se nenhum gênero se destacar, o livro fica como "Não classificado" e pode ser classificado à mão.

Para ajustar o dicionário, edite `categorias.json` e compile de novo.

Quando o classificador muda de versão, o app revê uma única vez, ao abrir, os livros já importados que estão como "Não classificado". Os gêneros escolhidos à mão são mantidos.

## Limites

- PDF escaneado (só imagem) não é lido (sem OCR).
- PDF protegido por senha não é importado.
- O formato `.doc` antigo não é suportado.
- No leitor, o DOCX aparece como texto em parágrafos, sem formatação, imagens ou número de página.
- No leitor, o PDF não tem seleção de texto, busca nem links.
- Alguns PDFs têm o texto extraído com falhas.
- Ficção e gêneros parecidos erram mais.

## Onde ficam os dados

`%APPDATA%\com.bibliobook.app\biblioteca.db`

As capas ficam em `%APPDATA%\com.bibliobook.app\capas` e são apagadas quando o livro é removido da biblioteca.
