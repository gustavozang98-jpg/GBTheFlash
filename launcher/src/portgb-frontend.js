import B from './schema-f10.json';
import $ from './schema-inicializacao.json';
(function(){const a=document.createElement("link").relList;if(a&&a.supports&&a.supports("modulepreload"))return;for(const r of document.querySelectorAll('link[rel="modulepreload"]'))t(r);new MutationObserver(r=>{for(const l of r)if(l.type==="childList")for(const d of l.addedNodes)d.tagName==="LINK"&&d.rel==="modulepreload"&&t(d)}).observe(document,{childList:!0,subtree:!0});function o(r){const l={};return r.integrity&&(l.integrity=r.integrity),r.referrerPolicy&&(l.referrerPolicy=r.referrerPolicy),r.crossOrigin==="use-credentials"?l.credentials="include":r.crossOrigin==="anonymous"?l.credentials="omit":l.credentials="same-origin",l}function t(r){if(r.ep)return;r.ep=!0;const l=o(r);fetch(r.href,l)}})();async function i(e,a={},o){const invoke=window.__TAURI_INTERNALS__.invoke;if(e==="status"||e.startsWith("portgb_"))return invoke("portgb_api",{command:e,args:a});return invoke(e,a,o)}function j(e){if(e!==void 0){if(typeof e=="string")return e;if("ok"in e&&"cancel"in e)return{OkCancelCustom:[e.ok,e.cancel]};if("yes"in e&&"no"in e&&"cancel"in e)return{YesNoCancelCustom:[e.yes,e.no,e.cancel]};if("ok"in e)return{OkCustom:e.ok}}}async function z(e={}){return typeof e=="object"&&Object.freeze(e),await i("plugin:dialog|open",{options:e})}async function C(e,a){return await i("plugin:dialog|message",{message:e,title:a?.title,kind:a?.kind,buttons:j(a?.buttons)})}async function L(e,a){const o=typeof a=="string"?{title:a}:a,t=o?.okLabel||o?.cancelLabel,r=o?.okLabel??"Yes";return await C(e,{title:o?.title,kind:o?.kind,buttons:t?{ok:r,cancel:o.cancelLabel??"No"}:"YesNo"})===r}const w=document.querySelector("#app"),E=["Tela","Imagem","Reconstrução","NVIDIA e quadros","Câmera","Controles","Inicialização"],M=["Jogar","Mods","Configurações","Sistema","Registros"];let c="Jogar",v="Tela",p=localStorage.getItem("portgb-profile")==="series-s"?"series-s":"series-x",s=null,m=!1,k="",A=!1;const u=e=>String(e??"").replace(/[&<>"']/g,a=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"})[a]),x=e=>`<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${e}</svg>`,F=x('<path d="M8 5l12 7-12 7z" fill="currentColor" stroke="none"/>'),O={default:"Padrão",on:"Ligado",off:"Desligado",auto:"Automático",true:"Ligado",false:"Desligado",borderless:"Sem bordas",windowed:"Janela",native:"Nativo",quality:"Qualidade",balanced:"Equilibrado",performance:"Desempenho","ultra quality":"Ultra qualidade","ultra performance":"Ultra desempenho",full:"Completo","1 level down":"1 nível abaixo","2 levels down":"2 níveis abaixo","A legacy":"A Legado","B small fp8":"B Small FP8","nvidia ngx":"NVIDIA NGX",opennr:"openNR","Style A":"Estilo A","Style B":"Estilo B","Style C":"Estilo C",real:"Real",synced:"Sincronizada",cas:"CAS",rcas:"RCAS",jogo:"Jogo","câmera do jogo":"Câmera do jogo",boot:"Inicialização","modo comum":"Modo geral","DLSS where the card has it, else FSR":"DLSS ou FSR, conforme a GPU","DLSS sharpening strength":"Força da nitidez DLSS","DLSS filter":"Filtro DLSS",launcher:"Configuração inicial do launcher"},_=e=>O[e]??e;function G(e){const o={"modo comum":{key:"upscaler_mode",label:"modo geral"},"DLSS sharpening strength":{key:"upscaler_sharpening",label:"nitidez DLSS"},"DLSS filter":{key:"upscaler_sharpener",label:"filtro DLSS"}}[e];if(o){const t=s?.settings[o.key],r=t&&t!=="default"?t:B.find(l=>l.key===o.key)?.defaultValue;return r&&r!=="default"?`Padrão (${o.label}: ${_(r)})`:`Padrão (${o.label})`}return`Padrão (${e==="default"?"automático do runtime":_(e)})`}function n(e,a=!1){k=e,A=a;const o=document.querySelector("#notice");o&&(o.hidden=!e,o.className="notice"+(a?" error":""),o.textContent=e)}function V(){return!!s?.gameValid&&!!s.python&&!!s.runtime}function T(){return`<div class="titlebar" data-tauri-drag-region><div class="win-controls">
    <button class="win-btn" data-window="minimize" title="Minimizar" aria-label="Minimizar">─</button>
    <button class="win-btn" data-window="maximize" title="Maximizar" aria-label="Maximizar">□</button>
    <button class="win-btn close" data-window="close" title="Fechar" aria-label="Fechar">×</button>
  </div></div>
  <header class="top">
    <div class="brand" data-tauri-drag-region><img class="brand-mark" src="/brand/portgb-animado.gif" alt="PortGB The Flash" /></div>
    <nav class="nav" aria-label="Navegação"><span class="slab"></span>
      ${M.map(e=>`<button class="nv" data-page="${e}" aria-current="${c===e?"page":"false"}" aria-selected="${c===e}">${e}</button>`).join("")}
    </nav><div class="grow" data-tauri-drag-region></div>
    <div class="port-badge"><i></i> PORTGB</div>
  </header>`}function X(){return c!=="Configurações"?"":`<div class="tabs"><div class="tab-track"><span class="ul"></span>${E.map(e=>`<button class="tab" data-category="${e}" aria-selected="${e===v}">${e}</button>`).join("")}</div></div>`}function S(e,a){return`<div class="page-head"><h1 class="page-title">${e}</h1><p class="page-meta">${a}</p></div>`}function U(){return S("Jogar","Escolha o perfil e inicie o PortGB The Flash.")+`<section class="flash-hero"><div class="hero-art"><img src="/brand/portgb-animado.gif" alt="PortGB The Flash"></div>
    <div class="hero-caption"><span class="hero-kicker">PORTGB THE FLASH</span><span>Launcher para Windows</span></div></section>
  ${portgbSaveControl()}
  ${portgbPresenceControl()}
  <div class="section-title">Perfil do console</div>
  <div class="profile-grid">${[["series-x","Series X","Perfil Series X"],["series-s","Series S","Perfil Series S"]].map(([e,a,o])=>`<button class="profile-card ${p===e?"selected":""}" data-profile="${e}" aria-pressed="${p===e}">
      <span class="profile-icon">${x('<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M10 7h4M10 17h4"/>')}</span>
      <span><strong>${a}</strong><small>${o}</small></span><span class="profile-check">${p===e?"●":""}</span></button>`).join("")}</div>
  ${portgbModeControl()}
  <div class="section-title">Preparação</div>
  <div class="flat-rows inset">${b("Arquivos do runtime",!!s?.runtime)}${b("Python",!!s?.python)}${b("Pasta do GTA",!!s?.gameValid)}</div>`}function b(e,a){return`<div class="check-row"><span>${e}</span><span class="status-pill ${a?"ok":"warn"}">${a?"Pronto":"Pendente"}</span></div>`}function H(){const e=v==="Inicialização",o=(e?$:B.filter(t=>t.category===v&&t.key!=="random_weather")).map(t=>{const r=e?s?.startup[t.key]:s?.settings[t.key],l="defaultValue"in t?String(t.defaultValue):"jogo",d=portgbEffectiveChoice(t,r??(t.choices.includes("default")?"default":l),e),D=e||"when"in t&&t.when==="Start"?"Requer nova sessão.":"when"in t&&t.when==="Now"?"Pode ser aplicada pelo runtime durante a sessão.":"",q=portgbChoices(t,d,e),R=false,P=e&&t.key==="coleta_automatica"&&!s?.collector?" Coletor local ausente. Reinstale para ativar.":"";return`<div class="setting-row"><div class="setting-info"><label class="setting-label" for="opt-${t.key}">${u(t.label)}</label>
      <div class="setting-desc">${u(t.about)} ${u(D)}${u(P)}</div></div>
      <div class="setting-control-cell"><div class="select-wrap"><select id="opt-${t.key}" data-option="${t.key}" ${e?'data-startup="true"':""} ${m||s?.running||R?"disabled":""}>
      ${q.map(h=>`<option value="${u(h)}" ${h===d?"selected":""} ${t.choices.includes(h)?"":"disabled"}>${u(portgbOptionLabel(t,h,e,l))}</option>`).join("")}
      </select></div></div></div>`}).join("");return S("Configurações","Padrão mostra a política inicial do F10. Valores herdados do jogo ou do monitor são resolvidos na sessão. Durante a partida, use F10 para alterar as opções.")+`<div class="flat-rows inset">${o}</div>`}function J(){return S("Sistema","Gerencie a localização do GTA e confira os arquivos usados pelo launcher.")+`<div class="section-title">Pasta do jogo</div><div class="system-card"><div class="setting-label">Executável do GTA</div>
    <p class="path-text">${u(s?.game||"Ainda não selecionado")}</p>
    <button class="btn primary" id="choose" ${m||s?.running?"disabled":""}>Selecionar executável</button></div>
    <div class="section-title">Instalação</div><div class="flat-rows inset">
    <div class="check-row"><span>PortGB</span><span class="path-text">${u(s?.root)}</span></div>
    ${b("Runtime",!!s?.runtime)}${b("Python",!!s?.python)}</div>`}function W(){return S("Registros","Última saída do processo iniciado pelo launcher.")+'<div class="system-card"><pre class="log-view" id="log-view">Carregando…</pre><button class="btn" id="refresh-log">Atualizar</button></div>'}function g(){w.innerHTML=`<div class="app-frame">${T()}${X()}
    <main class="canvas"><div class="canvas-inner"><div id="notice" class="notice ${A?"error":""}" ${k?"":"hidden"}>${u(k)}</div>
      <div id="pane">${c==="Jogar"?U():c==="Configurações"?portgbSettingsPage():c==="Sistema"?J():c==="Mods"?portgbModsPage():W()}</div>
    </div></main>
    <footer class="actionbar"><div class="foot-status"><span class="dot ${V()?"ok":"warn"}"></span>
      <strong>${s?.running?"Sessão em execução":V()?"Pronto para jogar":"Configure a instalação"}</strong>
      <span class="footer-detail">· ${p==="series-x"?"Series X":"Series S"}</span></div>
      ${s?.running?'<button class="btn" id="inspect-session">Ver sessão</button>':""}
      <button class="btn primary btn-launch" id="launch" ${!V()||s?.running||m?"disabled":""}>${F}<span>Jogar</span></button>
    </footer></div>`,N(),c==="Registros"&&I()}function N(){for(const[e,a]of[[".slab",'.nv[aria-selected="true"]'],[".ul",'.tab[aria-selected="true"]']]){const o=document.querySelector(e),t=document.querySelector(a);o&&t&&(o.style.setProperty("--x",t.offsetLeft+"px"),o.style.setProperty("--w",t.offsetWidth+"px"),o.classList.add("placed"))}}async function f(){s=await i("status"),s.message&&n(s.message)}async function I(){try{const e=await i("read_log"),a=document.querySelector("#log-view");a&&(a.textContent=e||"Nenhum registro disponível.")}catch(e){n(String(e),!0)}}async function y(e){if(!m){m=!0;try{await e()}catch(a){n(String(a),!0);try{await f()}catch{}}finally{m=!1,g()}}}w.addEventListener("click",e=>{const a=e.target.closest("button");if(a){if(a.dataset.window){i("window_action",{action:a.dataset.window}).catch(o=>n(String(o),!0));return}if(a.dataset.page){c=a.dataset.page,n(""),g();return}if(a.dataset.category){v=a.dataset.category,g();return}if(a.dataset.profile){p=a.dataset.profile,localStorage.setItem("portgb-profile",p),g();return}a.id==="choose"&&y(async()=>{const o=await z({title:"Selecione game_scarlett_master.exe",multiple:!1,filters:[{name:"Executável do GTA",extensions:["exe"]}]});typeof o=="string"&&(await i("select_game",{path:o}),await f(),n("Caminho do GTA salvo."))}),a.id==="launch"&&y(async()=>{n(""),await i("launch",{profile:p,noMods:portgbNoMods}),n("Aguardando a abertura do jogo...");const deadline=Date.now()+12e4;let opened=false,lastStatus=0;while(Date.now()<deadline){await new Promise(resolve=>setTimeout(resolve,1e3));const sessions=await i("residual_sessions");if(sessions.some(session=>session.visible===true)){opened=true;break}const now=Date.now();if(now-lastStatus>=5e3){lastStatus=now;const status=await i("status");if(!status.running)throw new Error(status.message||"O processo do jogo encerrou antes de abrir.")}}if(opened)n("Jogo detectado. O launcher continua aberto.");else n("A janela do jogo não foi detectada em 2 minutos; o launcher continua aberto para você verificar os registros.",true)}),a.id==="refresh-log"&&I(),a.id==="inspect-session"&&y(async()=>{const o=await i("residual_sessions"),t=o.filter(d=>d.visible===!1);if(t.length!==1){n(t.length>1?"Há vários processos sem janela. Use Encerrar-Sessao-Residual.cmd com o PID desejado.":o.length?"A sessão tem janela visível ou a área de trabalho não pôde ser consultada. Feche-a normalmente.":"Nenhuma sessão encontrada."),await f();return}const r=t[0];await L(`O processo ${r.pid} está sem janela visível. Se você já fechou o jogo, pode encerrá-lo à força. Isso descarta dados ainda em memória.
${r.path}`,{title:"Encerrar sessão residual",kind:"warning",okLabel:"Encerrar processo",cancelLabel:"Cancelar"})&&(await i("close_residual_session",{pid:r.pid}),n("Processo residual encerrado."),await f())})}});w.addEventListener("change",e=>{const a=e.target;if(!a.dataset.option)return;const o=a.dataset.option,t=a.value;y(async()=>{if(a.dataset.startup){const r=await i("save_startup",{key:o,value:t});s&&(s.startup=r)}else{const r=await i("save_settings",{changes:{[o]:t}});s&&(s.settings=r)}n("Configuração salva.")})});window.addEventListener("resize",N);window.addEventListener("focus",()=>{if(!m&&s){const e=s.running;f().then(()=>{s?.running!==e&&g()}).catch(()=>{})}});f().then(g).catch(e=>{w.textContent="Falha ao abrir o launcher: "+String(e)});window.setInterval(()=>{if(m||!s?.running)return;const e=s.running;f().then(()=>{s?.running!==e&&g()}).catch(()=>{})},2e3);

// Integrado ao JavaScript do launcher PortGB durante a compilação.
let portgbMods = null, portgbNoMods = false;
let portgbPresence = null;
// O autoteste usa sua própria janela e nunca grava a seleção simulada.
if (new URLSearchParams(location.search).has('selftest')) {
  window.portgbTestIdle = () => { if (s) s.running = false; m = false; };
}
// A ordem é compartilhada com as categorias do F10.
// Os controles de população e distância ficam na mesma categoria do F10.
if (!E.includes('Mundo')) E.splice(E.indexOf('Câmera') + 1, 0, 'Mundo');
if (!E.includes('Neural')) E.splice(E.indexOf('NVIDIA e quadros') + 1, 0, 'Neural');
for (const item of B) {
  if (['texture_detail','draw_scale','crowd_density','traffic_density'].includes(item.key))
    item.category = 'Mundo';
  if (item.key === 'first_person') item.category = 'Câmera';
}
function portgbPresenceControl() {
  const unavailable = !s?.presence?.available;
  return '<div class="system-card portgb-presence"><label class="portgb-mode">' +
    '<input type="checkbox" data-portgb-presence ' +
    (s?.presence?.enabled ? 'checked ' : '') +
    (unavailable || s?.running || m ? 'disabled' : '') +
    '> <span>Exibir no Discord</span></label>' +
    '<p class="page-meta">' + (unavailable
      ? 'Viscord.asi não está instalado nesta distribuição; o controle fica indisponível até o arquivo do mod ser incluído.'
      : 'Mostra sua sessão de PortGB The Flash no Discord para desktop.') + '</p></div>';
}
function portgbPreferredChoice(t, startup) {
  let saved = (startup ? s?.preferredStartup : s?.preferred)?.[t.key];
  if (t.key === 'neural_rendering_scale' && saved === '100%') saved = 'native';
  if (startup && t.key === 'stream_budget' && saved === 'default') return saved;
  if (saved && saved !== 'default' && t.choices.includes(saved)) return saved;
  if (!startup && t.key === 'rain_fix') return 'on';
  return t.defaultValue !== 'default' && t.choices.includes(t.defaultValue) ? t.defaultValue : null;
}
function portgbEffectiveChoice(t, value, startup) {
  if (t.key === 'neural_rendering_scale' && value === '100%') value = 'native';
  if (t.key === 'resolution' && value === 'default') return value;
  if (t.key.startsWith('neural_') && !t.choices.includes(value)) value = 'default';
  return value === 'default' ? (portgbPreferredChoice(t, startup) ?? value) : value;
}
function portgbOptionLabel(t, value, startup, fallback) {
  const preferred = portgbPreferredChoice(t, startup);
  if (t.key === 'resolution' && value === 'default') return 'Padrão do jogo';
  if (t.key === 'resolution' && value === preferred) return _(value);
  if (startup && ((t.key === 'orcamento_vram_mb' && value === '0')
      || (t.key === 'stream_budget' && value === 'default'))) {
    return preferred === value ? 'Padrão (Automático)' : 'Automático';
  }
  if (value === 'default') return G(fallback === 'default' ? 'auto' : fallback);
  return value === preferred ? 'Padrão (' + _(value) + ')' : _(value);
}
function portgbChoices(t, value, startup) {
  const preferred = portgbPreferredChoice(t, startup);
  // Preserve a ordem do catálogo e mantenha a escolha concreta em sua posição.
  const choices = [...new Set(t.choices)].filter(x => x !== 'default');
  if (t.key === 'resolution' && t.choices.includes('default')) choices.unshift('default');
  else if ((!preferred || (startup && t.key === 'stream_budget')) && t.choices.includes('default')) choices.push('default');
  if (!choices.includes(value) && value !== 'default' && !t.key.startsWith('neural_')) choices.push(value);
  return choices;
}
async function portgbRestorePreferred() {
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Restaurar padrões PortGB</h2>' +
    '<p>Suas configurações atuais de imagem, controles e mods serão substituídas pelos padrões PortGB.</p>' +
    '<div class="portgb-config-actions"><button type="button" data-cancel>Cancelar</button>' +
    '<button class="btn" type="submit">Restaurar</button></div></form>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-cancel]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async e => {
    e.preventDefault();
    try {
      await i('portgb_restore_preferred');
      portgbMods = null;
      await f(); g(); n('Padrões PortGB restaurados.'); close();
    } catch (error) { n(String(error.message || error), true); close(); }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbKeyName(v) {
  if (!v) return 'Sem tecla';
  if (v >= 65 && v <= 90 || v >= 48 && v <= 57) return String.fromCharCode(v);
  if (v >= 96 && v <= 105) return 'NUMPAD' + (v - 96);
  if (v >= 112 && v <= 135) return 'F' + (v - 111);
  return ({1:'Mouse esquerdo',2:'Mouse direito',4:'Mouse do meio',5:'Mouse X1',6:'Mouse X2',8:'Backspace',9:'Tab',13:'Enter',16:'Shift',17:'Ctrl',18:'Alt',32:'Espaço',
    33:'Page Up',34:'Page Down',35:'End',36:'Home',37:'←',38:'↑',39:'→',40:'↓',
    106:'NUMPAD *',107:'NUMPAD +',109:'NUMPAD -',110:'NUMPAD .',111:'NUMPAD /',
    160:'Shift esquerdo',161:'Shift direito',162:'Ctrl esquerdo',163:'Ctrl direito',
    164:'Alt esquerdo',165:'Alt direito',186:';',187:'=',188:',',189:'-',190:'.',
    191:'/',219:'[',220:'barra',221:']',222:"'"})[v] || ('VK ' + v);
}
function portgbEventKey(e) {
  const code = e.code || '';
  if (/^Numpad[0-9]$/.test(code)) return 96 + Number(code.slice(-1));
  const special = {NumpadMultiply:106,NumpadAdd:107,NumpadSubtract:109,NumpadDecimal:110,
    NumpadDivide:111,ShiftLeft:160,ShiftRight:161,ControlLeft:162,ControlRight:163,
    AltLeft:164,AltRight:165};
  return special[code] || e.keyCode || 0;
}
function portgbSetKey(button, value) {
  button.dataset.vk = String(value);
  button.textContent = portgbKeyName(value);
  button.classList.remove('capturing');
}
function portgbModeControl() {
  return '<label class="portgb-mode"><input type="checkbox" data-portgb-mode ' +
    (portgbNoMods ? 'checked' : '') + (s?.running || m ? ' disabled' : '') +
    '> <span>Jogar sem mods nesta sessão</span></label>';
}
function portgbModsPage() {
  let rows = '';
  for (const mod of portgbMods || []) {
    if (mod.id === 'viscord') continue;
    rows += '<div class="portgb-mod-row"><span><strong>' + u(mod.nome) +
      '</strong><small>' + u(mod.descricao) + (mod.completo ? '' : ' · Arquivos incompletos') +
      '</small></span><div class="portgb-mod-controls"><button type="button" class="portgb-gear" ' +
      'data-portgb-info="' + u(mod.id) + '" aria-label="Informações de ' + u(mod.nome) + '" title="Informações">ⓘ</button>' +
      '<button type="button" class="portgb-gear" ' +
      'data-portgb-config="' + u(mod.id) + '" aria-label="Configurar ' + u(mod.nome) + '" title="Configurar">⚙</button>' +
      '<label class="portgb-switch"><input type="checkbox" aria-label="Ativar ' + u(mod.nome) +
      '" data-portgb-mod="' + u(mod.id) + '" ' +
      (mod.enabled ? 'checked' : '') + (s?.running || m ? ' disabled' : '') + '></label></div></div>';
  }
  const disabled = s?.running || m ? ' disabled' : '';
  return S('Mods', 'Escolha os mods para a próxima inicialização.') +
    '<div class="system-card">' + portgbModeControl() +
    '<p class="page-meta">O modo sem mods preserva suas seleções para a próxima sessão normal.</p></div>' +
    '<div class="section-title">Mods instalados</div><div class="system-card">' +
    '<div class="portgb-mod-actions"><button class="btn" data-portgb-action="all"' + disabled +
    '>Ativar todos</button><button class="btn" data-portgb-action="none"' + disabled +
    '>Desativar todos</button></div>' +
    (portgbMods ? rows : '<p class="page-meta">Carregando mods…</p>') +
    '</div><p class="page-meta">As marcações são a seleção para a próxima sessão. O carregamento de cada mod depende do VISE. As alterações são aplicadas ao iniciar o jogo.</p>';
}
async function portgbConfigureMod(id) {
  if (s?.running || m) { n('Feche a sessão para alterar as opções.', true); return; }
  const mod = (portgbMods || []).find(x => x.id === id);
  if (!mod) return;
  let config;
  try { config = await i('portgb_mod_config_get', { id }); }
  catch (e) { n(String(e), true); return; }
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><div class="portgb-config-head"><div><small>CONFIGURAÇÕES DO MOD</small>' +
    '<h2>' + u(mod.nome) + '</h2></div><button type="button" data-close aria-label="Fechar">×</button></div>' +
    '<div class="portgb-config-fields"></div><p class="portgb-config-error" role="alert"></p>' +
    '<div class="portgb-config-actions"><button type="button" data-reset>Restaurar padrões</button>' +
    '<button type="button" data-close>Cancelar</button><button type="submit" class="btn">Salvar</button></div></form>';
  const fields = dialog.querySelector('.portgb-config-fields');
  if (!config.fields.length) {
    fields.textContent = 'Este mod não expõe opções configuráveis pelo launcher nesta versão.';
    dialog.querySelector('[data-reset]').hidden = true;
    dialog.querySelector('[type=submit]').hidden = true;
  }
  for (const field of config.fields) {
    const label = document.createElement('label');
    label.className = 'portgb-config-field';
    const text = document.createElement('span');
    text.textContent = field.label;
    label.append(text);
    let control;
    if (field.type === 'bool') {
      control = document.createElement('input');
      control.type = 'checkbox';
      control.checked = config.values[field.key];
    } else if (field.type === 'key') {
      control = document.createElement('button');
      control.type = 'button';
      control.className = 'portgb-key-capture';
      portgbSetKey(control, config.values[field.key]);
    } else if (field.type === 'number') {
      control = document.createElement('input');
      control.type = 'number';
      [control.min, control.max, control.step] = field.options.map(String);
      control.value = String(config.values[field.key]);
    } else {
      control = document.createElement('select');
      for (const value of field.options) {
        const option = document.createElement('option');
        option.value = String(value); option.textContent = String(value);
        control.append(option);
      }
      control.value = String(config.values[field.key]);
    }
    control.dataset.field = field.key;
    label.append(control); fields.append(label);
  }
  const close = () => { dialog.close(); dialog.remove(); };
  const submit = dialog.querySelector('[type=submit]');
  const readValues = () => {
    const values = {};
    for (const field of config.fields) {
      const control = fields.querySelector('[data-field="' + field.key + '"]');
      values[field.key] = field.type === 'key' ? Number(control.dataset.vk) :
        field.type === 'number' ? Number(control.value) :
        field.type === 'bool' ? control.checked :
        field.options.find(v => String(v) === control.value);
    }
    return values;
  };
  const refreshDirty = () => {
    const values = readValues();
    let dirty = false;
    for (const field of config.fields) {
      const changed = values[field.key] !== config.values[field.key];
      fields.querySelector('[data-field="' + field.key + '"]').closest('label').classList.toggle('changed', changed);
      dirty ||= changed;
    }
    submit.disabled = !dirty;
    submit.classList.toggle('dirty', dirty);
  };
  fields.addEventListener('input', refreshDirty);
  fields.addEventListener('change', refreshDirty);
  let capturing = null;
  const stopCapture = () => {
    if (!capturing) return;
    portgbSetKey(capturing, Number(capturing.dataset.vk));
    capturing = null;
  };
  fields.querySelectorAll('.portgb-key-capture').forEach(button => {
    button.addEventListener('click', () => {
      stopCapture(); capturing = button;
      button.classList.add('capturing');
      button.textContent = 'Pressione uma tecla ou botão do mouse… Esc cancela · Delete remove';
    });
  });
  let suppressMouseUntil = 0;
  dialog.addEventListener('pointerdown', e => {
    if (!capturing) { suppressMouseUntil = 0; return; }
    if (e.pointerType !== 'mouse') return;
    const vk = [1, 4, 2, 5, 6][e.button];
    if (!vk) return;
    e.preventDefault(); e.stopImmediatePropagation();
    suppressMouseUntil = Date.now() + 500;
    portgbSetKey(capturing, vk); capturing = null; refreshDirty();
  }, true);
  for (const type of ['click', 'auxclick', 'contextmenu']) {
    dialog.addEventListener(type, e => {
      if (Date.now() < suppressMouseUntil) {
        e.preventDefault(); e.stopImmediatePropagation();
      }
    }, true);
  }
  dialog.addEventListener('keydown', e => {
    if (!capturing) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (e.repeat) return;
    if (e.key === 'Escape') { stopCapture(); return; }
    if (e.key === 'Delete') { portgbSetKey(capturing, 0); capturing = null; refreshDirty(); return; }
    const vk = portgbEventKey(e);
    if (vk > 0 && vk <= 254 && vk !== 27 && vk !== 46) {
      portgbSetKey(capturing, vk); capturing = null; refreshDirty();
    }
  }, true);
  dialog.querySelectorAll('[data-close]').forEach(b => b.addEventListener('click', close));
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('[data-reset]').addEventListener('click', () => {
    stopCapture();
    for (const field of config.fields) {
      const control = fields.querySelector('[data-field="' + field.key + '"]');
      if (field.type === 'key') portgbSetKey(control, config.defaults[field.key]);
      else if (field.type === 'bool') control.checked = config.defaults[field.key];
      else control.value = String(config.defaults[field.key]);
    }
    refreshDirty();
  });
  dialog.querySelector('form').addEventListener('submit', async e => {
    e.preventDefault();
    const values = readValues();
    if (submit.disabled) return;
    submit.disabled = true;
    try {
      await i('portgb_mod_config_save', { id, values });
      close(); n('Configurações do mod salvas.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
    } finally { if (dialog.isConnected) refreshDirty(); }
  });
  document.body.append(dialog);
  dialog.showModal();
  refreshDirty();
}
async function portgbLoadMods() {
  try {
    portgbMods = await i('portgb_mods_list');
    if (c === 'Mods') g();
  } catch (e) { n(String(e), true); }
}
async function portgbSaveMods(id, enabled, all) {
  if (!portgbMods || s?.running || m) return;
  const choices = Object.fromEntries(portgbMods.map(x => [x.id, x.enabled]));
  if (all) {
    for (const mod of portgbMods) {
        choices[mod.id] = enabled && mod.completo;
    }
  } else {
    choices[id] = enabled;
  }
  await y(async () => {
    await i('portgb_mods_save', { choices });
    portgbMods = await i('portgb_mods_list');
    n('Seleção de mods salva.');
  });
}
function portgbModInfo(id) {
  const mod = (portgbMods || []).find(x => x.id === id);
  if (!mod) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  const title = document.createElement('h2');
  title.textContent = mod.nome;
  const status = document.createElement('p');
  status.textContent = 'Aguardando teste individual. A explicação detalhada será preparada após validarmos este mod no jogo.';
  const close = document.createElement('button');
  close.type = 'button'; close.className = 'btn'; close.textContent = 'Fechar';
  close.onclick = () => { dialog.close(); dialog.remove(); };
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.append(title, status, close); document.body.append(dialog); dialog.showModal();
}
w.addEventListener('click', e => {
  const button = e.target.closest('button');
  if (!button) return;
  if (button.hasAttribute('data-portgb-restore')) { void portgbRestorePreferred(); return; }
  if (button.dataset.portgbInfo) { portgbModInfo(button.dataset.portgbInfo); return; }
  if (button.dataset.portgbConfig) { void portgbConfigureMod(button.dataset.portgbConfig); return; }
  if (button.dataset.page === 'Mods') void portgbLoadMods();
  if (button.dataset.portgbAction) void portgbSaveMods('', button.dataset.portgbAction === 'all', true);
});
w.addEventListener('change', e => {
  const input = e.target;
  if (!(input instanceof HTMLInputElement)) return;
  if (input.hasAttribute('data-portgb-presence') || input.hasAttribute('data-portgb-weather')) {
    const presence = input.hasAttribute('data-portgb-presence');
    const enabled = input.checked;
    void y(async () => {
      try {
        await i(presence ? 'portgb_presence_save' : 'portgb_weather_save', {enabled});
        if (presence) s.presence.enabled = enabled; else s.weather = enabled;
        portgbMods = null;
        n('Configuração salva.');
      } finally { g(); }
    });
    return;
  }
  if (input.hasAttribute('data-portgb-mode')) {
    portgbNoMods = input.checked;
    g();
  } else if (input.dataset.portgbMod) {
    void portgbSaveMods(input.dataset.portgbMod, input.checked, false);
  }
});

// Controles de câmera e mundo usam as mesmas linhas das configurações existentes.
function portgbSettingRow(label, desc, control) {
  return '<div class="setting-row"><div class="setting-info"><span class="setting-label">' + u(label) +
    '</span><div class="setting-desc">' + u(desc) + '</div></div><div class="setting-control-cell">' +
    control + '</div></div>';
}
function portgbSettingSelect(id, values, current) {
  return '<div class="select-wrap"><select data-portgb-setting="' + u(id) + '" ' +
    (s?.running || m ? 'disabled' : '') + '>' + values.map(value =>
      '<option value="' + u(String(value)) + '" ' + (value === current ? 'selected' : '') + '>' +
      (typeof value === 'boolean' ? (value ? 'Ligado' : 'Desligado') : u(String(value))) + '</option>').join('') +
    '</select></div>';
}
function portgbSettingsPage() {
  let content = v === 'Controles' ? portgbControlsPage() : H(), rows = '';
  if (v === 'Câmera') {
    const key = Number(s?.settings?.portgb_first_person_key ?? 118);
    rows += portgbSettingRow('Tecla da primeira pessoa',
      'Alterna a visão em primeira pessoa. Padrão F7. Escolha uma tecla livre para evitar conflitos.',
      '<button type="button" class="portgb-key-capture" data-portgb-camera-key ' +
      (s?.running || m ? 'disabled' : '') + '>' + u(portgbKeyName(key)) + '</button>');
  } else if (v === 'Mundo') {
    rows += portgbSettingRow('Clima aleatório', 'Liga ou desliga a variação automática do clima.',
      portgbSettingSelect('weather', [false, true], !!s?.weather));
  }
  if (rows) {
    const end = content.lastIndexOf('</div>');
    content = content.slice(0, end) + rows + content.slice(end);
  }
  return content + '<div class="section-title">Perfil PortGB</div><div class="system-card">' +
    '<strong>Padrões PortGB</strong><p class="page-meta">Restaura os padrões definidos para o launcher e o F10.</p>' +
    '<button type="button" class="btn" data-portgb-restore ' + (s?.running || m ? 'disabled' : '') +
    '>Restaurar padrões PortGB</button></div>';
}
function portgbControlsPage() {
  const labels = {'0':'Desligado','1':'Ligado',off:'Desligado',on:'Ligado',auto:'Automático',
    keys:'Teclado',xbox:'Xbox',playstation:'PlayStation',tap:'Toque',holda:'Segurar A',click:'Clique',hold:'Segurar direcional'};
  const rows = (s?.controls || []).map(item => {
    const values = [...new Set([...item.choices, item.value])];
    const options = values.map(value => '<option value="' + u(value) + '" ' +
      (value === item.value ? 'selected' : '') + (item.choices.includes(value) ? '' : ' disabled') + '>' +
      u((value === item.preferred ? 'Padrão (' : '') + (labels[value] || value) +
        (value === item.preferred ? ')' : '')) + '</option>').join('');
    return portgbSettingRow(item.label, item.about, '<div class="select-wrap"><select data-portgb-control="' +
      u(item.key) + '" ' + (s?.running || m ? 'disabled' : '') + '>' + options + '</select></div>');
  }).join('');
  return S('Configurações', 'Controles compartilhados com o F10.') + '<div class="flat-rows inset">' + rows + '</div>';
}
w.addEventListener('change', e => {
  const control = e.target;
  if (!(control instanceof HTMLSelectElement) || !control.dataset.portgbControl) return;
  const key = control.dataset.portgbControl, value = control.value;
  void y(async () => { await i('portgb_control_save', {key, value}); await f(); n('Controle salvo.'); });
});
w.addEventListener('change', e => {
  const control = e.target;
  if (!(control instanceof HTMLSelectElement) || !control.dataset.portgbSetting) return;
  const id = control.dataset.portgbSetting, value = control.value;
  void y(async () => {
    if (id === 'weather') await i('portgb_weather_save', {enabled: value === 'true'});
    await f(); n('Configuração salva.');
  });
});
w.addEventListener('click', e => {
  const button = e.target.closest('[data-portgb-camera-key]');
  if (!button || button.disabled) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<h2>Tecla da primeira pessoa</h2><p>Pressione uma tecla. Esc cancela e Delete remove o atalho.</p>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.addEventListener('keydown', event => {
    event.preventDefault(); event.stopPropagation();
    if (event.repeat) return;
    if (event.key === 'Escape') { close(); return; }
    const key = event.key === 'Delete' ? 0 : portgbEventKey(event);
    if ((!key && event.key !== 'Delete') || key > 254 || key === 27 || key === 46) return;
    close();
    void y(async () => { await i('portgb_camera_key_save', {key}); await f(); n('Tecla salva.'); });
  }, true);
  document.body.append(dialog); dialog.showModal();
});

// A seleção é aplicada no próximo início. Cada perfil usa uma pasta própria.
function portgbSaveControl() {
  const saves = s?.saves;
  if (!saves) return '';
  const disabled = s?.running || m || !saves.supported;
  const current = saves.items.find(item => item.id === saves.selected);
  return '<div class="section-title">Jogadas</div><div class="system-card">' +
    '<strong>Selecionar jogada</strong><p class="page-meta">Escolha o save antes de abrir o jogo. A jogada original permanece na pasta original.</p>' +
    '<div class="select-wrap"><select data-portgb-save-select ' + (disabled ? 'disabled' : '') + '>' +
    saves.items.map(item => '<option value="' + u(item.id) + '" ' +
      (item.id === saves.selected ? 'selected' : '') + '>' + u(item.name) + '</option>').join('') + '</select></div>' +
    '<div class="portgb-mod-actions"><button type="button" class="btn" data-portgb-save-new ' + (disabled ? 'disabled' : '') + '>Nova jogada</button>' +
    '<button type="button" class="btn" data-portgb-save-import ' + (disabled ? 'disabled' : '') + '>Importar jogada</button>' +
    '<button type="button" class="btn" data-portgb-save-backup ' + (s?.running || m || !current?.files ? 'disabled' : '') + '>Fazer backup</button>' +
    '<button type="button" class="btn" data-portgb-save-delete ' + (disabled || (current?.id === 'original' && !current?.files) ? 'disabled' : '') + '>Apagar jogada</button></div>' +
    (!saves.supported ? '<p class="page-meta">A revisão do runtime para perfis ainda não está disponível.</p>' : '') + '</div>';
}
function portgbDeleteSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const current = s.saves.items.find(item => item.id === s.saves.selected);
  if (!current) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Apagar jogada</h2><p data-description></p>' +
    '<p>Uma cópia verificada será guardada em lixo/arquivos/jogadas-excluidas.</p>' +
    '<p class="portgb-config-error" role="alert"></p><div class="portgb-config-actions">' +
    '<button type="button" data-close>Cancelar</button><button type="submit" class="btn">Confirmar exclusão</button></div></form>';
  dialog.querySelector('[data-description]').textContent = 'Deseja apagar a jogada “' + current.name + '” da lista?';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    const button = dialog.querySelector('[type=submit]'); button.disabled = true;
    try {
      await i('portgb_saves_delete', {id: current.id, confirmation: current.id});
      close(); await f(); g(); n('Jogada removida da lista e arquivada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbImportSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Importar jogada</h2><p>Escolha a pasta saves do outro port. Uma cópia será criada sem alterar a origem.</p>' +
    '<label class="portgb-config-field"><span>Nome da jogada</span><input name="name" maxlength="60" required autofocus></label>' +
    '<div class="portgb-config-actions"><button type="button" data-browse>Escolher pasta</button></div><p class="path-text" data-path>Nenhuma pasta selecionada.</p>' +
    '<p class="portgb-config-error" role="alert"></p><div class="portgb-config-actions"><button type="button" data-close>Cancelar</button>' +
    '<button type="submit" class="btn" disabled>Importar</button></div></form>';
  let folder = null;
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('[data-browse]').onclick = async () => {
    try {
      const selected = await z({directory:true,multiple:false});
      if (!selected) return;
      folder = selected;
      dialog.querySelector('[data-path]').textContent = folder;
      dialog.querySelector('[type=submit]').disabled = false;
    } catch (error) { dialog.querySelector('.portgb-config-error').textContent = String(error.message || error); }
  };
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    if (!folder) return;
    const button = dialog.querySelector('[type=submit]'); button.disabled = true;
    try {
      await i('portgb_saves_import', {name: event.currentTarget.elements.name.value, folder});
      close(); await f(); g(); n('Jogada importada e selecionada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbNewSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const current = s.saves.items.find(item => item.id === s.saves.selected);
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Nova jogada</h2><p>Crie uma pasta independente para seus saves.</p>' +
    '<label class="portgb-config-field"><span>Nome da jogada</span><input name="name" maxlength="60" required autofocus></label>' +
    '<label class="portgb-config-field"><span>Copiar a jogada selecionada</span><input name="copy" type="checkbox" ' +
    (current?.files ? '' : 'disabled') + '></label><p class="portgb-config-error" role="alert"></p>' +
    '<div class="portgb-config-actions"><button type="button" data-close>Cancelar</button><button type="submit" class="btn">Criar</button></div></form>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    const form = event.currentTarget, button = form.querySelector('[type=submit]');
    button.disabled = true;
    try {
      await i('portgb_saves_create', {name: form.elements.name.value,
        copyFrom: form.elements.copy.checked ? current.id : null});
      close(); await f(); g(); n('Nova jogada selecionada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
w.addEventListener('change', event => {
  const control = event.target;
  if (!(control instanceof HTMLSelectElement) || !control.hasAttribute('data-portgb-save-select')) return;
  const id = control.value;
  void y(async () => { await i('portgb_saves_select', {id}); await f(); n('Jogada selecionada.'); });
});
w.addEventListener('click', event => {
  const button = event.target.closest('button');
  if (!button || button.disabled) return;
  if (button.hasAttribute('data-portgb-save-new')) portgbNewSave();
  if (button.hasAttribute('data-portgb-save-import')) portgbImportSave();
  if (button.hasAttribute('data-portgb-save-delete')) portgbDeleteSave();
  if (button.hasAttribute('data-portgb-save-backup'))
    void y(async () => { await i('portgb_saves_backup'); await f(); n('Backup verificado salvo em lixo/arquivos/saves.'); });
});
