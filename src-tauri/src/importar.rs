//! Percorre os caminhos escolhidos e junta extração, classificação e banco.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::classificar::{classificar, titulo_para_classificar, SEM_GENERO};
use crate::{biblioteca, extrair};

/// Aumente quando a classificação mudar, para rever os livros sem gênero.
const VERSAO_CLASSIFICADOR: u32 = 1;

#[derive(Serialize, Default)]
pub struct Resumo {
    pub adicionados: u32,
    pub duplicados: u32,
    pub falhas: Vec<String>,
}

enum Resultado {
    Adicionado,
    Duplicado,
}

/// Arquivos PDF e DOCX dos caminhos informados, incluindo subpastas.
pub fn listar_livros_em(caminhos: &[PathBuf]) -> Vec<PathBuf> {
    let mut livros = Vec::new();
    for caminho in caminhos {
        procurar_livros(caminho, &mut livros);
    }
    livros
}

fn procurar_livros(caminho: &Path, livros: &mut Vec<PathBuf>) {
    // symlink_metadata não segue links, o que evita ciclos.
    let Ok(dados) = fs::symlink_metadata(caminho) else {
        return;
    };
    if dados.is_file() && eh_livro(caminho) {
        livros.push(caminho.to_path_buf());
    } else if dados.is_dir() {
        let Ok(entradas) = fs::read_dir(caminho) else {
            return;
        };
        for entrada in entradas.flatten() {
            procurar_livros(&entrada.path(), livros);
        }
    }
}

fn eh_livro(caminho: &Path) -> bool {
    // "~$" são arquivos temporários que o Word cria.
    let temporario = nome_do_arquivo(caminho).starts_with("~$");
    let extensao = caminho
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    !temporario && matches!(extensao.as_str(), "pdf" | "docx")
}

pub fn importar(
    conexao: &Mutex<Connection>,
    arquivos: &[PathBuf],
    progresso: impl Fn(usize, usize, &str),
) -> Resumo {
    let mut resumo = Resumo::default();
    for (indice, arquivo) in arquivos.iter().enumerate() {
        let nome = nome_do_arquivo(arquivo);
        progresso(indice + 1, arquivos.len(), &nome);
        match importar_arquivo(conexao, arquivo) {
            Ok(Resultado::Adicionado) => resumo.adicionados += 1,
            Ok(Resultado::Duplicado) => resumo.duplicados += 1,
            Err(motivo) => resumo.falhas.push(format!("{nome}: {motivo}")),
        }
    }
    resumo
}

fn importar_arquivo(conexao: &Mutex<Connection>, arquivo: &Path) -> Result<Resultado, String> {
    let caminho = arquivo.to_string_lossy();
    let hash = calcular_hash(arquivo)?;
    let existente = biblioteca::existe_hash(&travar(conexao), &hash)?;
    if let Some((id, caminho_salvo)) = existente {
        // O arquivo foi movido: guarda o novo caminho.
        if !Path::new(&caminho_salvo).exists() {
            biblioteca::atualizar_caminho(&travar(conexao), id, &caminho)?;
        }
        return Ok(Resultado::Duplicado);
    }

    // O banco fica livre durante a leitura, que é a parte demorada.
    let documento = extrair::extrair(arquivo)?;
    let titulo = documento.titulo.unwrap_or_else(|| {
        arquivo
            .file_stem()
            .map(|nome| nome.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let titulo_completo = titulo_para_classificar(&titulo, arquivo);
    let genero = classificar(&titulo_completo, &documento.metadados, &documento.texto);
    biblioteca::adicionar(
        &travar(conexao),
        &titulo,
        documento.autor.as_deref(),
        &genero,
        &caminho,
        &hash,
    )?;
    Ok(Resultado::Adicionado)
}

/// Reclassifica, uma vez por versão do classificador, os livros sem gênero.
/// Devolve quantos mudaram.
pub fn reclassificar_pendentes(conexao: &Mutex<Connection>) -> Result<u32, String> {
    if biblioteca::versao_classificador(&travar(conexao))? >= VERSAO_CLASSIFICADOR {
        return Ok(0);
    }
    // A lista fica em uma variável para o banco ser liberado antes do laço.
    let livros = biblioteca::listar(&travar(conexao))?;

    let mut mudaram = 0;
    for livro in livros {
        if livro.genero != SEM_GENERO || livro.arquivo_ausente {
            continue;
        }
        let arquivo = Path::new(&livro.caminho);
        // Se a extração falhar, restam o título e o nome do arquivo.
        let (metadados, texto) = extrair::extrair(arquivo)
            .map(|documento| (documento.metadados, documento.texto))
            .unwrap_or_default();
        let genero = classificar(&titulo_para_classificar(&livro.titulo, arquivo), &metadados, &texto);
        if genero != SEM_GENERO && biblioteca::reclassificar(&travar(conexao), livro.id, &livro.hash, &genero)? {
            mudaram += 1;
        }
    }
    biblioteca::salvar_versao_classificador(&travar(conexao), VERSAO_CLASSIFICADOR)?;
    Ok(mudaram)
}

pub fn travar(conexao: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    conexao.lock().unwrap_or_else(|envenenado| envenenado.into_inner())
}

/// SHA-256 do conteúdo, lido em blocos para não carregar o arquivo inteiro.
fn calcular_hash(caminho: &Path) -> Result<String, String> {
    let erro = |e: std::io::Error| format!("não foi possível ler: {e}");
    let mut arquivo = File::open(caminho).map_err(erro)?;
    let mut hash = Sha256::new();
    let mut bloco = vec![0; 64 * 1024];
    loop {
        let lidos = arquivo.read(&mut bloco).map_err(erro)?;
        if lidos == 0 {
            break;
        }
        hash.update(&bloco[..lidos]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn nome_do_arquivo(caminho: &Path) -> String {
    caminho
        .file_name()
        .map(|nome| nome.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn criar_docx(caminho: &Path) {
        let mut zip = zip::ZipWriter::new(File::create(caminho).unwrap());
        zip.start_file("word/document.xml", SimpleFileOptions::default()).unwrap();
        zip.write_all(b"<w:document><w:body><w:p><w:r><w:t>Ola</w:t></w:r></w:p></w:body></w:document>")
            .unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn importa_uma_pasta_e_reconhece_duplicado() {
        let pasta = std::env::temp_dir().join(format!("bibliobook-teste-{}", std::process::id()));
        fs::create_dir_all(pasta.join("sub")).unwrap();
        criar_docx(&pasta.join("sub").join("Meu Livro.DOCX"));
        fs::write(pasta.join("~$temporario.docx"), "x").unwrap();
        fs::write(pasta.join("notas.txt"), "x").unwrap();
        let conexao = Connection::open_in_memory().unwrap();
        biblioteca::criar_tabela(&conexao).unwrap();
        let conexao = Mutex::new(conexao);

        let arquivos = listar_livros_em(std::slice::from_ref(&pasta));
        let primeira = importar(&conexao, &arquivos, |_, _, _| {});
        let segunda = importar(&conexao, &arquivos, |_, _, _| {});
        let livros = biblioteca::listar(&travar(&conexao)).unwrap();
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!((primeira.adicionados, primeira.duplicados), (1, 0));
        assert_eq!((segunda.adicionados, segunda.duplicados), (0, 1));
        assert_eq!(livros[0].titulo, "Meu Livro");
    }

    #[test]
    fn reclassifica_os_pendentes_uma_vez() {
        let pasta = std::env::temp_dir().join(format!("bibliobook-reclassificar-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        // Arquivos inválidos: a extração falha e vale o nome do arquivo.
        let pendente = pasta.join("Código Legado.docx");
        let manual = pasta.join("Refatoração.docx");
        fs::write(&pendente, "x").unwrap();
        fs::write(&manual, "x").unwrap();
        let ausente = pasta.join("Código Limpo.docx");
        let conexao = Connection::open_in_memory().unwrap();
        biblioteca::criar_tabela(&conexao).unwrap();
        let livros = [(&pendente, SEM_GENERO, "1"), (&manual, "Filosofia", "2"), (&ausente, SEM_GENERO, "3")];
        for (arquivo, genero, hash) in livros {
            let caminho = arquivo.to_string_lossy();
            biblioteca::adicionar(&conexao, hash, None, genero, &caminho, hash).unwrap();
        }
        let conexao = Mutex::new(conexao);

        let primeira = reclassificar_pendentes(&conexao).unwrap();
        let segunda = reclassificar_pendentes(&conexao).unwrap();
        let livros = biblioteca::listar(&travar(&conexao)).unwrap();
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!((primeira, segunda), (1, 0));
        let generos: Vec<&str> = livros.iter().map(|livro| livro.genero.as_str()).collect();
        assert_eq!(generos, ["Programação e Tecnologia", "Filosofia", SEM_GENERO]);
    }

    #[test]
    fn arquivo_movido_guarda_o_novo_caminho() {
        let pasta = std::env::temp_dir().join(format!("bibliobook-mover-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let antigo = pasta.join("Livro.docx");
        criar_docx(&antigo);
        let conexao = Connection::open_in_memory().unwrap();
        biblioteca::criar_tabela(&conexao).unwrap();
        let conexao = Mutex::new(conexao);

        importar(&conexao, std::slice::from_ref(&antigo), |_, _, _| {});
        let novo = pasta.join("Livro movido.docx");
        fs::rename(&antigo, &novo).unwrap();
        let segunda = importar(&conexao, std::slice::from_ref(&novo), |_, _, _| {});
        let hash = calcular_hash(&novo).unwrap();
        let salvo = biblioteca::existe_hash(&travar(&conexao), &hash).unwrap();
        fs::remove_dir_all(&pasta).unwrap();

        assert_eq!(segunda.duplicados, 1);
        assert_eq!(salvo.map(|(_, caminho)| caminho), Some(novo.to_string_lossy().into_owned()));
    }
}
