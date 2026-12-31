use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

pub const SEM_GENERO: &str = "Não classificado";

const PONTUACAO_MINIMA: u32 = 12;
const VANTAGEM_SOBRE_SEGUNDO: u32 = 6; // 1,2 vez = 6/5
const MAX_OCORRENCIAS_TEXTO: u32 = 5;
const MAX_OCORRENCIAS_TITULO: u32 = 2;

#[derive(Deserialize)]
struct Categoria {
    nome: String,
    cdd: Vec<String>,
    palavras: BTreeMap<String, u32>,
}

/// Lê o dicionário embutido uma única vez.
fn categorias() -> &'static [Categoria] {
    static CATEGORIAS: OnceLock<Vec<Categoria>> = OnceLock::new();
    CATEGORIAS.get_or_init(|| {
        serde_json::from_str(include_str!("../categorias.json"))
            .expect("categorias.json embutido é inválido")
    })
}

pub fn generos() -> Vec<String> {
    let mut nomes: Vec<String> = categorias().iter().map(|c| c.nome.clone()).collect();
    nomes.push(SEM_GENERO.to_string());
    nomes
}

/// Título usado na classificação: acrescenta o nome do arquivo (sem extensão)
/// se o título ainda não o contiver, para não contar as mesmas palavras duas vezes.
pub fn titulo_para_classificar(titulo: &str, arquivo: &Path) -> String {
    let nome = arquivo.file_stem().map(|nome| nome.to_string_lossy()).unwrap_or_default();
    let titulo_normalizado = format!(" {} ", normalizar(titulo));
    let nome_normalizado = format!(" {} ", normalizar(&nome));
    if titulo_normalizado.contains(&nome_normalizado) {
        titulo.to_string()
    } else if titulo_normalizado.trim().len() > 0 && nome_normalizado.contains(&titulo_normalizado) {
        nome.to_string()
    } else {
        format!("{titulo} {nome}")
    }
}

pub fn classificar(titulo: &str, metadados: &str, texto: &str) -> String {
    let tokens_texto_normalizado = normalizar(texto);
    let tokens_texto: Vec<&str> = tokens_texto_normalizado.split_whitespace().collect();
    if let Some(genero) = genero_pela_cdd(&tokens_texto) {
        return genero;
    }

    let titulo_normalizado = normalizar(&format!("{titulo} {metadados}"));
    let tokens_titulo: Vec<&str> = titulo_normalizado.split_whitespace().collect();
    let mut ranking: Vec<(u32, &str)> = categorias()
        .iter()
        .map(|c| (pontuar(c, &tokens_titulo, &tokens_texto), c.nome.as_str()))
        .collect();
    ranking.sort_by_key(|&(pontos, _)| Reverse(pontos));

    let (melhor, nome) = ranking[0];
    let segundo = ranking.get(1).map_or(0, |r| r.0);
    if melhor >= PONTUACAO_MINIMA && melhor * 5 >= segundo * VANTAGEM_SOBRE_SEGUNDO {
        nome.to_string()
    } else {
        SEM_GENERO.to_string()
    }
}

/// Minúsculas, sem acentos, só letras e dígitos, palavras separadas por um espaço.
pub fn normalizar(s: &str) -> String {
    s.nfd()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}'))
        .collect::<String>()
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|palavra| !palavra.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ficha catalográfica: "cdd" seguido de 3 dígitos. O prefixo mais longo vence.
fn genero_pela_cdd(tokens: &[&str]) -> Option<String> {
    tokens
        .windows(2)
        .filter(|par| par[0] == "cdd" && par[1].len() == 3 && par[1].chars().all(|c| c.is_ascii_digit()))
        .find_map(|par| genero_do_codigo(par[1]))
}

fn genero_do_codigo(numero: &str) -> Option<String> {
    categorias()
        .iter()
        .flat_map(|c| c.cdd.iter().filter(|prefixo| numero.starts_with(prefixo.as_str())).map(move |p| (p.len(), c)))
        .max_by_key(|(tamanho, _)| *tamanho)
        .map(|(_, c)| c.nome.clone())
}

fn pontuar(categoria: &Categoria, tokens_titulo: &[&str], tokens_texto: &[&str]) -> u32 {
    categoria
        .palavras
        .iter()
        .map(|(termo, peso)| {
            let termo_normalizado = normalizar(termo);
            let partes: Vec<&str> = termo_normalizado.split_whitespace().collect();
            let no_titulo = contar_ocorrencias(tokens_titulo, &partes).min(MAX_OCORRENCIAS_TITULO);
            let no_texto = contar_ocorrencias(tokens_texto, &partes).min(MAX_OCORRENCIAS_TEXTO);
            peso * (5 * no_titulo + no_texto)
        })
        .sum()
}

/// Conta a sequência inteira de palavras, nunca pedaço de palavra.
fn contar_ocorrencias(tokens: &[&str], termo: &[&str]) -> u32 {
    if termo.is_empty() || termo.len() > tokens.len() {
        return 0;
    }
    tokens.windows(termo.len()).filter(|janela| *janela == termo).count() as u32
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn classifica_por_titulo_e_palavras() {
        let genero = classificar(
            "Algoritmos em Rust",
            "",
            "algoritmo linguagem de programacao compilador",
        );
        assert_eq!(genero, "Programação e Tecnologia");
    }

    #[test]
    fn cdd_define_genero_direto() {
        assert_eq!(classificar("", "", "CDD: 869.3"), "Literatura e Ficção");
    }

    #[test]
    fn cdd_mais_longo_vence() {
        assert_eq!(classificar("", "", "CDD 150"), "Psicologia e Desenvolvimento Pessoal");
    }

    #[test]
    fn texto_sem_pistas_nao_classifica() {
        assert_eq!(classificar("", "", "o gato subiu no telhado"), SEM_GENERO);
    }

    #[test]
    fn direitos_autorais_nao_viram_direito() {
        let genero = classificar(
            "Todos os direitos reservados. Lei de Direitos Autorais (Lei 9.610/98). Era uma vez uma menina",
            "",
            "",
        );
        assert_eq!(genero, SEM_GENERO);
    }

    fn classificar_arquivo(titulo: &str, arquivo: &str) -> String {
        classificar(&titulo_para_classificar(titulo, Path::new(arquivo)), "", "")
    }

    #[test]
    fn nome_do_arquivo_ajuda_a_classificar() {
        let genero = classificar_arquivo("", "Trabalho Eficaz com Código Legado.pdf");
        assert_eq!(genero, "Programação e Tecnologia");
        assert_eq!(classificar_arquivo("", "Competente-o-Suficiente-ebook.pdf"), SEM_GENERO);
    }

    #[test]
    fn nome_igual_ao_titulo_nao_conta_duas_vezes() {
        assert_eq!(classificar_arquivo("A história de Ana", "A história de Ana.pdf"), SEM_GENERO);
        assert_eq!(
            classificar_arquivo("A história de Ana", "A história de Ana - Autor (Maria Silva).pdf"),
            SEM_GENERO
        );
    }

    #[test]
    fn normalizar_remove_acentos_e_pontuacao() {
        assert_eq!(normalizar("Ação,  RÁPIDA!"), "acao rapida");
    }
}
