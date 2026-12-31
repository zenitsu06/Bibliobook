#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod biblioteca;
mod classificar;
mod extrair;
mod importar;
mod pdf;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::biblioteca::{Leitura, Livro};
use crate::importar::{travar, Resumo};

type Banco<'a> = State<'a, Mutex<Connection>>;

#[derive(Serialize, Clone)]
struct Progresso {
    atual: usize,
    total: usize,
    nome: String,
}

/// O que o leitor precisa para mostrar um livro.
#[derive(Serialize)]
struct Leitor {
    titulo: String,
    tipo: &'static str,
    pagina: u32,
    /// Só PDF: altura/largura de cada página.
    proporcoes: Vec<f32>,
    /// Só DOCX.
    paragrafos: Vec<String>,
}

fn eh_pdf(caminho: &Path) -> bool {
    caminho.extension().is_some_and(|extensao| extensao.eq_ignore_ascii_case("pdf"))
}

fn pasta_das_capas(app: &AppHandle) -> Result<PathBuf, String> {
    let pasta_dados = app.path().app_data_dir().map_err(|e| format!("pasta de dados indisponível: {e}"))?;
    Ok(pasta_dados.join("capas"))
}

fn arquivo_da_capa(pasta: &Path, hash: &str) -> PathBuf {
    pasta.join(format!("{hash}.png"))
}

#[tauri::command]
fn listar_livros(app: AppHandle, banco: Banco) -> Result<Vec<Livro>, String> {
    let pasta = pasta_das_capas(&app)?;
    let mut livros = biblioteca::listar(&travar(&banco))?;
    for livro in &mut livros {
        let capa = arquivo_da_capa(&pasta, &livro.hash);
        livro.capa = capa.exists().then(|| capa.to_string_lossy().into_owned());
    }
    Ok(livros)
}

/// Gera as capas que faltam e devolve quantas foram geradas.
#[tauri::command]
async fn gerar_capas(app: AppHandle) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pasta = pasta_das_capas(&app)?;
        fs::create_dir_all(&pasta).map_err(|e| format!("não foi possível criar a pasta de capas: {e}"))?;
        // O banco é liberado antes de renderizar, que pode demorar.
        let livros = biblioteca::listar(&travar(&app.state::<Mutex<Connection>>()))?;

        let mut geradas = 0;
        for livro in livros {
            let caminho = Path::new(&livro.caminho);
            let destino = arquivo_da_capa(&pasta, &livro.hash);
            // PDF protegido ou com erro fica sem capa.
            if eh_pdf(caminho) && !livro.arquivo_ausente && !destino.exists() && pdf::gerar_capa(caminho, &destino).is_ok() {
                geradas += 1;
            }
        }
        Ok(geradas)
    })
    .await
    .map_err(|e| format!("a geração de capas falhou: {e}"))?
}

#[tauri::command]
fn listar_generos(banco: Banco) -> Result<Vec<String>, String> {
    biblioteca::listar_generos(&travar(&banco))
}

#[tauri::command]
fn criar_genero_e_mover(banco: Banco, id: i64, nome: String) -> Result<String, String> {
    biblioteca::criar_genero_e_mover(&travar(&banco), id, &nome)
}

#[tauri::command]
fn mudar_genero(banco: Banco, id: i64, genero: String) -> Result<(), String> {
    biblioteca::mudar_genero(&travar(&banco), id, &genero)
}

#[tauri::command]
async fn reclassificar_pendentes(app: AppHandle) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        importar::reclassificar_pendentes(&app.state::<Mutex<Connection>>())
    })
    .await
    .map_err(|e| format!("a reclassificação falhou: {e}"))?
}

#[tauri::command]
async fn importar_caminhos(app: AppHandle, caminhos: Vec<String>) -> Result<Resumo, String> {
    // Fora da thread principal para a janela continuar respondendo.
    tauri::async_runtime::spawn_blocking(move || {
        let caminhos: Vec<PathBuf> = caminhos.into_iter().map(PathBuf::from).collect();
        let arquivos = importar::listar_livros_em(&caminhos);
        let banco = app.state::<Mutex<Connection>>();
        importar::importar(&banco, &arquivos, |atual, total, nome| {
            let progresso = Progresso { atual, total, nome: nome.to_string() };
            // Falhar ao avisar a tela não deve parar a importação.
            let _ = app.emit("progresso", progresso);
        })
    })
    .await
    .map_err(|e| format!("a importação falhou: {e}"))
}

/// Remove só da biblioteca; o arquivo continua no computador.
#[tauri::command]
fn remover_livro(app: AppHandle, banco: Banco, id: i64) -> Result<(), String> {
    let conexao = travar(&banco);
    let hash = biblioteca::hash_de(&conexao, id)?;
    biblioteca::remover(&conexao, id)?;
    // A capa é só um cache do app; se não der para apagar, o livro já foi removido.
    if let Ok(pasta) = pasta_das_capas(&app) {
        let _ = fs::remove_file(arquivo_da_capa(&pasta, &hash));
    }
    Ok(())
}

/// Caminho do arquivo de um livro, se ele ainda existir no computador.
fn arquivo_do_livro(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    let caminho = biblioteca::caminho_de(&travar(&app.state::<Mutex<Connection>>()), id)?;
    if !Path::new(&caminho).exists() {
        return Err(format!("arquivo não encontrado: {caminho}"));
    }
    Ok(PathBuf::from(caminho))
}

#[tauri::command]
async fn abrir_leitor(app: AppHandle, id: i64) -> Result<Leitor, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let caminho = arquivo_do_livro(&app, id)?;
        let (tipo, proporcoes, paragrafos) = if eh_pdf(&caminho) {
            ("pdf", pdf::proporcoes(&caminho)?, Vec::new())
        } else {
            ("docx", Vec::new(), extrair::paragrafos_docx(&caminho)?)
        };
        let total = proporcoes.len().max(paragrafos.len()) as u32;

        // A leitura só é registrada depois que o documento abriu.
        let banco = app.state::<Mutex<Connection>>();
        let conexao = travar(&banco);
        let titulo = biblioteca::titulo_de(&conexao, id)?;
        let pagina = biblioteca::abrir_leitura(&conexao, id)?.min(total.saturating_sub(1));
        Ok(Leitor { titulo, tipo, pagina, proporcoes, paragrafos })
    })
    .await
    .map_err(|e| format!("não foi possível abrir o livro: {e}"))?
}

#[tauri::command]
async fn pagina_pdf(app: AppHandle, id: i64, pagina: u32, largura: u32) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // O banco é liberado antes de renderizar.
        let caminho = arquivo_do_livro(&app, id)?;
        pdf::renderizar(&caminho, pagina, largura.clamp(1, 1800)).map(Response::new)
    })
    .await
    .map_err(|e| format!("não foi possível mostrar a página: {e}"))?
}

#[tauri::command]
fn salvar_posicao(banco: Banco, id: i64, pagina: u32) -> Result<(), String> {
    biblioteca::salvar_posicao(&travar(&banco), id, pagina)
}

#[tauri::command]
fn fechar_leitor(banco: Banco, id: i64) -> Result<(), String> {
    biblioteca::fechar_leitura(&travar(&banco), id)
}

#[tauri::command]
fn ultima_leitura(banco: Banco) -> Result<Option<Leitura>, String> {
    biblioteca::ultima_leitura(&travar(&banco))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let conexao = biblioteca::abrir(&app.path().app_data_dir()?)?;
            app.manage(Mutex::new(conexao));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            listar_livros,
            listar_generos,
            mudar_genero,
            criar_genero_e_mover,
            reclassificar_pendentes,
            gerar_capas,
            importar_caminhos,
            remover_livro,
            abrir_leitor,
            pagina_pdf,
            salvar_posicao,
            fechar_leitor,
            ultima_leitura
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o BiblioBook");
}
