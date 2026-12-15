// The Map tab: the world map with the points of Open GTA 6 Map and GTAVIMap, the player's place
// while the game runs (from the build's log lines, which reach the launcher), what was found
// ticked by the game's own counters or by a question when the player stands on a point, and
// the person's choices, kept in `mapa/estado.json`.

import { invoke } from '@tauri-apps/api/core'
import { getLanguage } from '../i18n'
import { esc } from '../ui'
import { type Page } from '../views'
import {
  type Atlas, type Kind, type Loc, facts, fetchBytes, GROUP_PT, KIND_PT, loadAtlas, pinName, toMap, TYPE_PT,
} from '../mapdata'

const pt = (): boolean => getLanguage().startsWith('pt')
const tr = (p: string, e: string): string => pt() ? p : e
const kindName = (k: Kind): string => pt() ? KIND_PT[k.key] ?? k.name : k.name
const typeName = (w: string): string => pt() ? TYPE_PT[w] ?? (w.endsWith(' card') ? 'Carta ' + w.slice(0, -5) : w) : w
const groupName = (g: string): string => pt() ? GROUP_PT[g] ?? g : g

/** The kinds shown at first: the collectibles, without the hundreds of loot boxes and parked cars. */
const shownAtFirst = (k: Kind): boolean => k.group === 'Collectibles' && k.key !== 'loot' && k.key !== 'vehicle'

// ---- The person's progress ----

type Saved = {
  taken: string[], wrong: string[], hidden: string[], fixed: Record<string, [number, number]>,
  standard: boolean, onlyChecked: boolean, hideTaken: boolean, defaultsSet: boolean,
}

const progress = {
  taken: new Set<string>(),
  wrong: new Set<string>(),
  hidden: new Set<string>(),
  fixed: new Map<string, [number, number]>(),
  standard: false,
  onlyChecked: false,
  hideTaken: false,
  defaultsSet: false,
  loaded: false,
}

let saveTimer: number | undefined
function save(): void {
  if (saveTimer !== undefined) window.clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => {
    saveTimer = undefined
    const s: Saved = {
      taken: [...progress.taken], wrong: [...progress.wrong], hidden: [...progress.hidden],
      fixed: Object.fromEntries(progress.fixed), standard: progress.standard, onlyChecked: progress.onlyChecked,
      hideTaken: progress.hideTaken, defaultsSet: progress.defaultsSet,
    }
    void invoke('map_state_save', { json: JSON.stringify(s) }).catch(() => {})
  }, 400)
}

async function loadProgress(): Promise<void> {
  if (progress.loaded) return
  try {
    const s = JSON.parse(await invoke<string>('map_state_load')) as Partial<Saved>
    for (const id of s.taken ?? []) progress.taken.add(id)
    for (const id of s.wrong ?? []) progress.wrong.add(id)
    for (const k of s.hidden ?? []) progress.hidden.add(k)
    for (const [id, p] of Object.entries(s.fixed ?? {})) progress.fixed.set(id, p)
    progress.standard = !!s.standard
    progress.onlyChecked = !!s.onlyChecked
    progress.hideTaken = !!s.hideTaken
    progress.defaultsSet = !!s.defaultsSet
  } catch { /* a fresh start */ }
  progress.loaded = true
}

// ---- The game, live ----

type Rise = { what: 'stat' | 'achievement', name: string, value: number, at: number }

const live = {
  pos: undefined as [number, number] | undefined,
  seen: 0,
  trail: [] as { p: [number, number], at: number }[],
  stats: new Map<string, number>(),
  achievements: new Map<string, number>(),
  rises: [] as Rise[],
}
const TRAIL_MS = 180_000

function field(line: string, key: string): string | undefined {
  const i = line.indexOf(key)
  if (i < 0) return undefined
  const rest = line.slice(i + key.length)
  return rest.split(/[ ,}]/)[0].replace(/^"|"$/g, '')
}

function place(p: [number, number]): void {
  const now = Date.now()
  live.pos = p
  live.seen = now
  live.trail.push({ p, at: now })
  while (live.trail.length && now - live.trail[0].at > TRAIL_MS) live.trail.shift()
}

/** A new game session: its first counters are the save's, not rises. */
export function mapSessionStarted(): void {
  // The map's data, so what the game reports is ticked even before the tab is opened.
  if (!view.atlas) void load()
  live.stats.clear()
  live.achievements.clear()
  live.rises = []
}

/** A line of the game's log (all of them pass here while the game runs). */
export function mapIngest(line: string): void {
  if (line.includes('whereabouts: camera')) {
    const x = Number(field(line, ' x=')), y = Number(field(line, ' y='))
    if (Number.isFinite(x) && Number.isFinite(y)) place(toMap(x, y))
  } else if (line.includes('game event')) {
    const pos = /position=(-?[\d.]+),(-?[\d.]+)/.exec(line)
    if (pos) place(toMap(Number(pos[1]), Number(pos[2])))
    const name = field(line, 'name=') ?? ''
    if (name === 'AchievementUpdate') {
      const id = field(line, '"AchievementId":') ?? ''
      const pct = Number(field(line, '"PercentComplete":'))
      if (!Number.isFinite(pct)) return
      const old = live.achievements.get(id)
      live.achievements.set(id, pct)
      if (old !== undefined && pct > old) live.rises.push({ what: 'achievement', name: id, value: pct, at: Date.now() })
    } else if (name.startsWith('HERO_STAT')) {
      const m = /measurements=\{"[^"]+":(-?[\d.]+)/.exec(line)
      if (!m) return
      const v = Number(m[1])
      const old = live.stats.get(name)
      live.stats.set(name, v)
      if (old !== undefined && v > old + 1e-6) live.rises.push({ what: 'stat', name, value: v, at: Date.now() })
    }
  } else return
  if (view.atlas && live.rises.length) tickRises()
  if (mounted) scheduleDraw()
}

// ---- The view ----

const view = {
  atlas: undefined as Atlas | undefined,
  loading: false,
  error: '',
  center: [512, 512] as [number, number],
  scale: 1,
  fitted: false,
  follow: true,
  nearPlayer: false,
  pausedAt: 0,
  selected: undefined as string | undefined,
  ask: undefined as string | undefined,
  askSince: new Map<string, number>(),
  declined: new Map<string, number>(),
  message: '',
  messageAt: 0,
  checklist: false,
  checkKind: 'card',
}

const MAX_SCALE = 48
const PLAYER_SCALE = 10
const FOLLOW_AGAIN_MS = 8000

let mounted = false
let canvas: HTMLCanvasElement | undefined
let marks: { x: number, y: number, id?: string, bubble?: [number, number] }[] = []
let frame: number | undefined
let pulseTimer: number | undefined

const images = new Map<string, ImageBitmap | 'loading' | 'failed'>()

function image(site: 'open' | 'gtavimap', path: string): ImageBitmap | undefined {
  const key = site + ':' + path
  const got = images.get(key)
  if (got instanceof ImageBitmap) return got
  if (got) return undefined
  images.set(key, 'loading')
  fetchBytes(site, path)
    .then(bytes => createImageBitmap(new Blob([bytes])))
    .then(bitmap => { images.set(key, bitmap); scheduleDraw() })
    .catch(() => images.set(key, 'failed'))
  return undefined
}

function ready(site: 'open' | 'gtavimap', path: string): ImageBitmap | undefined {
  const got = images.get(site + ':' + path)
  return got instanceof ImageBitmap ? got : undefined
}

function scheduleDraw(): void {
  if (frame !== undefined || !mounted) return
  frame = requestAnimationFrame(() => { frame = undefined; draw() })
}

function toScreen(x: number, y: number): [number, number] {
  const c = canvas!
  return [c.clientWidth / 2 + (x - view.center[0]) * view.scale, c.clientHeight / 2 + (y - view.center[1]) * view.scale]
}

function toUnits(sx: number, sy: number): [number, number] {
  const c = canvas!
  return [view.center[0] + (sx - c.clientWidth / 2) / view.scale, view.center[1] + (sy - c.clientHeight / 2) / view.scale]
}

function kindOf(key: string): Kind | undefined {
  return view.atlas?.kinds.find(k => k.key === key)
}

function shown(l: Loc): boolean {
  return !progress.hidden.has(l.kind)
    && !progress.wrong.has(l.id)
    && !(progress.standard && l.ultimate)
    && !(progress.onlyChecked && l.community)
    && !(progress.hideTaken && progress.taken.has(l.id))
}

function say(text: string): void {
  view.message = text
  view.messageAt = Date.now()
  const box = document.getElementById('map-toast')
  if (box) {
    box.textContent = text
    box.hidden = false
    window.setTimeout(() => { if (Date.now() - view.messageAt >= 4900) box.hidden = true }, 5000)
  }
}

function draw(): void {
  const c = canvas
  if (!c || !mounted) return
  const dpr = window.devicePixelRatio || 1
  const w = c.clientWidth, h = c.clientHeight
  if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
    c.width = Math.round(w * dpr)
    c.height = Math.round(h * dpr)
  }
  const g = c.getContext('2d')!
  g.setTransform(dpr, 0, 0, dpr, 0, 0)
  g.fillStyle = '#0b5e93'
  g.fillRect(0, 0, w, h)
  const a = view.atlas
  if (!a) return
  if (!view.fitted && w > 0) {
    view.scale = Math.min(w, h) / 1024
    view.fitted = true
  }
  livePlayer()
  drawTiles(g, dpr)
  marks = []
  drawLabels(g)
  drawPins(g, a)
  drawPlayer(g)
  updateBars()
  if (live.pos && Date.now() - live.seen < 120_000 && pulseTimer === undefined) {
    pulseTimer = window.setTimeout(() => { pulseTimer = undefined; scheduleDraw() }, 100)
  }
}

function drawTiles(g: CanvasRenderingContext2D, dpr: number): void {
  // A tile at zoom z has 2^z of its pixels per map unit: the level whose pixels are at least the screen's.
  const z = Math.max(0, Math.min(5, Math.ceil(Math.log2(view.scale * dpr))))
  const n = 4 << z
  const span = 1024 / n
  const [lx, ly] = toUnits(0, 0)
  const [hx, hy] = toUnits(canvas!.clientWidth, canvas!.clientHeight)
  const from = (v: number) => Math.max(0, Math.floor(v / span))
  const to = (v: number) => Math.min(n, Math.ceil(v / span))
  for (let y = from(ly); y < to(hy); y++) {
    for (let x = from(lx); x < to(hx); x++) {
      const [sx, sy] = toScreen(x * span, y * span)
      const size = span * view.scale + 0.5
      const t = image('open', `tiles/day/${z}/${z},${y},${x}.webp`)
      if (t) { g.drawImage(t, sx, sy, size, size); continue }
      // Not there yet: a coarser tile already loaded, stretched, until it comes.
      for (let pz = z - 1; pz >= 0; pz--) {
        const d = z - pz
        const px = x >> d, py = y >> d
        const p = ready('open', `tiles/day/${pz}/${pz},${py},${px}.webp`)
        if (!p) continue
        const k = p.width / (1 << d)
        g.drawImage(p, (x - (px << d)) * k, (y - (py << d)) * k, k, k, sx, sy, size, size)
        break
      }
    }
  }
}

function outlined(g: CanvasRenderingContext2D, text: string, x: number, y: number, size: number): void {
  g.font = `700 ${size}px system-ui, sans-serif`
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  g.lineWidth = 3
  g.strokeStyle = 'rgba(0,0,0,.7)'
  g.strokeText(text, x, y)
  g.fillStyle = '#fff'
  g.fillText(text, x, y)
}

function drawLabels(g: CanvasRenderingContext2D): void {
  if (view.scale < 1.2) return
  for (const l of view.atlas!.labels) {
    const [x, y] = toScreen(l.x, l.y)
    if (x > -100 && y > -20 && x < canvas!.clientWidth + 100 && y < canvas!.clientHeight + 20) outlined(g, l.name.toUpperCase(), x, y, 13)
  }
}

function drawPins(g: CanvasRenderingContext2D, a: Atlas): void {
  const w = canvas!.clientWidth, h = canvas!.clientHeight
  // Bubbles while zoomed out: the pins in a cell counted as one. The grid is fixed to the map,
  // in steps of a power of two, so moving the map never regroups them; only zooming does.
  const px = view.scale < 14 ? 56 : view.scale < 28 ? 28 : 0
  const cell = px > 0 ? 2 ** Math.round(Math.log2(px / view.scale)) : 0
  const groups = new Map<string, Loc[]>()
  for (const l of a.locs) {
    if (!shown(l)) continue
    const [x, y] = toScreen(l.x, l.y)
    if (x < -40 || y < -40 || x > w + 40 || y > h + 40) continue
    const key = cell ? `${Math.floor(l.x / cell)},${Math.floor(l.y / cell)}` : l.id
    const list = groups.get(key)
    if (list) list.push(l)
    else groups.set(key, [l])
  }
  for (const list of groups.values()) {
    if (list.length > 1) {
      const cx = list.reduce((s, l) => s + l.x, 0) / list.length
      const cy = list.reduce((s, l) => s + l.y, 0) / list.length
      const [x, y] = toScreen(cx, cy)
      const r = 11 + Math.log2(list.length) * 2.2
      g.beginPath()
      g.arc(x, y, r, 0, Math.PI * 2)
      g.fillStyle = 'rgba(17,20,28,.92)'
      g.fill()
      g.lineWidth = 2.5
      g.strokeStyle = '#ff8a3d'
      g.stroke()
      g.font = '600 12px system-ui, sans-serif'
      g.textAlign = 'center'
      g.textBaseline = 'middle'
      g.fillStyle = '#fff'
      g.fillText(String(list.length), x, y + 0.5)
      marks.push({ x, y, bubble: [cx, cy] })
      continue
    }
    const l = list[0]
    const [x, y] = toScreen(l.x, l.y)
    const found = progress.taken.has(l.id)
    g.globalAlpha = found ? 0.45 : 1
    const pin = a.pins.has(pinName(l)) ? image('open', `icons/pins/${pinName(l)}.webp`) : undefined
    if (pin) {
      // The balloon's square head only: small icons on the spot.
      g.drawImage(pin, 0, 0, pin.width, pin.height * 52 / 64, x - 12, y - 11, 24, 22)
    } else {
      const k = kindOf(l.kind)
      g.fillStyle = k?.colour ?? '#888'
      g.strokeStyle = '#fff'
      g.lineWidth = 1.5
      g.beginPath()
      g.roundRect(x - 10, y - 10, 20, 20, 5)
      g.fill()
      g.stroke()
      g.font = '12px "Segoe UI Emoji", system-ui, sans-serif'
      g.textAlign = 'center'
      g.textBaseline = 'middle'
      g.fillStyle = '#000'
      g.fillText(k?.icon || '•', x, y + 1)
    }
    g.globalAlpha = 1
    if (found) {
      g.beginPath()
      g.arc(x + 10, y - 9, 6, 0, Math.PI * 2)
      g.fillStyle = '#3cb45a'
      g.fill()
      g.strokeStyle = '#fff'
      g.lineWidth = 1.5
      g.stroke()
      g.font = '700 9px system-ui, sans-serif'
      g.fillStyle = '#fff'
      g.fillText('✓', x + 10, y - 8.5)
    }
    if (view.selected === l.id) {
      g.beginPath()
      g.arc(x, y, 16, 0, Math.PI * 2)
      g.lineWidth = 3
      g.strokeStyle = '#fff'
      g.stroke()
    }
    marks.push({ x, y, id: l.id })
  }
}

function drawPlayer(g: CanvasRenderingContext2D): void {
  if (!live.pos || Date.now() - live.seen > 120_000) return
  const [x, y] = toScreen(live.pos[0], live.pos[1])
  const pulse = Math.sin(Date.now() / 330) * 0.5 + 0.5
  g.beginPath()
  g.arc(x, y, 10 + 6 * pulse, 0, Math.PI * 2)
  g.fillStyle = 'rgba(60,220,200,.2)'
  g.fill()
  g.beginPath()
  g.arc(x, y, 7, 0, Math.PI * 2)
  g.fillStyle = '#3cdcc8'
  g.fill()
  g.lineWidth = 2.5
  g.strokeStyle = '#fff'
  g.stroke()
}

/** Following, the game's counters, and the question when the player stands on a point. */
function livePlayer(): void {
  const now = Date.now()
  const fresh = live.pos && now - live.seen < 15_000
  if (view.pausedAt && now - view.pausedAt > FOLLOW_AGAIN_MS) {
    view.pausedAt = 0
    view.follow = true
    view.nearPlayer = true
  }
  if (!view.follow) view.nearPlayer = false
  if (fresh && view.follow) {
    view.center = [live.pos![0], live.pos![1]]
    // Close in on the player's area when following starts; after that the zoom is theirs.
    if (!view.nearPlayer) {
      view.scale = Math.max(view.scale, PLAYER_SCALE)
      view.nearPlayer = true
    }
  }
  tickRises()
  if (fresh) askWhenStanding(live.pos!)
}

function tickRises(): void {
  const a = view.atlas
  if (!a || !live.rises.length) return
  const rises = live.rises
  live.rises = []
  const trail = live.trail.map(t => t.p)
  for (const r of rises) {
    const kind = r.what === 'stat' && r.name === 'HERO_STAT_2' ? 'card'
      : r.what === 'stat' && r.name === 'HERO_STAT_4' ? 'vehicle'
      : r.what === 'achievement' && r.name === '30' ? 'waink' : undefined
    if (!kind) continue
    // A WAiNK scan is a photo, often taken from across the street or the water.
    const reach = kind === 'waink' ? 6 : 2.5
    let best: Loc | undefined
    let bestD = reach
    for (const l of a.locs) {
      if (l.kind !== kind || progress.taken.has(l.id) || progress.wrong.has(l.id)) continue
      const d = Math.min(...trail.map(p => Math.hypot(p[0] - l.x, p[1] - l.y)))
      if (d < bestD) { bestD = d; best = l }
    }
    if (best) {
      progress.taken.add(best.id)
      save()
      say(tr(`✔ Marcado: ${best.name}`, `✔ Ticked: ${best.name}`))
    }
  }
}

function askWhenStanding(p: [number, number]): void {
  const a = view.atlas!
  if (view.ask) {
    const l = a.locs.find(l => l.id === view.ask)
    if (!l || progress.taken.has(l.id)) closeAsk()
    return
  }
  const now = Date.now()
  let best: Loc | undefined
  let bestD = 0.8
  for (const l of a.locs) {
    if (!kindOf(l.kind)?.found || !shown(l) || progress.taken.has(l.id)) continue
    const d = Math.hypot(l.x - p[0], l.y - p[1])
    if (d < bestD) { bestD = d; best = l }
  }
  for (const id of [...view.askSince.keys()]) if (id !== best?.id) view.askSince.delete(id)
  if (!best || now - (view.declined.get(best.id) ?? 0) < 600_000) return
  const since = view.askSince.get(best.id) ?? now
  view.askSince.set(best.id, since)
  if (now - since > 3000) {
    view.ask = best.id
    renderAsk()
  }
}

// ---- The page's HTML ----

function updateBars(): void {
  const status = document.getElementById('map-live')
  if (status) {
    const fresh = live.pos && Date.now() - live.seen < 15_000
    status.textContent = fresh ? tr('● Ao vivo: seguindo o jogo', '● Live: following the game') : tr('○ Abra o jogo para ver onde você está', '○ Start the game to see where you are')
    status.classList.toggle('is-live', !!fresh)
  }
  const counters = document.getElementById('map-counters')
  if (counters) {
    const parts: string[] = []
    const s2 = live.stats.get('HERO_STAT_2')
    if (s2 !== undefined) parts.push(`${tr('colecionáveis', 'collectibles')} ${Math.round(s2 * 6.28)}/628`)
    const s4 = live.stats.get('HERO_STAT_4')
    if (s4 !== undefined) parts.push(`${tr('carros', 'cars')} ${Math.round(s4 * 0.8)}/80`)
    const w = live.achievements.get('30')
    if (w !== undefined) parts.push(`WAiNK ${Math.round(w * 0.89)}/89`)
    counters.textContent = parts.join(' · ')
  }
  const follow = document.getElementById('map-follow') as HTMLInputElement | null
  if (follow && follow.checked !== view.follow) follow.checked = view.follow
}

function closeAsk(): void {
  view.ask = undefined
  const box = document.getElementById('map-ask')
  if (box) box.hidden = true
}

function pinImg(l: Loc): string {
  return `<canvas class="map-pin-img" data-pin="${esc(pinName(l))}" width="40" height="40"></canvas>`
}

function paintPinImages(root: HTMLElement): void {
  for (const c of root.querySelectorAll<HTMLCanvasElement>('canvas.map-pin-img')) {
    const name = c.dataset.pin!
    if (!view.atlas?.pins.has(name)) { c.remove(); continue }
    const put = (img: ImageBitmap) => c.getContext('2d')?.drawImage(img, 0, 0, img.width, img.height * 52 / 64, 0, 0, 40, 37)
    const img = image('open', `icons/pins/${name}.webp`)
    if (img) put(img)
    else window.setTimeout(() => { const i = ready('open', `icons/pins/${name}.webp`); if (i) put(i) }, 600)
  }
}

function renderAsk(): void {
  const box = document.getElementById('map-ask')
  const l = view.atlas?.locs.find(l => l.id === view.ask)
  if (!box || !l) return
  const k = kindOf(l.kind)
  box.innerHTML = `
    <div class="map-ask-head">${pinImg(l)}<div>
      <div class="map-kind" style="color:${esc(k?.colour ?? '#ccc')}">${esc(k ? kindName(k) : '')}</div>
      <strong>${esc(tr('Você está em cima de: ', 'You are on: ') + l.name)}</strong>
      ${l.what ? `<div class="map-weak">${esc(typeName(l.what))}</div>` : ''}
    </div></div>
    ${l.description ? `<p class="map-desc">${esc(facts(l.description)[0])}</p>` : ''}
    ${l.community ? `<p class="map-warn">${esc(tr('⚠ Ponto ainda não confirmado pela comunidade: pode não estar aí.', '⚠ Not confirmed by the community yet: may not be there.'))}</p>` : ''}
    <div class="map-ask-q">${esc(tr('Já pegou?', 'Found it?'))}</div>
    <div class="map-row">
      <button class="btn primary" data-map="ask-yes">${esc(tr('✔ Peguei', '✔ Got it'))}</button>
      <button class="btn" data-map="ask-no">${esc(tr('Ainda não', 'Not yet'))}</button>
      <button class="btn" data-map="ask-wrong">${esc(tr('✗ Não tem nada aqui', '✗ Nothing here'))}</button>
    </div>`
  box.hidden = false
  paintPinImages(box)
}

function renderCard(): void {
  const box = document.getElementById('map-card')
  if (!box) return
  const l = view.atlas?.locs.find(l => l.id === view.selected)
  if (!l) { box.hidden = true; return }
  const k = kindOf(l.kind)
  const [text, rows] = facts(l.description)
  const here = live.pos && Date.now() - live.seen < 10_000 ? live.pos : undefined
  const far = here ? Math.hypot(here[0] - l.x, here[1] - l.y) : 0
  box.innerHTML = `
    <button class="map-close" data-map="close-card" aria-label="${esc(tr('Fechar', 'Close'))}">×</button>
    <div class="map-ask-head">${pinImg(l)}<div>
      <strong class="map-title">${esc(l.name)}</strong>
      <div><span class="map-kind" style="color:${esc(k?.colour ?? '#ccc')}">${esc(k ? kindName(k) : '')}</span>
      ${l.what ? `<span class="map-weak"> · ${esc(typeName(l.what))}</span>` : ''}</div>
    </div></div>
    ${l.area ? `<div class="map-weak">📍 ${esc(l.area)}</div>` : ''}
    ${l.ultimate ? `<div class="map-gold">${esc(tr('⭐ Só na Ultimate Edition', '⭐ Ultimate Edition only'))}</div>` : ''}
    ${l.community ? `<p class="map-warn">${esc(tr('⚠ Ainda não confirmado: pode não estar aí', '⚠ Not confirmed yet: may not be there'))}</p>` : ''}
    ${k?.found ? `<label class="map-check"><input type="checkbox" data-map="taken" ${progress.taken.has(l.id) ? 'checked' : ''}> ${esc(tr('Já peguei / encontrei', 'Found it'))}</label>` : ''}
    ${text ? `<p class="map-desc">${esc(text)}</p>` : ''}
    ${rows.length ? `<dl class="map-facts">${rows.map(([a, b]) => `<dt>${esc(a)}</dt><dd>${esc(b)}</dd>`).join('')}</dl>` : ''}
    <div class="map-row">
      ${k?.found ? `<button class="btn sm" data-map="wrong">${esc(tr('✗ Fui lá e não tinha nada', '✗ Went there, nothing'))}</button>` : ''}
      ${here && far > 0.05 && far < 20 ? `<button class="btn sm" data-map="fix" title="${esc(tr('Põe o ponto onde você está no jogo agora (vale só neste PC)', 'Puts the point where you are in the game now (this PC only)'))}">${esc(tr('📍 Está aqui onde estou: corrigir o ponto', "📍 It's where I am: fix the point"))}</button>` : ''}
      <button class="btn sm" data-map="copy">${esc(tr('Copiar nome', 'Copy name'))}</button>
    </div>`
  box.hidden = false
  paintPinImages(box)
}

function renderSide(): void {
  const box = document.getElementById('map-side')
  const a = view.atlas
  if (!box || !a) return
  const counts = new Map<string, [number, number]>()
  for (const l of a.locs) {
    if (progress.standard && l.ultimate) continue
    const c = counts.get(l.kind) ?? [0, 0]
    c[1]++
    if (progress.taken.has(l.id)) c[0]++
    counts.set(l.kind, c)
  }
  const open = box.querySelectorAll('details[open]')
  const wasOpen = new Set([...open].map(d => (d as HTMLElement).dataset.group))
  const first = !box.childElementCount
  let html = `
    <div class="map-row">
      <button class="btn sm" data-map="only-collectibles">${esc(tr('Só colecionáveis', 'Collectibles only'))}</button>
      <button class="btn sm" data-map="show-all">${esc(tr('Mostrar tudo', 'Show all'))}</button>
    </div>
    <button class="btn sm wide" data-map="checklist">${esc(tr('☑ Marcar o que já peguei antes…', '☑ Tick what I found before…'))}</button>
    <label class="map-check"><input type="checkbox" data-map="hide-taken" ${progress.hideTaken ? 'checked' : ''}> ${esc(tr('Esconder o que já peguei', 'Hide what I found'))}</label>
    <label class="map-check"><input type="checkbox" data-map="only-checked" ${progress.onlyChecked ? 'checked' : ''}> ${esc(tr('Só pontos confirmados', 'Confirmed points only'))}</label>
    <label class="map-check"><input type="checkbox" data-map="standard" ${progress.standard ? 'checked' : ''}> ${esc(tr('Tenho a edição padrão (esconder Ultimate)', 'I have the standard edition (hide Ultimate)'))}</label>
    ${progress.wrong.size ? `<button class="btn sm wide" data-map="unwrong">${esc(tr(`Mostrar de novo os ${progress.wrong.size} que não tinham nada`, `Show again the ${progress.wrong.size} with nothing there`))}</button>` : ''}`
  for (const g of a.groups) {
    const kinds = a.kinds.filter(k => k.group === g && (counts.get(k.key)?.[1] ?? 0) > 0)
    if (!kinds.length) continue
    const [gf, gt] = kinds.filter(k => k.found).reduce((s, k) => [s[0] + counts.get(k.key)![0], s[1] + counts.get(k.key)![1]], [0, 0])
    const isOpen = first ? g === 'Collectibles' : wasOpen.has(g)
    html += `<details data-group="${esc(g)}" ${isOpen ? 'open' : ''}><summary><strong>${esc(groupName(g))}</strong>${gt ? ` <span class="map-weak">${gf}/${gt}</span>` : ''}</summary>
      ${gt ? `<div class="map-bar"><i style="width:${(100 * gf / gt).toFixed(1)}%"></i></div>` : ''}
      <div class="map-row"><button class="btn sm" data-map="group-all" data-group="${esc(g)}">${esc(tr('todos', 'all'))}</button><button class="btn sm" data-map="group-none" data-group="${esc(g)}">${esc(tr('nenhum', 'none'))}</button></div>
      ${kinds.map(k => {
        const [f, t] = counts.get(k.key)!
        return `<label class="map-check"><input type="checkbox" data-map="kind" data-kind="${esc(k.key)}" ${progress.hidden.has(k.key) ? '' : 'checked'}>
          <span class="map-dot" style="background:${esc(k.colour)}"></span>${esc(kindName(k))} <span class="map-weak">${k.found ? `${f}/${t}` : t}</span></label>`
      }).join('')}
    </details>`
  }
  box.innerHTML = html
}

function renderChecklist(): void {
  const box = document.getElementById('map-checklist')
  const a = view.atlas
  if (!box || !a) return
  if (!view.checklist) { box.hidden = true; return }
  const kinds = a.kinds.filter(k => k.found && a.locs.some(l => l.kind === k.key))
  const groups = new Map<string, Loc[]>()
  for (const l of a.locs.filter(l => l.kind === view.checkKind && !(progress.standard && l.ultimate))) {
    const key = l.what ? typeName(l.what) : tr('Outros', 'Others')
    groups.set(key, [...groups.get(key) ?? [], l])
  }
  box.innerHTML = `
    <div class="map-checklist-head">
      <strong>${esc(tr('Marcar o que já peguei antes', 'Tick what I found before'))}</strong>
      <button class="map-close" data-map="checklist-close">×</button>
    </div>
    <p class="map-weak">${esc(tr('Copie o que aparece na tela de Progresso do jogo.', "Copy what the game's Progress screen shows."))}</p>
    <select data-map="check-kind">${kinds.map(k => `<option value="${esc(k.key)}" ${k.key === view.checkKind ? 'selected' : ''}>${esc(kindName(k))}</option>`).join('')}</select>
    <div class="map-checklist-body">${[...groups.entries()].sort((x, y) => x[0].localeCompare(y[0])).map(([name, list]) => {
      const done = list.filter(l => progress.taken.has(l.id)).length
      return `<details><summary>${esc(name)} <span class="map-weak">${done}/${list.length}</span></summary>
        <div class="map-row"><button class="btn sm" data-map="check-all" data-ids="${esc(list.map(l => l.id).join(' '))}">${esc(tr('Marcar todos', 'Tick all'))}</button>
        <button class="btn sm" data-map="check-none" data-ids="${esc(list.map(l => l.id).join(' '))}">${esc(tr('Desmarcar todos', 'Untick all'))}</button></div>
        ${list.sort((x, y) => x.name.localeCompare(y.name)).map(l => `<label class="map-check"><input type="checkbox" data-map="check-one" data-id="${esc(l.id)}" ${progress.taken.has(l.id) ? 'checked' : ''}> ${esc(l.name)}${l.area ? ` <span class="map-weak">· ${esc(l.area)}</span>` : ''}</label>`).join('')}
      </details>`
    }).join('')}</div>`
  box.hidden = false
}

function applyLoaded(a: Atlas): void {
  // What was ticked on an Open GTA 6 Map point moves to the exact point.
  let changed = false
  for (const [old, fresh] of a.moved) {
    if (progress.taken.delete(old)) { progress.taken.add(fresh); changed = true }
    if (progress.wrong.delete(old)) changed = true
  }
  for (const l of a.locs) {
    const f = progress.fixed.get(l.id)
    if (f) [l.x, l.y] = f
  }
  if (!progress.defaultsSet) {
    for (const k of a.kinds) if (!shownAtFirst(k)) progress.hidden.add(k.key)
    progress.defaultsSet = true
    changed = true
  }
  if (changed) save()
  view.atlas = a
}

async function load(refresh = false): Promise<void> {
  if (view.loading) return
  view.loading = true
  view.error = ''
  const status = document.getElementById('map-status')
  if (status) { status.hidden = false; status.textContent = tr('Carregando o mapa…', 'Loading the map…') }
  try {
    await loadProgress()
    applyLoaded(await loadAtlas(refresh))
    if (status) status.hidden = true
  } catch (e) {
    view.error = String(e)
    if (status) status.textContent = tr('Não consegui carregar o mapa: ', 'Could not load the map: ') + view.error
  }
  view.loading = false
  renderSide()
  scheduleDraw()
}

function onClick(ev: MouseEvent): void {
  const r = canvas!.getBoundingClientRect()
  const x = ev.clientX - r.left, y = ev.clientY - r.top
  let best: typeof marks[number] | undefined
  let bestD = 18
  for (const m of marks) {
    const d = Math.hypot(m.x - x, m.y - y)
    if (d < bestD) { bestD = d; best = m }
  }
  if (best?.bubble) {
    view.follow = false
    view.pausedAt = Date.now()
    view.center = best.bubble
    view.scale = Math.min(MAX_SCALE, view.scale * 2.5)
  } else {
    view.selected = best?.id
    renderCard()
  }
  scheduleDraw()
}

function bind(): void {
  const c = canvas!
  let drag: { x: number, y: number, moved: boolean } | undefined
  c.addEventListener('pointerdown', ev => { drag = { x: ev.clientX, y: ev.clientY, moved: false }; c.setPointerCapture(ev.pointerId) })
  c.addEventListener('pointermove', ev => {
    if (!drag) return
    const dx = ev.clientX - drag.x, dy = ev.clientY - drag.y
    if (!drag.moved && Math.hypot(dx, dy) < 4) return
    drag.moved = true
    drag.x = ev.clientX
    drag.y = ev.clientY
    view.center = [view.center[0] - dx / view.scale, view.center[1] - dy / view.scale]
    // A look around pauses following; it comes back by itself a few seconds later.
    if (view.follow || view.pausedAt) { view.follow = false; view.pausedAt = Date.now() }
    scheduleDraw()
  })
  c.addEventListener('pointerup', ev => {
    const was = drag
    drag = undefined
    if (was && !was.moved) onClick(ev)
  })
  c.addEventListener('wheel', ev => {
    ev.preventDefault()
    const r = c.getBoundingClientRect()
    const sx = ev.clientX - r.left, sy = ev.clientY - r.top
    const before = toUnits(sx, sy)
    const min = Math.min(c.clientWidth, c.clientHeight) / 1024 * 0.5
    view.scale = Math.max(min, Math.min(MAX_SCALE, view.scale * Math.exp(-ev.deltaY * 0.0015)))
    if (!view.follow) {
      const after = toUnits(sx, sy)
      view.center = [view.center[0] + before[0] - after[0], view.center[1] + before[1] - after[1]]
    }
    scheduleDraw()
  }, { passive: false })
  new ResizeObserver(() => scheduleDraw()).observe(c)
  const root = document.getElementById('map-root')!
  root.addEventListener('click', ev => onAction(ev.target as HTMLElement))
  root.addEventListener('change', ev => onAction(ev.target as HTMLElement))
}

function onAction(t: HTMLElement): void {
  const el = t.closest<HTMLElement>('[data-map]')
  if (!el) return
  const what = el.dataset.map
  const a = view.atlas
  const input = el as HTMLInputElement
  const l = a?.locs.find(l => l.id === view.selected)
  const asked = a?.locs.find(l => l.id === view.ask)
  switch (what) {
    case 'follow': view.follow = input.checked; view.pausedAt = 0; break
    case 'go-me': view.follow = true; view.nearPlayer = false; view.pausedAt = 0; break
    case 'zoom-in': view.scale = Math.min(MAX_SCALE, view.scale * 1.6); break
    case 'zoom-out': view.scale = Math.max(0.2, view.scale / 1.6); break
    case 'refresh': view.atlas = undefined; void load(true); break
    case 'close-card': view.selected = undefined; renderCard(); break
    case 'taken': if (l) { if (input.checked) progress.taken.add(l.id); else progress.taken.delete(l.id); save(); renderSide() } break
    case 'wrong': if (l) { progress.wrong.add(l.id); view.selected = undefined; save(); renderCard(); renderSide() } break
    case 'fix': if (l && live.pos) { [l.x, l.y] = live.pos; progress.fixed.set(l.id, [...live.pos]); save(); renderCard() } break
    case 'copy': if (l) void navigator.clipboard?.writeText(l.name); break
    case 'ask-yes': if (asked) { progress.taken.add(asked.id); save(); renderSide() } closeAsk(); break
    case 'ask-no': if (asked) view.declined.set(asked.id, Date.now()); closeAsk(); break
    case 'ask-wrong': if (asked) { progress.wrong.add(asked.id); save(); renderSide() } closeAsk(); break
    case 'only-collectibles':
      if (a) { progress.hidden.clear(); for (const k of a.kinds) if (!shownAtFirst(k)) progress.hidden.add(k.key) }
      save(); renderSide(); break
    case 'show-all': progress.hidden.clear(); save(); renderSide(); break
    case 'group-all': case 'group-none':
      for (const k of a?.kinds ?? []) if (k.group === el.dataset.group) { if (what === 'group-all') progress.hidden.delete(k.key); else progress.hidden.add(k.key) }
      save(); renderSide(); break
    case 'kind': if (input.checked) progress.hidden.delete(el.dataset.kind!); else progress.hidden.add(el.dataset.kind!); save(); break
    case 'hide-taken': progress.hideTaken = input.checked; save(); break
    case 'only-checked': progress.onlyChecked = input.checked; save(); break
    case 'standard': progress.standard = input.checked; save(); renderSide(); break
    case 'unwrong': progress.wrong.clear(); save(); renderSide(); break
    case 'checklist': view.checklist = true; renderChecklist(); break
    case 'checklist-close': view.checklist = false; renderChecklist(); renderSide(); break
    case 'check-kind': view.checkKind = (el as HTMLSelectElement).value; renderChecklist(); break
    case 'check-all': case 'check-none':
      for (const id of (el.dataset.ids ?? '').split(' ')) { if (what === 'check-all') progress.taken.add(id); else progress.taken.delete(id) }
      save(); renderChecklist(); break
    case 'check-one': if (input.checked) progress.taken.add(el.dataset.id!); else progress.taken.delete(el.dataset.id!); save(); break
    default: return
  }
  scheduleDraw()
}

export const mapPage: Page = {
  render(): string {
    return `<div class="map-root" id="map-root">
      <div class="map-top">
        <span id="map-live" class="map-live"></span>
        <label class="map-check"><input type="checkbox" id="map-follow" data-map="follow" ${view.follow ? 'checked' : ''}> ${esc(tr('Seguir o jogador', 'Follow the player'))}</label>
        <button class="btn sm" data-map="go-me">${esc(tr('📍 Ir até mim', '📍 Go to me'))}</button>
        <span id="map-counters" class="map-weak"></span>
        <span class="map-spacer"></span>
        <button class="btn sm" data-map="zoom-out" aria-label="${esc(tr('Afastar', 'Zoom out'))}">−</button>
        <button class="btn sm" data-map="zoom-in" aria-label="${esc(tr('Aproximar', 'Zoom in'))}">+</button>
        <button class="btn sm" data-map="refresh" title="${esc(tr('Baixa de novo os pontos dos mapas', "Fetches the maps' points again"))}">${esc(tr('🔄 Atualizar pontos', '🔄 Update points'))}</button>
      </div>
      <div class="map-body">
        <aside id="map-side" class="map-side"></aside>
        <div class="map-stage">
          <canvas id="map-canvas"></canvas>
          <div id="map-status" class="map-status" hidden></div>
          <div id="map-ask" class="map-ask" hidden></div>
          <div id="map-card" class="map-card" hidden></div>
          <div id="map-checklist" class="map-checklist" hidden></div>
          <div id="map-toast" class="map-toast" hidden></div>
          <div class="map-credit">${esc(tr('Mapa e pontos', 'Map and points'))}: Open GTA 6 Map (fbritoferreira), CC BY 4.0 · ${esc(tr('colecionáveis', 'collectibles'))}: GTAVIMap (jeanropke)</div>
        </div>
      </div>
    </div>`
  },
  mounted(): void {
    mounted = true
    canvas = document.getElementById('map-canvas') as HTMLCanvasElement
    bind()
    if (view.atlas) { renderSide(); renderCard(); if (view.ask) renderAsk() } else void load()
    scheduleDraw()
  },
}

/** The tab was left: drawing stops until it comes back. */
export function mapUnmounted(): void {
  mounted = false
  canvas = undefined
}
