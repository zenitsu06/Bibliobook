//! Guarda os livros em um banco SQLite. Só o caminho é salvo; o arquivo não é copiado.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::classificar::{generos, normalizar, SEM_GENERO};

#[derive(Serialize)]
pub struct Livro {
    pub id: i64,
    pub titulo: String,
    pub autor: Option<String>,
    pub genero: String,
    pub caminho: String,
    pub arquivo_ausente: bool,
    pub hash: String,
    /// Caminho da imagem da capa, preenchido por quem conhece a pasta de capas.
    pub capa: Option<String>,
}

/// O último livro aberto no leitor.
#[derive(Serialize)]
pub struct Leitura {
    pub id: i64,
    pub titulo: String,
    pub pagina: u32,
    /// Verdadeiro se o app foi fechado com o livro aberto.
    pub aberto: bool,
}

pub fn abrir(pasta_dados: &Path) -> Result<Connection, String> {
    fs::create_dir_all(pasta_dados).map_err(|e| format!("não foi possível criar a pasta de dados: {e}"))?;
    let conexao = Connection::open(pasta_dados.join("biblioteca.db")).map_err(erro)?;
    criar_tabela(&conexao)?;
    Ok(conexao)
}

pub fn criar_tabela(conexao: &Connection) -> Result<(), String> {
    conexao
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS livros (
                id INTEGER PRIMARY KEY, titulo TEXT NOT NULL, autor TEXT, genero TEXT NOT NULL,
                caminho TEXT NOT NULL, hash TEXT NOT NULL UNIQUE);
            CREATE TABLE IF NOT EXISTS leitura (
                livro_id INTEGER PRIMARY KEY, pagina INTEGER NOT NULL DEFAULT 0,
                ultima_vez INTEGER NOT NULL, aberto INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS generos_usuario (nome TEXT PRIMARY KEY);",
        )
        .map_err(erro)
}

/// Se o conteúdo já foi importado, devolve o id e o caminho salvo.
pub fn existe_hash(conexao: &Connection, hash: &str) -> Result<Option<(i64, String)>, String> {
    conexao
        .query_row("SELECT id, caminho FROM livros WHERE hash = ?1", [hash], |linha| {
            Ok((linha.get(0)?, linha.get(1)?))
        })
        .optional()
        .map_err(erro)
}

pub fn adicionar(
    conexao: &Connection,
    titulo: &str,
    autor: Option<&str>,
    genero: &str,
    caminho: &str,
    hash: &str,
) -> Result<(), String> {
    conexao
        .execute(
            "INSERT INTO livros (titulo, autor, genero, caminho, hash) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![titulo, autor, genero, caminho, hash],
        )
        .map(|_| ())
        .map_err(erro)
}

/// Todos os livros, ordenados por título sem diferenciar maiúsculas nem acentos.
pub fn listar(conexao: &Connection) -> Result<Vec<Livro>, String> {
    let mut consulta = conexao
        .prepare("SELECT id, titulo, autor, genero, caminho, hash FROM livros")
        .map_err(erro)?;
    let linhas = consulta
        .query_map([], |linha| {
            let caminho: String = linha.get(4)?;
            Ok(Livro {
                id: linha.get(0)?,
                titulo: linha.get(1)?,
                autor: linha.get(2)?,
                genero: linha.get(3)?,
                arquivo_ausente: !Path::new(&caminho).exists(),
                caminho,
                hash: linha.get(5)?,
                capa: None,
            })
        })
        .map_err(erro)?;
    let mut livros = linhas.collect::<Result<Vec<_>, _>>().map_err(erro)?;
    livros.sort_by_cached_key(|livro| normalizar(&livro.titulo));
    Ok(livros)
}

pub fn atualizar_caminho(conexao: &Connection, id: i64, caminho: &str) -> Result<(), String> {
    conexao
        .execute("UPDATE livros SET caminho = ?1 WHERE id = ?2", params![caminho, id])
        .map(|_| ())
        .map_err(erro)
}

/// Os filtros do dicionário, depois os do usuário e "Não classificado" por último.
pub fn listar_generos(conexao: &Connection) -> Result<Vec<String>, String> {
    let mut consulta = conexao.prepare("SELECT nome FROM generos_usuario").map_err(erro)?;
    let linhas = consulta.query_map([], |linha| linha.get(0)).map_err(erro)?;
    let mut do_usuario = linhas.collect::<Result<Vec<String>, _>>().map_err(erro)?;
    do_usuario.sort_by_cached_key(|nome| normalizar(nome));

    let mut nomes = generos();
    nomes.retain(|nome| nome != SEM_GENERO);
    nomes.extend(do_usuario);
    nomes.push(SEM_GENERO.to_string());
    Ok(nomes)
}

/// Ignora só maiúsculas, acentos e espaços extras: "C++", "C#" e "C" continuam diferentes.
fn chave_de_filtro(nome: &str) -> String {
    let sem_acentos: String = nome.nfd().filter(|c| !matches!(c, '\u{300}'..='\u{36f}')).collect();
    sem_acentos.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cria o filtro (ou reaproveita um igual), move o livro para ele e devolve o nome usado.
pub fn criar_genero_e_mover(conexao: &Connection, id: i64, nome: &str) -> Result<String, String> {
    let nome = nome.split_whitespace().collect::<Vec<_>>().join(" ");
    if !nome.chars().any(char::is_alphanumeric) {
        return Err("digite um nome com letras ou números".to_string());
    }
    if nome.chars().count() > 40 {
        return Err("o nome pode ter no máximo 40 caracteres".to_string());
    }

    // Sem o commit, a transação é desfeita.
    let transacao = conexao.unchecked_transaction().map_err(erro)?;
    let chave = chave_de_filtro(&nome);
    let existente = listar_generos(&transacao)?.into_iter().find(|g| chave_de_filtro(g) == chave);
    let nome = match existente {
        Some(existente) => existente,
        None => {
            transacao.execute("INSERT INTO generos_usuario (nome) VALUES (?1)", [&nome]).map_err(erro)?;
            nome
        }
    };
    let linhas = transacao
        .execute("UPDATE livros SET genero = ?1 WHERE id = ?2", params![nome, id])
        .map_err(erro)?;
    if linhas == 0 {
        return Err("livro não encontrado".to_string());
    }
    transacao.commit().map_err(erro)?;
    Ok(nome)
}

/// Escolha manual do usuário.
pub fn mudar_genero(conexao: &Connection, id: i64, genero: &str) -> Result<(), String> {
    if !listar_generos(conexao)?.iter().any(|g| g == genero) {
        return Err(format!("gênero desconhecido: {genero}"));
    }
    conexao
        .execute("UPDATE livros SET genero = ?1 WHERE id = ?2", params![genero, id])
        .map(|_| ())
        .map_err(erro)
}

/// Grava o gênero automático só se o livro ainda for o mesmo e estiver sem gênero.
/// Devolve se houve mudança.
pub fn reclassificar(conexao: &Connection, id: i64, hash: &str, genero: &str) -> Result<bool, String> {
    conexao
        .execute(
            "UPDATE livros SET genero = ?1 WHERE id = ?2 AND hash = ?3 AND genero = ?4",
            params![genero, id, hash, SEM_GENERO],
        )
        .map(|linhas| linhas > 0)
        .map_err(erro)
}

/// Versão do classificador que já passou por este banco.
pub fn versao_classificador(conexao: &Connection) -> Result<u32, String> {
    conexao.pragma_query_value(None, "user_version", |linha| linha.get(0)).map_err(erro)
}

pub fn salvar_versao_classificador(conexao: &Connection, versao: u32) -> Result<(), String> {
    conexao.pragma_update(None, "user_version", versao).map_err(erro)
}

pub fn remover(conexao: &Connection, id: i64) -> Result<(), String> {
    // O SQLite reutiliza ids: a leitura não pode sobrar para o próximo livro.
    conexao
        .execute("DELETE FROM leitura WHERE livro_id = ?1", [id])
        .map_err(erro)?;
    conexao
        .execute("DELETE FROM livros WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(erro)
}

pub fn caminho_de(conexao: &Connection, id: i64) -> Result<String, String> {
    conexao
        .query_row("SELECT caminho FROM livros WHERE id = ?1", [id], |linha| linha.get(0))
        .map_err(erro)
}

pub fn hash_de(conexao: &Connection, id: i64) -> Result<String, String> {
    conexao
        .query_row("SELECT hash FROM livros WHERE id = ?1", [id], |linha| linha.get(0))
        .map_err(erro)
}

pub fn titulo_de(conexao: &Connection, id: i64) -> Result<String, String> {
    conexao
        .query_row("SELECT titulo FROM livros WHERE id = ?1", [id], |linha| linha.get(0))
        .map_err(erro)
}

/// Marca o livro como aberto e devolve a página em que a leitura parou.
pub fn abrir_leitura(conexao: &Connection, id: i64) -> Result<u32, String> {
    // Milissegundos desde 1970.
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |tempo| tempo.as_millis() as i64);
    conexao.execute("UPDATE leitura SET aberto = 0", []).map_err(erro)?;
    conexao
        .query_row(
            "INSERT INTO leitura (livro_id, ultima_vez, aberto) VALUES (?1, ?2, 1)
             ON CONFLICT (livro_id) DO UPDATE SET ultima_vez = ?2, aberto = 1
             RETURNING pagina",
            params![id, agora],
            |linha| linha.get(0),
        )
        .map_err(erro)
}

pub fn salvar_posicao(conexao: &Connection, id: i64, pagina: u32) -> Result<(), String> {
    conexao
        .execute("UPDATE leitura SET pagina = ?1 WHERE livro_id = ?2", params![pagina, id])
        .map(|_| ())
        .map_err(erro)
}

pub fn fechar_leitura(conexao: &Connection, id: i64) -> Result<(), String> {
    conexao
        .execute("UPDATE leitura SET aberto = 0 WHERE livro_id = ?1", [id])
        .map(|_| ())
        .map_err(erro)
}

pub fn ultima_leitura(conexao: &Connection) -> Result<Option<Leitura>, String> {
    conexao
        .query_row(
            "SELECT livros.id, livros.titulo, leitura.pagina, leitura.aberto
             FROM leitura JOIN livros ON livros.id = leitura.livro_id
             ORDER BY leitura.ultima_vez DESC, leitura.aberto DESC LIMIT 1",
            [],
            |linha| {
                Ok(Leitura {
                    id: linha.get(0)?,
                    titulo: linha.get(1)?,
                    pagina: linha.get(2)?,
                    aberto: linha.get(3)?,
                })
            },
        )
        .optional()
        .map_err(erro)
}

fn erro(e: rusqlite::Error) -> String {
    format!("erro no banco de dados: {e}")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn adiciona_lista_altera_e_remove() {
        let conexao = Connection::open_in_memory().unwrap();
        criar_tabela(&conexao).unwrap();
        adicionar(&conexao, "zebra", None, "Filosofia", "z.pdf", "1").unwrap();
        adicionar(&conexao, "Árvore", Some("Ana"), "Filosofia", "a.pdf", "2").unwrap();

        let livros = listar(&conexao).unwrap();
        assert_eq!(livros[0].titulo, "Árvore");
        assert_eq!(livros[0].genero, "Filosofia");
        assert!(livros[0].arquivo_ausente);

        let (id, _) = existe_hash(&conexao, "2").unwrap().unwrap();
        atualizar_caminho(&conexao, id, "novo.pdf").unwrap();
        assert_eq!(caminho_de(&conexao, id).unwrap(), "novo.pdf");

        remover(&conexao, id).unwrap();
        assert!(existe_hash(&conexao, "2").unwrap().is_none());
    }

    #[test]
    fn muda_o_genero_e_recusa_desconhecido() {
        let conexao = Connection::open_in_memory().unwrap();
        criar_tabela(&conexao).unwrap();
        adicionar(&conexao, "Um", None, SEM_GENERO, "um.pdf", "1").unwrap();

        mudar_genero(&conexao, 1, "Filosofia").unwrap();
        assert!(mudar_genero(&conexao, 1, "Culinária").is_err());
        assert!(!reclassificar(&conexao, 1, "1", "Direito").unwrap());
        assert_eq!(listar(&conexao).unwrap()[0].genero, "Filosofia");
    }

    #[test]
    fn guarda_a_leitura() {
        let conexao = Connection::open_in_memory().unwrap();
        criar_tabela(&conexao).unwrap();
        adicionar(&conexao, "Um", None, "Filosofia", "um.pdf", "1").unwrap();
        adicionar(&conexao, "Dois", None, "Filosofia", "dois.pdf", "2").unwrap();
        assert!(ultima_leitura(&conexao).unwrap().is_none());

        assert_eq!(abrir_leitura(&conexao, 1).unwrap(), 0);
        salvar_posicao(&conexao, 1, 7).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert_eq!(abrir_leitura(&conexao, 2).unwrap(), 0);
        let ultima = ultima_leitura(&conexao).unwrap().unwrap();
        assert_eq!((ultima.id, ultima.titulo.as_str(), ultima.aberto), (2, "Dois", true));

        std::thread::sleep(std::time::Duration::from_millis(2));
        assert_eq!(abrir_leitura(&conexao, 1).unwrap(), 7);
        fechar_leitura(&conexao, 1).unwrap();
        let ultima = ultima_leitura(&conexao).unwrap().unwrap();
        assert_eq!((ultima.id, ultima.pagina, ultima.aberto), (1, 7, false));

        remover(&conexao, 1).unwrap();
        assert_eq!(ultima_leitura(&conexao).unwrap().unwrap().id, 2);
        // Salvar a posição de um livro removido não recria a leitura.
        salvar_posicao(&conexao, 1, 3).unwrap();
        adicionar(&conexao, "Um", None, "Filosofia", "um.pdf", "1").unwrap();
        assert_eq!(ultima_leitura(&conexao).unwrap().unwrap().id, 2);
    }

    fn banco_com_um_livro() -> Connection {
        let conexao = Connection::open_in_memory().unwrap();
        criar_tabela(&conexao).unwrap();
        adicionar(&conexao, "Um", None, SEM_GENERO, "um.pdf", "1").unwrap();
        conexao
    }

    #[test]
    fn cria_o_filtro_e_move_o_livro() {
        let conexao = banco_com_um_livro();
        let nome = criar_genero_e_mover(&conexao, 1, "  Testes   de IA ").unwrap();
        assert_eq!(nome, "Testes de IA");
        assert_eq!(listar(&conexao).unwrap()[0].genero, "Testes de IA");
        assert!(!reclassificar(&conexao, 1, "1", "Direito").unwrap());

        // Filtro do usuário também vale na escolha manual.
        mudar_genero(&conexao, 1, SEM_GENERO).unwrap();
        mudar_genero(&conexao, 1, "Testes de IA").unwrap();
        assert_eq!(listar(&conexao).unwrap()[0].genero, "Testes de IA");
    }

    #[test]
    fn reaproveita_filtro_igual_mas_mantem_simbolos() {
        let conexao = banco_com_um_livro();
        criar_genero_e_mover(&conexao, 1, "Álgebra").unwrap();
        assert_eq!(criar_genero_e_mover(&conexao, 1, " ALGEBRA ").unwrap(), "Álgebra");
        assert_eq!(criar_genero_e_mover(&conexao, 1, "filosofia").unwrap(), "Filosofia");
        assert_eq!(criar_genero_e_mover(&conexao, 1, "nao  classificado").unwrap(), SEM_GENERO);
        for nome in ["C++", "C#", "C"] {
            assert_eq!(criar_genero_e_mover(&conexao, 1, nome).unwrap(), nome);
        }
        assert_eq!(listar_generos(&conexao).unwrap().len(), generos().len() + 4);
    }

    #[test]
    fn recusa_nome_invalido_e_livro_inexistente() {
        let conexao = banco_com_um_livro();
        for nome in ["", "   ", "+++", &"a".repeat(41)] {
            assert!(criar_genero_e_mover(&conexao, 1, nome).is_err());
        }
        assert!(criar_genero_e_mover(&conexao, 99, "Novo").is_err());
        assert_eq!(listar_generos(&conexao).unwrap(), generos());
        assert!(criar_genero_e_mover(&conexao, 1, &"á".repeat(40)).is_ok());
    }

    #[test]
    fn nao_classificado_fica_no_fim_da_lista() {
        let conexao = banco_com_um_livro();
        criar_genero_e_mover(&conexao, 1, "Zoologia").unwrap();
        criar_genero_e_mover(&conexao, 1, "árvores").unwrap();
        let nomes = listar_generos(&conexao).unwrap();
        assert_eq!(nomes[nomes.len() - 3..], ["árvores", "Zoologia", SEM_GENERO]);
    }
}
