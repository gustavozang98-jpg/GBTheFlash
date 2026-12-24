import { invoke } from '@tauri-apps/api/core'
import { open, ask } from '@tauri-apps/plugin-dialog'
import schema from './schema-f10.json'
import startupSchema from './schema-inicializacao.json'
import './theme.css'
import './style.css'
import './shell.css'
import './redesign.css'
import './gbtheflash.css'

type Status = { root: string; game: string; gameValid: boolean; python: boolean; runtime: boolean; collector: boolean; running: boolean; settings: Record<string,string>; startup: Record<string,string>; message: string }
const app = document.querySelector<HTMLDivElement>('#app')!
const categories = ['Tela', 'Imagem', 'Reconstrução', 'NVIDIA e quadros', 'Câmera', 'Controles', 'Inicialização']
const pages = ['Jogar', 'Configurações', 'Sistema', 'Registros']
let page = 'Jogar', category = 'Tela', profile = localStorage.getItem('gbtheflash-profile') === 'series-s' ? 'series-s' : 'series-x'
let current: Status | null = null
let busy = false, notice = '', error = false
const escape = (s: unknown) => String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!))
const icon = (body: string) => `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`
const playIcon = icon('<path d="M8 5l12 7-12 7z" fill="currentColor" stroke="none"/>')
const labels: Record<string,string> = {
  default:'Padrão', on:'Ligado', off:'Desligado', auto:'Automático', true:'Ligado', false:'Desligado',
  borderless:'Sem bordas', windowed:'Janela', native:'Nativo', quality:'Qualidade', balanced:'Equilibrado',
  performance:'Desempenho', 'ultra quality':'Ultra qualidade', 'ultra performance':'Ultra desempenho',
  full:'Completo', '1 level down':'1 nível abaixo', '2 levels down':'2 níveis abaixo',
  'A legacy':'A Legado', 'B small fp8':'B Small FP8', 'nvidia ngx':'NVIDIA NGX', opennr:'openNR',
  'Style A':'Estilo A', 'Style B':'Estilo B', 'Style C':'Estilo C', real:'Real', synced:'Sincronizada',
  cas:'CAS', rcas:'RCAS', jogo:'Jogo', 'câmera do jogo':'Câmera do jogo', boot:'Inicialização',
  'modo comum':'Modo geral', 'DLSS where the card has it, else FSR':'DLSS ou FSR, conforme a GPU',
  'DLSS sharpening strength':'Força da nitidez DLSS', 'DLSS filter':'Filtro DLSS',
  launcher:'Configuração inicial do launcher'
}
const choice = (s: string) => labels[s] ?? s
function defaultLabel(value: string): string {
  const inherited: Record<string, { key: string; label: string }> = {
    'modo comum': { key:'upscaler_mode', label:'modo geral' },
    'DLSS sharpening strength': { key:'upscaler_sharpening', label:'nitidez DLSS' },
    'DLSS filter': { key:'upscaler_sharpener', label:'filtro DLSS' }
  }
  const source = inherited[value]
  if (source) {
    const saved = current?.settings[source.key]
    const effective = saved && saved !== 'default' ? saved : schema.find(d => d.key === source.key)?.defaultValue
    if (effective && effective !== 'default') return `Padrão (${source.label}: ${choice(effective)})`
    return `Padrão (${source.label})`
  }
  return `Padrão (${value === 'default' ? 'automático do runtime' : choice(value)})`
}
function show(message: string, isError = false) { notice = message; error = isError; const n = document.querySelector<HTMLElement>('#notice'); if (n) { n.hidden = !message; n.className = 'notice' + (isError ? ' error' : ''); n.textContent = message } }
function ready() { return !!current?.gameValid && !!current.python && !!current.runtime }
function header() {
  return `<div class="titlebar" data-tauri-drag-region><div class="win-controls">
    <button class="win-btn" data-window="minimize" title="Minimizar" aria-label="Minimizar">─</button>
    <button class="win-btn" data-window="maximize" title="Maximizar" aria-label="Maximizar">□</button>
    <button class="win-btn close" data-window="close" title="Fechar" aria-label="Fechar">×</button>
  </div></div>
  <header class="top">
    <button class="brand brand-home" data-home="true" aria-label="GBTheFlash — voltar para Jogar"><span class="brand-mark flash-mark"><img src="/brand/gbtheflash-animado.gif" alt="" /></span></button>
    <nav class="nav" aria-label="Navegação"><span class="slab"></span>
      ${pages.map(p => `<button class="nv" data-page="${p}" aria-current="${page === p ? 'page' : 'false'}" aria-selected="${page === p}">${p}</button>`).join('')}
    </nav><div class="grow" data-tauri-drag-region></div>
    <div class="port-badge"><i></i> GBTHEFLASH</div>
  </header>`
}
function tabs() {
  if (page !== 'Configurações') return ''
  return `<div class="tabs"><div class="tab-track"><span class="ul"></span>${categories.map(c =>
    `<button class="tab" data-category="${c}" aria-selected="${c === category}">${c}</button>`).join('')}</div></div>`
}
function head(title: string, subtitle: string) {
  return `<div class="page-head"><h1 class="page-title">${title}</h1><p class="page-meta">${subtitle}</p></div>`
}
function home() {
  return head('Jogar', 'Escolha o perfil e inicie o GBTheFlash.') +
  `<section class="flash-hero"><div class="hero-art"><span class="flash-mark hero-mark"><img src="/brand/gbtheflash-animado.gif" alt="GBTheFlash"></span></div>
    <div class="hero-caption"><span class="hero-kicker">GBTheFlash</span><span>Launcher para Windows</span></div></section>
  <div class="section-title">Perfil do console</div>
  <div class="profile-grid">${[['series-x','Series X','Perfil Series X'],['series-s','Series S','Perfil Series S']].map(([id,name,desc]) =>
    `<button class="profile-card ${profile === id ? 'selected' : ''}" data-profile="${id}" aria-pressed="${profile === id}">
      <span class="profile-icon">${icon('<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M10 7h4M10 17h4"/>')}</span>
      <span><strong>${name}</strong><small>${desc}</small></span><span class="profile-check">${profile === id ? '●' : ''}</span></button>`).join('')}</div>
  <div class="section-title">Preparação</div>
  <div class="flat-rows inset">${checkRow('Arquivos do runtime', !!current?.runtime)}${checkRow('Python', !!current?.python)}${checkRow('Pasta do GTA', !!current?.gameValid)}</div>`
}
function checkRow(label: string, ok: boolean) {
  return `<div class="check-row"><span>${label}</span><span class="status-pill ${ok ? 'ok' : 'warn'}">${ok ? 'Pronto' : 'Pendente'}</span></div>`
}
function settings() {
  const startup = category === 'Inicialização'
  const definitions = startup ? startupSchema : schema.filter(d => d.category === category)
  const rows = definitions.map(d => {
    const stored = startup ? current?.startup[d.key] : current?.settings[d.key]
    const defaultValue = 'defaultValue' in d ? String(d.defaultValue) : 'jogo'
    const val = stored ?? (d.choices.includes('default') ? 'default' : defaultValue)
    const timing = startup || ('when' in d && d.when === 'Start') ? 'Requer nova sessão.' : 'when' in d && d.when === 'Now' ? 'Pode ser aplicada pelo runtime durante a sessão.' : ''
    const choices = d.choices.includes(val) ? d.choices : [val, ...d.choices]
    const collectorMissing = startup && d.key === 'coleta_automatica' && !current?.collector
    const availability = collectorMissing ? ' Coletor externo ausente nesta instalação. O F9 continua disponível.' : ''
    return `<div class="setting-row"><div class="setting-info"><label class="setting-label" for="opt-${d.key}">${escape(d.label)}</label>
      <div class="setting-desc">${escape(d.about)} ${escape(timing)}${escape(availability)}</div></div>
      <div class="setting-control-cell"><div class="select-wrap"><select id="opt-${d.key}" data-option="${d.key}" ${startup ? 'data-startup="true"' : ''} ${busy || current?.running || collectorMissing ? 'disabled' : ''}>
      ${choices.map(v => `<option value="${escape(v)}" ${v === val ? 'selected' : ''} ${!d.choices.includes(v) ? 'disabled' : ''}>${escape(v === 'default' || (startup && !stored && v === defaultValue) ? defaultLabel(defaultValue) : choice(v))}</option>`).join('')}
      </select></div></div></div>`
  }).join('')
  return head('Configurações', 'Padrão mostra a política inicial do F10. Valores herdados do jogo ou do monitor são resolvidos na sessão. Durante a partida, use F10 para alterar as opções.') +
    `<div class="flat-rows inset">${rows}</div>`
}
function system() {
  return head('Sistema', 'Gerencie a localização do GTA e confira os arquivos usados pelo launcher.') +
    `<div class="section-title">Pasta do jogo</div><div class="system-card"><div class="setting-label">Executável do GTA</div>
    <p class="path-text">${escape(current?.game || 'Ainda não selecionado')}</p>
    <button class="btn primary" id="choose" ${busy || current?.running ? 'disabled' : ''}>Selecionar executável</button></div>
    <div class="section-title">Instalação</div><div class="flat-rows inset">
    <div class="check-row"><span>gbtheflash</span><span class="path-text">${escape(current?.root)}</span></div>
    ${checkRow('Runtime', !!current?.runtime)}${checkRow('Python', !!current?.python)}</div>`
}
function logs() {
  return head('Registros', 'Última saída do processo iniciado pelo launcher.') +
    `<div class="system-card"><pre class="log-view" id="log-view">Carregando…</pre><button class="btn" id="refresh-log">Atualizar</button></div>`
}
function render() {
  const oldMark = document.querySelector<HTMLElement>('.slab')
  const oldNav = oldMark?.parentElement
  const previous = oldMark && oldNav ? { x: oldMark.offsetLeft + (new DOMMatrixReadOnly(getComputedStyle(oldMark).transform).m41 || 0), width: oldMark.offsetWidth + 6 } : null
  app.innerHTML = `<div class="app-frame">${header()}${tabs()}
    <main class="canvas"><div class="canvas-inner"><div id="notice" class="notice ${error ? 'error' : ''}" ${notice ? '' : 'hidden'}>${escape(notice)}</div>
      <div id="pane">${page === 'Jogar' ? home() : page === 'Configurações' ? settings() : page === 'Sistema' ? system() : logs()}</div>
    </div></main>
    <footer class="actionbar"><div class="foot-status"><span class="dot ${ready() ? 'ok' : 'warn'}"></span>
      <strong>${current?.running ? 'Sessão em execução' : ready() ? 'Pronto para jogar' : 'Configure a instalação'}</strong>
      <span class="footer-detail">· ${profile === 'series-x' ? 'Series X' : 'Series S'}</span></div>
      ${current?.running ? '<button class="btn" id="inspect-session">Ver sessão</button>' : ''}
      <button class="btn primary btn-launch" id="launch" ${!ready() || current?.running || busy ? 'disabled' : ''}>${playIcon}<span>Jogar</span></button>
    </footer></div>`
  positionMarks()
  if (previous) {
    const mark = document.querySelector<HTMLElement>('.slab')
    const selected = document.querySelector<HTMLElement>('.nv[aria-selected="true"]')
    if (mark && selected) {
      mark.classList.remove('placed')
      mark.style.setProperty('--x', (previous.x - 3) + 'px')
      mark.style.setProperty('--w', previous.width + 'px')
      void mark.offsetWidth
      requestAnimationFrame(() => { mark.classList.add('placed'); placeMark(mark, selected) })
    }
  }
  if (page === 'Registros') void readLog()
}
function placeMark(mark: HTMLElement, selected: HTMLElement) {
  mark.style.setProperty('--x', selected.offsetLeft + 'px')
  mark.style.setProperty('--w', selected.offsetWidth + 'px')
}
function positionMarks() {
  for (const [mark, selector] of [['.slab','.nv[aria-selected="true"]'],['.ul','.tab[aria-selected="true"]']]) {
    const m = document.querySelector<HTMLElement>(mark), selected = document.querySelector<HTMLElement>(selector)
    if (m && selected) { placeMark(m, selected); m.classList.add('placed') }
  }
}
async function refresh() {
  current = await invoke<Status>('status')
  if (current.message) { show(current.message); }
}
async function readLog() {
  try { const value = await invoke<string>('read_log'); const el = document.querySelector('#log-view'); if (el) el.textContent = value || 'Nenhum registro disponível.' }
  catch (e) { show(String(e), true) }
}
async function run(action: () => Promise<void>) {
  if (busy) return
  busy = true
  try { await action() } catch (e) { show(String(e), true); try { await refresh() } catch { /* preserve original error */ } }
  finally { busy = false; render() }
}
app.addEventListener('click', event => {
  const target = (event.target as Element).closest<HTMLElement>('button')
  if (!target) return
  if (target.dataset.home) { page = 'Jogar'; show(''); render(); return }
  if (target.dataset.window) { void invoke('window_action', { action: target.dataset.window }).catch(e => show(String(e), true)); return }
  if (target.dataset.page) { page = target.dataset.page; show(''); render(); return }
  if (target.dataset.category) { category = target.dataset.category; render(); return }
  if (target.dataset.profile) { profile = target.dataset.profile; localStorage.setItem('gbtheflash-profile', profile); render(); return }
  if (target.id === 'choose') void run(async () => {
    const path = await open({ title:'Selecione game_scarlett_master.exe', multiple:false, filters:[{name:'Executável do GTA', extensions:['exe']}] })
    if (typeof path === 'string') { await invoke('select_game', { path }); await refresh(); show('Caminho do GTA salvo.') }
  })
  if (target.id === 'launch') void run(async () => { show(''); await invoke('launch', { profile }); await refresh() })
  if (target.id === 'refresh-log') void readLog()
  if (target.id === 'inspect-session') void run(async () => {
    const sessions = await invoke<{pid:number; path:string; visible:boolean|null}[]>('residual_sessions')
    const residual = sessions.filter(s => s.visible === false)
    if (residual.length !== 1) {
      show(residual.length > 1 ? 'Há vários processos sem janela. Use Encerrar-Sessao-Residual.cmd com o PID desejado.' :
        sessions.length ? 'A sessão tem janela visível ou a área de trabalho não pôde ser consultada. Feche-a normalmente.' : 'Nenhuma sessão encontrada.')
      await refresh(); return
    }
    const s = residual[0]
    const confirmed = await ask(`O processo ${s.pid} está sem janela visível. Se você já fechou o jogo, pode encerrá-lo à força. Isso descarta dados ainda em memória.\n${s.path}`, {
      title:'Encerrar sessão residual', kind:'warning', okLabel:'Encerrar processo', cancelLabel:'Cancelar'
    })
    if (confirmed) { await invoke('close_residual_session', { pid:s.pid }); show('Processo residual encerrado.'); await refresh() }
  })
})
function previewNavigation(target: EventTarget | null) {
  const nav = document.querySelector<HTMLElement>('.nav')
  const mark = nav?.querySelector<HTMLElement>('.slab')
  if (!nav || !mark) return
  const candidate = target instanceof Element ? target.closest<HTMLElement>('.nv') : null
  const selected = nav.querySelector<HTMLElement>('.nv[aria-selected="true"]')
  const active = candidate && nav.contains(candidate) ? candidate : selected
  nav.querySelectorAll('.nv').forEach(button => button.classList.toggle('preview-active', button === active))
  if (active) placeMark(mark, active)
}
app.addEventListener('pointerover', event => { if (event.pointerType !== 'touch') previewNavigation(event.target) })
app.addEventListener('pointerout', event => { previewNavigation(event.relatedTarget) })
app.addEventListener('focusin', event => { previewNavigation(event.target) })
app.addEventListener('focusout', event => { previewNavigation(event.relatedTarget) })
app.addEventListener('change', event => {
  const el = event.target as HTMLSelectElement
  if (!el.dataset.option) return
  const key = el.dataset.option, value = el.value
  void run(async () => {
    if (el.dataset.startup) {
      const startup = await invoke<Record<string,string>>('save_startup', { key, value })
      if (current) current.startup = startup
    } else {
      const settings = await invoke<Record<string,string>>('save_settings', { changes: { [key]: value } })
      if (current) current.settings = settings
    }
    show('Configuração salva.')
  })
})
window.addEventListener('resize', positionMarks)
window.addEventListener('focus', () => { if (!busy && current) { const running = current.running; void refresh().then(() => { if (current?.running !== running) render() }).catch(() => {}) } })
void refresh().then(render).catch(e => { app.textContent = 'Falha ao abrir o launcher: ' + String(e) })
window.setInterval(() => {
  if (busy || !current?.running) return
  const wasRunning = current.running
  void refresh().then(() => { if (current?.running !== wasRunning) render() }).catch(() => {})
}, 2000)
