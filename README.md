# BiblioBook

Organizador de livros digitais para Windows, como uma estante pessoal de Kindle. Você adiciona uma pasta ou um arquivo (PDF ou DOCX), o app lê o documento, escolhe o gênero por palavras-chave e mostra as capas. Assim você não precisa mais criar pastas para os seus livros digitais. Funciona sem internet e sem IA.

![Tela principal do BiblioBook](docs/screenshot.png)

## Baixar

1. Na página de [Releases](https://github.com/zenitsu06/Bibliobook/releases), baixe o arquivo `BiblioBook_0.1.0_x64-setup.exe`.
2. Execute o instalador. Se o Windows SmartScreen aparecer, clique em "Mais informações → Executar assim mesmo".

> **Não é preciso instalar nada antes.** Baixe o instalador na página de [Releases](https://github.com/zenitsu06/Bibliobook/releases) e execute-o. O app já vem pronto; se faltar no computador o Microsoft WebView2 (já incluso no Windows 11), o instalador avisa e o baixa automaticamente (é necessário internet nesse momento).

## A ideia

A ideia nasceu de um problema pessoal meu, tenho alguns livros salvos em pastas no meu computador e as vezes me perdia para encontra-los, então pensei "Porque não fazer uma estante de livros virtual?" assim nasceu esse app, com ele fica tudo mais organizado visualmente e fácil de fazer buscas pelos livros.

## OBSERVAÇÃO
Esse app ele não cria pastas, ele serve para organizar livros que já estão salvos em pastas do usuário, o app salva o caminho da pasta com os livros e os organiza visualmente no aplicativo

## Principais recursos

- Importar um arquivo ou uma pasta inteira (com subpastas).
- Classificação automática por gênero.
- Filtros manuais e filtros personalizados.
- Leitor embutido que retoma na mesma página.
- Acesso rápido ao último livro aberto.

## Como rodar

Requisitos: [Node.js](https://nodejs.org), [Rust](https://rustup.rs), Visual Studio Build Tools (C++) e WebView2 (já vem no Windows 11).

```
npm install
npm run dev
```

`npm run build` gera o executável em `src-tauri/target/release/bibliobook.exe` e o instalador em `src-tauri/target/release/bundle/nsis/BiblioBook_0.1.0_x64-setup.exe`.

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
