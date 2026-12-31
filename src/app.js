const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { open, confirm } = window.__TAURI__.dialog;

const botaoArquivos = document.getElementById("adicionar-arquivos");
const botaoPasta = document.getElementById("adicionar-pasta");
const busca = document.getElementById("busca");
const caixaBusca = document.getElementById("caixa-busca");
const lupa = document.getElementById("lupa");
const botaoFiltros = document.getElementById("abrir-filtros");
const janelaFiltros = document.getElementById("filtros");
const buscaFiltro = document.getElementById("busca-filtro");
const listaGeneros = document.getElementById("generos");
const semFiltro = document.getElementById("sem-filtro");
const janelaGenero = document.getElementById("escolher-genero");
const capaEscolhida = document.getElementById("capa-escolhida");
const paginaGenero = document.getElementById("pagina-genero");
const opcoesGenero = document.getElementById("opcoes-genero");
const botaoConfirmar = document.getElementById("confirmar-genero");
const formNovoFiltro = document.getElementById("novo-filtro");
const campoNovoFiltro = document.getElementById("nome-filtro");
const erroGenero = document.getElementById("erro-genero");
const estante = document.getElementById("estante");
const vazio = document.getElementById("vazio");
const semResultado = document.getElementById("sem-resultado");
const barraStatus = document.getElementById("status");
const listaFalhas = document.getElementById("falhas");

let livros = [];
let generos = [];
let generoEscolhido = null; // null = "Todos"
let livroEscolhido = null; // o livro da janela "Adicionar filtros"
let generoSelecionado = null; // filtro escolhido na janela, ainda não confirmado
let timerStatus = null;
let gerandoCapas = false;
let gerarCapasDeNovo = false;

function criar(tag, classe, texto) {
  const elemento = document.createElement(tag);
  if (classe) elemento.className = classe;
  if (texto) elemento.textContent = texto;
  return elemento;
}

function mostrarStatus(texto, fixo = false) {
  clearTimeout(timerStatus);
  barraStatus.textContent = texto;
  if (!fixo && texto) {
    timerStatus = setTimeout(() => {
      barraStatus.textContent = "";
    }, 8000);
  }
}

// Executa uma ação e mostra o erro na barra de status, se houver.
async function tentar(acao) {
  try {
    await acao();
  } catch (erro) {
    mostrarStatus(`Erro: ${erro}`);
  }
}

async function carregarLivros() {
  livros = await invoke("listar_livros");
  desenhar();
}

function desenhar() {
  // Se o último livro do gênero escolhido saiu, volta para "Todos".
  if (!livros.some((livro) => livro.genero === generoEscolhido)) {
    generoEscolhido = null;
  }
  desenharGeneros();
  desenharEstante();
}

function desenharGeneros() {
  // O botão Filtros mostra o filtro ativo.
  botaoFiltros.textContent = generoEscolhido === null ? "Filtros" : `Filtros: ${generoEscolhido}`;
  const procurado = semAcentos(buscaFiltro.value.trim());
  const botoes = [botaoGenero("Todos", null, livros.length)];
  for (const genero of generos) {
    const total = livros.filter((livro) => livro.genero === genero).length;
    if (total > 0 && semAcentos(genero).includes(procurado)) botoes.push(botaoGenero(genero, genero, total));
  }
  listaGeneros.replaceChildren(...botoes);
  semFiltro.hidden = botoes.length > 1 || procurado === "";
}

function botaoGenero(rotulo, genero, total) {
  const botao = criar("button", genero === generoEscolhido ? "ativo" : "");
  botao.append(criar("span", "", rotulo), criar("span", "", String(total)));
  botao.addEventListener("click", () => {
    generoEscolhido = genero;
    desenhar();
    janelaFiltros.close();
  });
  return botao;
}

function semAcentos(texto) {
  return texto.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

function desenharEstante() {
  const procurado = semAcentos(busca.value.trim());
  const visiveis = livros.filter(
    (livro) =>
      (generoEscolhido === null || livro.genero === generoEscolhido) &&
      semAcentos(`${livro.titulo} ${livro.autor ?? ""}`).includes(procurado),
  );
  vazio.hidden = livros.length > 0;
  semResultado.hidden = livros.length === 0 || visiveis.length > 0;
  estante.replaceChildren(...visiveis.map(criarCartao));
}

// A mesma letra inicial não garante a mesma cor: o título inteiro é usado.
function corDoTitulo(titulo) {
  let soma = 0;
  for (const letra of titulo) {
    soma = (soma * 31 + letra.codePointAt(0)) % 360;
  }
  return `hsl(${soma}, 40%, 38%)`;
}

function criarBlocoColorido(livro) {
  const bloco = criar("div", "capa", livro.titulo);
  bloco.style.backgroundColor = corDoTitulo(livro.titulo);
  bloco.title = livro.caminho;
  return bloco;
}

function criarCapa(livro) {
  if (!livro.capa) return criarBlocoColorido(livro);
  const imagem = criar("img", "capa");
  imagem.src = convertFileSrc(livro.capa);
  imagem.alt = livro.titulo;
  imagem.title = livro.caminho;
  imagem.addEventListener("error", () => imagem.replaceWith(criarBlocoColorido(livro)));
  return imagem;
}

function criarCartao(livro) {
  const cartao = criar("div", livro.arquivo_ausente ? "livro ausente" : "livro");

  const acoes = criar("div", "acoes");
  const abrir = criar("button", "", "Abrir");
  abrir.disabled = livro.arquivo_ausente;
  abrir.addEventListener("click", () => tentar(() => abrirLivro(livro.id)));
  const remover = criar("button", "", "Remover");
  remover.addEventListener("click", () => tentar(() => removerLivro(livro)));
  acoes.append(abrir, remover);

  cartao.append(criarCapa(livro), criar("div", "autor", livro.autor));
  if (livro.arquivo_ausente) {
    cartao.append(criar("div", "aviso", "Arquivo não encontrado"));
  }
  if (livro.genero === "Não classificado") {
    const classificar = criar("button", "classificar", "Classificar");
    classificar.addEventListener("click", () => escolherGenero(livro));
    cartao.append(classificar);
  }
  cartao.append(acoes);
  // Botão direito na capa: corrige o gênero de qualquer livro.
  cartao.addEventListener("contextmenu", (evento) => {
    if (!evento.target.closest(".capa")) return;
    evento.preventDefault();
    escolherGenero(livro);
  });
  return cartao;
}

function escolherGenero(livro) {
  livroEscolhido = livro;
  generoSelecionado = livro.genero;
  botaoConfirmar.disabled = true;
  janelaGenero.setAttribute("aria-label", livro.titulo);
  const capa = criarCapa(livro);
  capa.title = livro.titulo;
  capaEscolhida.replaceChildren(capa);
  const botoes = generos.map((genero) => {
    const botao = criar("button", genero === livro.genero ? "ativo" : "", genero);
    botao.addEventListener("click", () => {
      generoSelecionado = genero;
      for (const outro of opcoesGenero.children) outro.classList.remove("ativo");
      botao.classList.add("ativo");
      botaoConfirmar.disabled = genero === livro.genero;
      botaoConfirmar.scrollIntoView({ block: "nearest" });
    });
    return botao;
  });
  opcoesGenero.replaceChildren(...botoes);
  campoNovoFiltro.value = "";
  erroGenero.textContent = "";
  janelaGenero.showModal();
  paginaGenero.scrollTop = 0;
}

// A barra de status fica atrás da janela: o erro aparece dentro da página.
function mostrarErroGenero(erro) {
  erroGenero.textContent = `Erro: ${erro}`;
  erroGenero.scrollIntoView({ block: "nearest" });
}

async function mudarGenero(id, genero) {
  try {
    await invoke("mudar_genero", { id, genero });
  } catch (erro) {
    mostrarErroGenero(erro);
    return;
  }
  janelaGenero.close();
  await tentar(carregarLivros);
}

async function criarFiltro(evento) {
  evento.preventDefault();
  try {
    await invoke("criar_genero_e_mover", { id: livroEscolhido.id, nome: campoNovoFiltro.value });
  } catch (erro) {
    mostrarErroGenero(erro);
    return;
  }
  janelaGenero.close();
  await tentar(async () => {
    generos = await invoke("listar_generos");
    await carregarLivros();
  });
}

async function removerLivro(livro) {
  const mensagem = `Remover "${livro.titulo}" da biblioteca?\nO arquivo não será apagado do computador.`;
  if (!(await confirm(mensagem))) return;
  await invoke("remover_livro", { id: livro.id });
  await carregarLivros();
  await atualizarUltimoAberto();
}

async function escolherEImportar(pasta) {
  const escolha = await open({
    multiple: true,
    directory: pasta,
    filters: pasta ? undefined : [{ name: "Livros", extensions: ["pdf", "docx"] }],
  });
  if (!escolha) return;
  await importar(escolha);
}

async function importar(caminhos) {
  botaoArquivos.disabled = true;
  botaoPasta.disabled = true;
  listaFalhas.replaceChildren();
  mostrarStatus("Procurando livros...", true);
  try {
    const resumo = await invoke("importar_caminhos", { caminhos });
    mostrarStatus(
      `Importação concluída: ${resumo.adicionados} adicionado(s), ` +
        `${resumo.duplicados} já na biblioteca, ${resumo.falhas.length} com falha.`,
    );
    listaFalhas.append(...resumo.falhas.map((falha) => criar("li", "", falha)));
    await carregarLivros();
    await atualizarUltimoAberto(); // reimportar pode mudar o caminho do livro
    tentar(gerarCapas); // sem await: os botões não esperam as capas
  } finally {
    botaoArquivos.disabled = false;
    botaoPasta.disabled = false;
  }
}

// Nunca roda duas vezes ao mesmo tempo; um pedido durante a execução gera mais uma rodada.
async function gerarCapas() {
  if (gerandoCapas) {
    gerarCapasDeNovo = true;
    return;
  }
  gerandoCapas = true;
  try {
    do {
      gerarCapasDeNovo = false;
      if ((await invoke("gerar_capas")) > 0) {
        await carregarLivros();
        await atualizarUltimoAberto();
      }
    } while (gerarCapasDeNovo);
  } finally {
    gerandoCapas = false;
  }
}

async function reclassificarPendentes() {
  if ((await invoke("reclassificar_pendentes")) > 0) await carregarLivros();
}

async function iniciar() {
  await listen("progresso", ({ payload }) => {
    mostrarStatus(`Importando ${payload.atual} de ${payload.total}: ${payload.nome}`, true);
  });
  generos = await invoke("listar_generos");
  await carregarLivros();
  await restaurarLeitura(); // antes das capas, que podem demorar
  tentar(reclassificarPendentes); // sem await: não atrasa as capas
  await gerarCapas();
}

botaoArquivos.addEventListener("click", () => tentar(() => escolherEImportar(false)));
botaoPasta.addEventListener("click", () => tentar(() => escolherEImportar(true)));
botaoConfirmar.addEventListener("click", () => mudarGenero(livroEscolhido.id, generoSelecionado));
document.querySelector("footer").addEventListener("click", () => {
  mostrarStatus("");
  listaFalhas.replaceChildren();
});
busca.addEventListener("input", () => {
  busca.classList.toggle("com-texto", busca.value !== "");
  desenharEstante();
});
// A lupa abre a busca; ao tirar o mouse com o campo vazio, ela fecha.
lupa.addEventListener("click", () => busca.focus());
caixaBusca.addEventListener("mouseleave", () => {
  if (busca.value === "") busca.blur();
});

botaoFiltros.addEventListener("click", () => {
  buscaFiltro.value = "";
  desenharGeneros();
  janelaFiltros.showModal();
  buscaFiltro.focus();
});
buscaFiltro.addEventListener("input", desenharGeneros);
formNovoFiltro.addEventListener("submit", criarFiltro);

// Fecha a janela só se o clique começou e terminou no fundo.
function fecharAoClicarNoFundo(janela) {
  let cliqueComecouNoFundo = false;
  janela.addEventListener("mousedown", (evento) => {
    cliqueComecouNoFundo = evento.target === janela;
  });
  janela.addEventListener("click", (evento) => {
    if (cliqueComecouNoFundo && evento.target === janela) janela.close();
  });
}
fecharAoClicarNoFundo(janelaFiltros);
fecharAoClicarNoFundo(janelaGenero);

tentar(iniciar);
