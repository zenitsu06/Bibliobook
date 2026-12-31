//! Desenha páginas de PDF como imagens PNG (usa o leitor de PDF do Windows).

use std::fs;
use std::path::Path;

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::core::HSTRING;

const LARGURA_DA_CAPA: u32 = 300;

pub fn gerar_capa(pdf: &Path, destino: &Path) -> Result<(), String> {
    let png = renderizar(pdf, 0, LARGURA_DA_CAPA)?;

    // Grava em um temporário para nunca deixar uma capa pela metade.
    let temporario = destino.with_extension("tmp");
    fs::write(&temporario, png)
        .and_then(|()| fs::rename(&temporario, destino))
        .map_err(|e| format!("não foi possível gravar a capa: {e}"))
}

/// Altura dividida pela largura de cada página, para reservar o espaço na tela.
pub fn proporcoes(caminho: &Path) -> Result<Vec<f32>, String> {
    let documento = abrir(caminho)?;
    ler_proporcoes(&documento).map_err(erro)
}

/// Uma página (a primeira é a 0) como PNG com a largura pedida.
pub fn renderizar(caminho: &Path, pagina: u32, largura: u32) -> Result<Vec<u8>, String> {
    let documento = abrir(caminho)?;
    renderizar_pagina(&documento, pagina, largura).map_err(erro)
}

fn abrir(caminho: &Path) -> Result<PdfDocument, String> {
    // O Windows exige caminho absoluto e só com `\`.
    let caminho = std::path::absolute(caminho).map_err(|e| format!("caminho inválido: {e}"))?;
    let carregar = || -> windows::core::Result<PdfDocument> {
        let arquivo = StorageFile::GetFileFromPathAsync(&HSTRING::from(caminho.as_path()))?.join()?;
        PdfDocument::LoadFromFileAsync(&arquivo)?.join()
    };
    carregar().map_err(erro)
}

fn erro(e: windows::core::Error) -> String {
    format!("não foi possível ler o PDF (pode estar protegido por senha ou danificado): {e}")
}

fn ler_proporcoes(documento: &PdfDocument) -> windows::core::Result<Vec<f32>> {
    (0..documento.PageCount()?)
        .map(|indice| {
            let tamanho = documento.GetPage(indice)?.Size()?;
            Ok(tamanho.Height / tamanho.Width)
        })
        .collect()
}

fn renderizar_pagina(documento: &PdfDocument, pagina: u32, largura: u32) -> windows::core::Result<Vec<u8>> {
    let pagina = documento.GetPage(pagina)?;

    // A saída padrão do renderizador é PNG.
    let opcoes = PdfPageRenderOptions::new()?;
    opcoes.SetDestinationWidth(largura)?;
    let imagem = InMemoryRandomAccessStream::new()?;
    pagina.RenderWithOptionsToStreamAsync(&imagem, &opcoes)?.join()?;

    let tamanho = imagem.Size()? as u32;
    let leitor = DataReader::CreateDataReader(&imagem.GetInputStreamAt(0)?)?;
    leitor.LoadAsync(tamanho)?.join()?;
    let mut bytes = vec![0; tamanho as usize];
    leitor.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// PDF de uma página em branco, com as posições do xref calculadas.
    fn pdf_minimo() -> Vec<u8> {
        let objetos = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut posicoes = Vec::new();
        for (indice, objeto) in objetos.iter().enumerate() {
            posicoes.push(pdf.len());
            pdf += &format!("{} 0 obj\n{objeto}\nendobj\n", indice + 1);
        }
        let inicio_xref = pdf.len();
        pdf += &format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1);
        for posicao in posicoes {
            pdf += &format!("{posicao:010} 00000 n \n");
        }
        pdf += &format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{inicio_xref}\n%%EOF\n",
            objetos.len() + 1
        );
        pdf.into_bytes()
    }

    #[test]
    fn gera_png_de_pdf_e_recusa_outros_arquivos() {
        let pasta = std::env::temp_dir().join(format!("bibliobook-capa-{}", std::process::id()));
        fs::create_dir_all(&pasta).unwrap();
        let pdf = pasta.join("livro.pdf");
        let falso = pasta.join("falso.pdf");
        let destino = pasta.join("capa.png");
        fs::write(&pdf, pdf_minimo()).unwrap();
        fs::write(&falso, "isto não é um PDF").unwrap();

        gerar_capa(&pdf, &destino).unwrap();
        assert!(fs::read(&destino).unwrap().starts_with(b"\x89PNG"));
        assert!(gerar_capa(&falso, &pasta.join("falso.png")).is_err());

        let alturas = proporcoes(&pdf).unwrap();
        assert!(alturas.len() == 1 && (alturas[0] - 1.5).abs() < 0.001);
        assert!(renderizar(&pdf, 0, 100).unwrap().starts_with(b"\x89PNG"));
        assert!(renderizar(&pdf, 1, 100).is_err());
        assert!(proporcoes(&falso).is_err());

        fs::remove_dir_all(&pasta).unwrap();
    }
}
