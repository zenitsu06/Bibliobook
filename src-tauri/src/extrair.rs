use std::fs::File;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use pdf_extract::{decode_text_string, output_doc_page, Document, PlainTextOutput};
use quick_xml::events::{BytesRef, Event};
use quick_xml::name::QName;
use quick_xml::XmlVersion;
use quick_xml::reader::Reader;

const MAX_PAGINAS_PDF: u32 = 15;
const MAX_CARACTERES_DOCX: usize = 60_000;

pub struct Documento {
    pub titulo: Option<String>,
    pub autor: Option<String>,
    pub metadados: String,
    pub texto: String,
}

/// Metadados do PDF: título, autor e assunto + palavras-chave.
type Info = (Option<String>, Option<String>, String);

pub fn extrair(caminho: &Path) -> Result<Documento, String> {
    let extensao = caminho
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match extensao.as_str() {
        "pdf" => extrair_pdf(caminho),
        "docx" => extrair_docx(caminho),
        _ => Err("formato não suportado".to_string()),
    }
}

fn extrair_pdf(caminho: &Path) -> Result<Documento, String> {
    // pdf-extract pode entrar em pânico com PDFs malformados.
    let doc = catch_unwind(AssertUnwindSafe(|| Document::load(caminho)))
        .map_err(|_| "PDF malformado".to_string())?
        .map_err(|e| format!("não foi possível abrir o PDF: {e}"))?;
    if doc.is_encrypted() {
        return Err("PDF protegido por senha".to_string());
    }
    let (titulo, autor, metadados) =
        catch_unwind(AssertUnwindSafe(|| ler_info_pdf(&doc))).unwrap_or_default();
    Ok(Documento {
        titulo,
        autor,
        metadados,
        texto: texto_pdf(&doc),
    })
}

fn ler_info_pdf(doc: &Document) -> Info {
    let info = match doc
        .trailer
        .get(b"Info")
        .and_then(|o| doc.dereference(o))
        .and_then(|(_, o)| o.as_dict())
    {
        Ok(info) => info,
        Err(_) => return (None, None, String::new()),
    };
    let campo = |chave: &[u8]| {
        info.get(chave)
            .ok()
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| decode_text_string(o).ok())
    };
    let assunto = campo(b"Subject").unwrap_or_default();
    let palavras_chave = campo(b"Keywords").unwrap_or_default();
    let metadados = juntar_metadados(&assunto, &palavras_chave);
    (
        campo(b"Title").and_then(nao_vazio),
        campo(b"Author").and_then(nao_vazio),
        metadados,
    )
}

/// Texto das primeiras páginas; uma página ruim é pulada.
fn texto_pdf(doc: &Document) -> String {
    let mut texto = String::new();
    for pagina in 1..=MAX_PAGINAS_PDF {
        let resultado = catch_unwind(AssertUnwindSafe(|| {
            let mut saida = String::new();
            let resultado_pagina = {
                let mut dispositivo = PlainTextOutput::new(&mut saida);
                output_doc_page(doc, &mut dispositivo, pagina)
            };
            resultado_pagina.map(|_| saida)
        }));
        if let Ok(Ok(conteudo)) = resultado {
            texto.push_str(&conteudo);
            texto.push('\n');
        }
    }
    texto
}

/// Todos os parágrafos do documento, para o leitor.
pub fn paragrafos_docx(caminho: &Path) -> Result<Vec<String>, String> {
    let mut zip = abrir_zip(caminho)?;
    let xml = ler_documento_xml(&mut zip)?;
    Ok(texto_document_xml(&xml, usize::MAX).lines().map(str::to_string).collect())
}

fn abrir_zip(caminho: &Path) -> Result<zip::ZipArchive<File>, String> {
    let arquivo = File::open(caminho).map_err(|e| format!("não foi possível abrir: {e}"))?;
    zip::ZipArchive::new(arquivo).map_err(|e| format!("DOCX inválido: {e}"))
}

fn ler_documento_xml(zip: &mut zip::ZipArchive<File>) -> Result<String, String> {
    ler_zip_texto(zip, "word/document.xml").ok_or_else(|| "DOCX sem word/document.xml".to_string())
}

fn extrair_docx(caminho: &Path) -> Result<Documento, String> {
    let mut zip = abrir_zip(caminho)?;
    let (titulo, autor, metadados) = match ler_zip_texto(&mut zip, "docProps/core.xml") {
        Some(xml) => ler_core_xml(&xml),
        None => (None, None, String::new()),
    };
    let xml_documento = ler_documento_xml(&mut zip)?;
    Ok(Documento {
        titulo,
        autor,
        metadados,
        texto: texto_document_xml(&xml_documento, MAX_CARACTERES_DOCX),
    })
}

fn ler_zip_texto(zip: &mut zip::ZipArchive<File>, nome: &str) -> Option<String> {
    let mut entrada = zip.by_name(nome).ok()?;
    let mut conteudo = String::new();
    entrada.read_to_string(&mut conteudo).ok()?;
    Some(conteudo)
}

fn ler_core_xml(xml: &str) -> Info {
    let titulo = nao_vazio(texto_da_tag(xml, b"dc:title"));
    let autor = nao_vazio(texto_da_tag(xml, b"dc:creator"));
    let metadados = juntar_metadados(
        &texto_da_tag(xml, b"dc:subject"),
        &texto_da_tag(xml, b"cp:keywords"),
    );
    (titulo, autor, metadados)
}

/// Assunto e palavras-chave em uma única string; partes vazias são ignoradas.
fn juntar_metadados(assunto: &str, palavras_chave: &str) -> String {
    [assunto, palavras_chave]
        .into_iter()
        .filter(|parte| !parte.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Junta o texto de todas as ocorrências de uma tag, como `dc:title`.
fn texto_da_tag(xml: &str, tag: &[u8]) -> String {
    let mut leitor = Reader::from_reader(xml.as_bytes());
    let mut buf = Vec::new();
    let mut dentro = false;
    let mut valor = String::new();
    loop {
        match leitor.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if nome_e_tag(e.name(), tag) => dentro = true,
            Ok(Event::End(e)) if nome_e_tag(e.name(), tag) => break,
            Ok(Event::Text(t)) if dentro => valor.push_str(&t.xml_content(XmlVersion::Implicit1_0)),
            Ok(Event::GeneralRef(r)) if dentro => valor.push_str(&texto_da_entidade(r)),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    valor
}

/// Texto dos `w:t`, com quebra de linha a cada `w:p`, até o limite de caracteres.
fn texto_document_xml(xml: &str, limite: usize) -> String {
    let mut leitor = Reader::from_reader(xml.as_bytes());
    let mut buf = Vec::new();
    let mut dentro_de_texto = false;
    let mut texto = String::new();
    let mut quantidade = 0;
    while quantidade < limite {
        let pedaco = match leitor.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if nome_e_tag(e.name(), b"w:t") => {
                dentro_de_texto = true;
                None
            }
            Ok(Event::End(e)) if nome_e_tag(e.name(), b"w:t") => {
                dentro_de_texto = false;
                None
            }
            Ok(Event::End(e)) if nome_e_tag(e.name(), b"w:p") => Some("\n".to_string()),
            Ok(Event::Empty(e)) if nome_e_tag(e.name(), b"w:br") => Some("\n".to_string()),
            Ok(Event::Empty(e)) if nome_e_tag(e.name(), b"w:tab") => Some("\t".to_string()),
            Ok(Event::Text(t)) if dentro_de_texto => Some(t.xml_content(XmlVersion::Implicit1_0).into_owned()),
            Ok(Event::GeneralRef(r)) if dentro_de_texto => Some(texto_da_entidade(r)),
            Ok(Event::Eof) | Err(_) => break,
            _ => None,
        };
        if let Some(pedaco) = pedaco {
            quantidade += pedaco.chars().count();
            texto.push_str(&pedaco);
        }
        buf.clear();
    }
    texto
}

/// Converte `&amp;`, `&#233;` etc. no caractere correspondente.
fn texto_da_entidade(referencia: BytesRef<'_>) -> String {
    if let Ok(Some(caractere)) = referencia.resolve_char_ref() {
        return caractere.to_string();
    }
    match referencia.into_inner().as_ref() {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => "",
    }
    .to_string()
}

fn nao_vazio(valor: String) -> Option<String> {
    let aparado = valor.trim();
    (!aparado.is_empty()).then(|| aparado.to_string())
}

fn nome_e_tag(nome: QName<'_>, tag: &[u8]) -> bool {
    let bytes = nome.0.as_bytes();
    bytes == tag
}

#[cfg(test)]
mod testes {
    use std::io::Write;

    use super::*;

    #[test]
    fn le_os_paragrafos_de_um_docx() {
        let caminho = std::env::temp_dir().join(format!("bibliobook-paragrafos-{}.docx", std::process::id()));
        let mut zip = zip::ZipWriter::new(File::create(&caminho).unwrap());
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        // O primeiro parágrafo passa do limite usado na classificação: o leitor não pode cortar.
        let longo = "a".repeat(MAX_CARACTERES_DOCX + 1);
        let xml = format!(
            "<w:document><w:body><w:p><w:r><w:t>{longo}</w:t></w:r></w:p>\
             <w:p><w:r><w:t>Fim &amp; pronto</w:t></w:r></w:p>\
             <w:p><w:r><w:t>Linha</w:t><w:br/><w:t>Outra</w:t></w:r></w:p></w:body></w:document>"
        );
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap();

        assert_eq!(
            paragrafos_docx(&caminho).unwrap(),
            vec![longo, "Fim & pronto".to_string(), "Linha".to_string(), "Outra".to_string()]
        );

        std::fs::remove_file(&caminho).unwrap();
    }
}
