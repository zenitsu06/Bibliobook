// Leitor interno. Usa funções de app.js (invoke, criar, tentar...) só dentro das funções daqui.

const cabecalho = document.querySelector("header");
const conteudo = document.getElementById("conteudo");
const secaoLeitor = document.getElementById("leitor");
const tituloLeitor = document.getElementById("titulo-leitor");
const posicaoLeitor = document.getElementById("posicao-leitor");
const areaLeitor = document.getElementById("area-leitor");
const blocoUltimoAberto = document.getElementById("ultimo-aberto");

// Livro aberto no leitor, ou null. No PDF cada bloco é uma página; no DOCX, um parágrafo.
let leitura = null;
let abrindoLivro = false;
let esperaParaSalvar;

async function abrirLivro(id) {
  if (abrindoLivro) return; // evita abrir dois livros ao mesmo tempo
  abrindoLivro = true;
  try {
    mostrarStatus("");
    mostrarLeitor(id, await invoke("abrir_leitor", { id }));
  } finally {
    abrindoLivro = false;
  }
}

function mostrarLeitor(id, dados) {
  fecharDocumento();
  const ehPdf = dados.tipo === "pdf";
  const blocos = ehPdf
    ? dados.proporcoes.map(criarPagina)
    : dados.paragrafos.map((paragrafo) => criar("p", "", paragrafo));
  const documento = { id, ehPdf, blocos, pagina: dados.pagina, perto: new Set() };

  const fragmento = document.createDocumentFragment();
  for (const bloco of blocos) fragmento.append(bloco);
  areaLeitor.replaceChildren(fragmento);
  tituloLeitor.textContent = dados.titulo;

  // O leitor precisa estar visível para a rolagem funcionar.
  janelaFiltros.close();
  janelaGenero.close();
  cabecalho.hidden = true;
  conteudo.hidden = true;
  secaoLeitor.hidden = false;
  areaLeitor.scrollTop = 0;
  const bloco = blocos[dados.pagina];
  if (bloco) {
    bloco.scrollIntoView({ block: bloco.offsetHeight < areaLeitor.clientHeight ? "center" : "start" });
  }

  // Só a partir daqui a rolagem salva a posição.
  leitura = documento;
  mostrarPosicao();
  if (ehPdf) observarPaginas(documento);
  areaLeitor.focus({ preventScroll: true });
}

function criarPagina(proporcao, indice) {
  const pagina = criar("div", "pagina");
  pagina.style.aspectRatio = 1 / proporcao;
  pagina.dataset.indice = indice;
  return pagina;
}

// Mantém carregadas só as páginas próximas da área visível, para poupar memória.
function observarPaginas(documento) {
  documento.observador = new IntersectionObserver(
    (entradas) => {
      for (const { target, isIntersecting } of entradas) {
        const indice = Number(target.dataset.indice);
        if (isIntersecting) {
          documento.perto.add(indice);
        } else {
          documento.perto.delete(indice);
          descartarPagina(target);
        }
      }
      tentar(() => carregarPaginas(documento));
    },
    { root: areaLeitor, rootMargin: "100% 0px" },
  );
  for (const bloco of documento.blocos) documento.observador.observe(bloco);
}

// Renderiza uma página por vez, começando pela mais próxima da atual.
async function carregarPaginas(documento) {
  if (documento.carregando) return;
  documento.carregando = true;
  try {
    while (documento === leitura) {
      const distancia = (indice) => Math.abs(indice - documento.pagina);
      const indice = [...documento.perto]
        .filter((i) => !documento.blocos[i].hasChildNodes())
        .sort((a, b) => distancia(a) - distancia(b))[0];
      if (indice === undefined) break;
      await carregarPagina(documento, indice);
    }
  } finally {
    documento.carregando = false;
  }
}

async function carregarPagina(documento, indice) {
  const bloco = documento.blocos[indice];
  const largura = Math.min(1800, Math.round(900 * window.devicePixelRatio));
  // A resposta é descartada se o livro foi fechado ou a página já ficou longe.
  const aindaServe = () => documento === leitura && documento.perto.has(indice);
  try {
    const bytes = await invoke("pagina_pdf", { id: documento.id, pagina: indice, largura });
    if (!aindaServe()) return;
    const imagem = criar("img");
    imagem.alt = `Página ${indice + 1}`;
    imagem.src = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
    bloco.replaceChildren(imagem);
  } catch (erro) {
    if (aindaServe()) bloco.textContent = `Não foi possível mostrar a página: ${erro}`;
  }
}

function descartarPagina(bloco) {
  const imagem = bloco.querySelector("img");
  if (imagem) URL.revokeObjectURL(imagem.src);
  bloco.replaceChildren();
}

// A página atual é a que cruza o meio da área visível.
function paginaAtual() {
  const noFim = areaLeitor.scrollTop > 0 && areaLeitor.scrollTop + areaLeitor.clientHeight >= areaLeitor.scrollHeight - 1;
  if (noFim) return Math.max(0, leitura.blocos.length - 1);
  const area = areaLeitor.getBoundingClientRect();
  const meio = area.top + area.height / 2;
  const indice = leitura.blocos.findIndex((bloco) => bloco.getBoundingClientRect().bottom > meio);
  return indice === -1 ? Math.max(0, leitura.blocos.length - 1) : indice;
}

function mostrarPosicao() {
  posicaoLeitor.textContent = leitura.ehPdf ? `Página ${leitura.pagina + 1} de ${leitura.blocos.length}` : "";
}

function aoRolar() {
  if (!leitura) return;
  leitura.pagina = paginaAtual();
  mostrarPosicao();
  const { id, pagina } = leitura;
  clearTimeout(esperaParaSalvar);
  esperaParaSalvar = setTimeout(() => tentar(() => invoke("salvar_posicao", { id, pagina })), 300);
}

// Libera a memória do livro aberto e cancela o salvamento pendente.
function fecharDocumento() {
  clearTimeout(esperaParaSalvar);
  if (!leitura) return;
  leitura.observador?.disconnect();
  if (leitura.ehPdf) leitura.blocos.forEach(descartarPagina);
  areaLeitor.replaceChildren();
  leitura = null;
}

async function voltarParaEstante() {
  if (!leitura) return;
  const { id, pagina } = leitura;
  fecharDocumento();
  secaoLeitor.hidden = true;
  cabecalho.hidden = false;
  conteudo.hidden = false;
  await invoke("salvar_posicao", { id, pagina });
  await invoke("fechar_leitor", { id });
  await atualizarUltimoAberto();
}

// Desenha o bloco "Último livro aberto" da lateral e devolve a última leitura.
async function atualizarUltimoAberto() {
  const ultima = await invoke("ultima_leitura");
  blocoUltimoAberto.replaceChildren();
  if (!ultima) return ultima;

  const botao = criar("button");
  const livro = livros.find((livro) => livro.id === ultima.id);
  if (livro) {
    botao.append(criarCapa(livro));
    if (livro.caminho.toLowerCase().endsWith(".pdf")) {
      botao.append(criar("small", "", `Página ${ultima.pagina + 1}`));
    }
  } else {
    botao.append(criar("span", "", ultima.titulo));
  }
  botao.title = ultima.titulo;
  botao.setAttribute("aria-label", ultima.titulo);
  botao.addEventListener("click", () => tentar(() => abrirLivro(ultima.id)));
  blocoUltimoAberto.append(criar("h2", "", "Último livro aberto"), botao);
  return ultima;
}

// Se o app foi fechado com um livro aberto, volta para ele.
async function restaurarLeitura() {
  const ultima = await atualizarUltimoAberto();
  if (!ultima?.aberto) return;
  try {
    await abrirLivro(ultima.id);
  } catch (erro) {
    await invoke("fechar_leitor", { id: ultima.id });
    mostrarStatus(`Erro: ${erro}`);
  }
}

areaLeitor.addEventListener("scroll", aoRolar);
document.getElementById("voltar").addEventListener("click", () => tentar(voltarParaEstante));
document.addEventListener("keydown", (evento) => {
  if (evento.key === "Escape" && !document.querySelector("dialog[open]")) tentar(voltarParaEstante);
});
