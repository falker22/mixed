// Map data for the Map tab: Open GTA 6 Map's points, places and pins
// (https://github.com/fbritoferreira/gta6, data CC BY 4.0; its screenshots are not used) with
// the collectibles of GTAVIMap (https://jeanropke.github.io/GTAVIMap/, whose author lets its data
// be reused; positions and names only) in place of the same kinds, at their exact places.

import { invoke } from '@tauri-apps/api/core'

export type Kind = { key: string, name: string, colour: string, icon: string, group: string, found: boolean }
export type Loc = {
  id: string, kind: string, x: number, y: number, name: string, what: string,
  description: string, area: string, ultimate: boolean, community: boolean,
}
export type Label = { name: string, x: number, y: number }
export type Atlas = { groups: string[], kinds: Kind[], locs: Loc[], labels: Label[], pins: Set<string>, moved: [string, string][] }

export function fetchBytes(site: 'open' | 'gtavimap', path: string, refresh = false): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('map_fetch', { siteName: site, path, refresh })
}

async function fetchJson(site: 'open' | 'gtavimap', path: string, refresh: boolean): Promise<any> {
  return JSON.parse(new TextDecoder().decode(await fetchBytes(site, path, refresh)))
}

const GTAVIMAP_FILES = [
  'native-collectible-cards', 'native-magazine-collections', 'native-style-magazines',
  'native-scanning-collections', 'native-luxury-watches', 'native-doubloons',
  'native-cocaine-flamingos', 'native-scoop-containers', 'native-stunt-jumps',
  'native-book-swaps', 'native-1010-murals', 'native-kenton-relics',
]

function kindOf(c: string): string | undefined {
  if (c.startsWith('native_cards_')) return 'card'
  return ({
    native_tattoo_magazines: 'magazine', native_reading_collectibles: 'magazine', native_style_magazines: 'magazine',
    native_waink_landmarks: 'waink', native_waink_curiosities: 'waink', native_waink_sculptures: 'waink',
    native_waink_peewees_billboards: 'waink', native_waink_no_flusher_tags: 'waink',
    native_unique_playlists: 'playlist', native_underwater_discoveries: 'underwater', native_ahol_street_art: 'streetart',
    native_luxury_watches: 'watch', native_doubloons: 'doubloon', native_cocaine_flamingos: 'flamingo',
    native_scoop_containers: 'scoop', native_stunt_jumps: 'stunt', native_book_swaps: 'bookswap',
    native_1010_murals: 'mural', native_kenton_relics: 'kenton',
  } as Record<string, string>)[c]
}

const COLLECTIONS: Record<string, string> = {
  native_cards_panic: 'Los Santos Panic', native_cards_narcos: 'Vice City Narcos', native_cards_manatees: 'Vice City Manatees',
  native_cards_flamingos: 'Vice City Flamingos', native_cards_clubfutbol: 'Vice City Club de Futbol', native_cards_corkers: 'Los Santos Corkers',
  native_cards_penetrators: 'Liberty City Penetrators', native_cards_delights: 'Delights', native_cards_amhero: "Right Wing: America's Hero",
  native_cards_eduni: 'ED Comics Universe', native_cards_hooker: "America's Next Top Hooker", native_cards_ratface: 'Legends of Ratface',
  native_cards_jack_of_hearts: 'Jack of Hearts', native_cards_nine1nine: 'Nine1nine',
  native_tattoo_magazines: 'Magazine tattoos', native_reading_collectibles: 'Magazines, books and comics', native_style_magazines: 'Magazine styles',
  native_waink_landmarks: 'WAiNK landmarks', native_waink_curiosities: 'WAiNK curiosities', native_waink_sculptures: 'WAiNK sculptures',
  native_waink_peewees_billboards: "WAiNK Peewee's billboards", native_waink_no_flusher_tags: 'WAiNK No Flusher tags',
  native_stunt_jumps: 'Stunt jump', native_book_swaps: 'Book swap', native_1010_murals: '1010 mural', native_kenton_relics: 'Kenton relic',
}

function title(s: string): string {
  return s.split('_').filter(Boolean).map(w => w[0].toUpperCase() + w.slice(1)).join(' ')
}

function collectionName(c: string): string {
  return COLLECTIONS[c] ?? title(c.replace(/^native_cards_/, '').replace(/^native_/, ''))
}

const RARITIES = ['standard', 'bronze', 'silver', 'gold', 'platinum', 'white', 'pink', 'blue', 'red', 'green', 'black', 'purple', 'deep_red', 'blue_deep_red']

function nameOf(c: string, key: string): string {
  if (['native_stunt_jumps', 'native_book_swaps', 'native_1010_murals'].includes(c)) return ''
  const set = c.replace(/^native_cards_/, '')
  let rest = key.startsWith(`card_${set}_`) ? key.slice(`card_${set}_`.length) : key
  if (c.startsWith('native_cards_')) {
    for (const r of [...RARITIES].reverse()) {
      if (rest.endsWith('_' + r)) return `${title(rest.slice(0, -r.length - 1))} (${title(r)})`
    }
  }
  for (const p of ['kenton_relic_', 'waink_', 'style_magazine_', 'tattoo_magazine_', 'reading_', 'watch_', 'doubloon_', 'flamingo_', 'scoop_']) {
    if (rest.startsWith(p)) { rest = rest.slice(p.length); break }
  }
  return title(rest)
}

function pinOf(c: string): string {
  if (c.startsWith('native_cards_')) return 'collectible-card'
  return ({
    native_tattoo_magazines: 'magazine', native_reading_collectibles: 'magazine', native_style_magazines: 'magazine',
    native_waink_landmarks: 'waink-landmark', native_waink_curiosities: 'waink-curiosity', native_waink_sculptures: 'waink-sculpture',
    native_waink_no_flusher_tags: 'waink-noflusher', native_unique_playlists: 'playlist', native_ahol_street_art: 'ahol-street-art',
    native_luxury_watches: 'luxury-watch', native_scoop_containers: 'scoop-container', native_stunt_jumps: 'stunt-jump',
    native_book_swaps: 'book-swap', native_1010_murals: 'mural', native_kenton_relics: 'treasure',
  } as Record<string, string>)[c] ?? 'gtavimap'
}

// The same ids as the Build Hub's map, so what was ticked there can be brought over.
function idOf(c: string, key: string): string {
  let h = 0xcbf29ce484222325n
  for (const b of new TextEncoder().encode(key)) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn
  return `${pinOf(c)}-9${h % 1000000000000n}`
}

/** A point's pin: its id without the number at the end. */
export function pinName(l: Loc): string {
  const i = l.id.lastIndexOf('-')
  return i > 0 && /^\d+$/.test(l.id.slice(i + 1)) ? l.id.slice(0, i) : l.id
}

function gtavimapLocs(files: any[]): Loc[] {
  const out: Loc[] = []
  for (const json of files) {
    for (const g of Array.isArray(json) ? json : []) {
      const c = g?.key
      const kind = typeof c === 'string' ? kindOf(c) : undefined
      if (!kind) continue
      for (const m of g.markers ?? []) {
        if (typeof m?.key !== 'string' || typeof m.x !== 'number' || typeof m.y !== 'number') continue
        out.push({
          id: idOf(c, m.key), kind, x: (16384 + m.x) / 32, y: (16384 - m.y) / 32, name: nameOf(c, m.key),
          what: collectionName(c), description: '', area: '', ultimate: false, community: false,
        })
      }
    }
  }
  return out
}

/** GTAVIMap's points in place of Open GTA 6 Map's of the same kinds, keeping the description,
 * place and (for numbered ones) the name of an Open GTA 6 Map point there. */
function merge(atlas: Atlas, fresh: Loc[]): void {
  if (!fresh.length) return
  const kinds = new Set(fresh.map(l => l.kind))
  const old = atlas.locs.filter(l => kinds.has(l.kind))
  atlas.locs = atlas.locs.filter(l => !kinds.has(l.kind))
  for (const l of fresh) {
    // Stunt jumps are marked at their ramps by one map and their landings by the other.
    const reach = l.kind === 'stunt' ? 4 : 1
    let best: Loc | undefined
    let bestD = reach
    for (const o of old) {
      if (o.kind !== l.kind) continue
      const d = Math.hypot(o.x - l.x, o.y - l.y)
      if (d < bestD) { bestD = d; best = o }
    }
    if (best) {
      if (!l.name) l.name = best.name
      l.description = best.description
      l.area = best.area
      atlas.moved.push([best.id, l.id])
    }
    if (!l.name) l.name = l.what
    atlas.locs.push(l)
  }
}

const str = (v: unknown): string => typeof v === 'string' ? v.trim() : ''

/** The map's data, from the copies kept, or fetched (`refresh`: fetched again). */
export async function loadAtlas(refresh = false): Promise<Atlas> {
  const [categories, locations, labels, pins] = await Promise.all([
    fetchJson('open', 'data/categories.json', refresh),
    fetchJson('open', 'data/locations.json', refresh),
    fetchJson('open', 'data/labels.json', refresh),
    fetchJson('open', 'icons/pins/index.json', refresh).catch(() => []),
  ])
  const atlas: Atlas = {
    groups: (categories.groups ?? []).filter((g: unknown) => typeof g === 'string'),
    kinds: (categories.kinds ?? []).map((k: any): Kind => ({
      key: str(k.key), name: str(k.name), colour: str(k.colour) || '#888888', icon: str(k.icon), group: str(k.group),
      // Basketball hoops are places to play, not something the game counts as found.
      found: !!k.pinnable && k.key !== 'hoop',
    })),
    locs: (Array.isArray(locations) ? locations : []).filter((l: any) => typeof l?.x === 'number' && typeof l?.y === 'number' && l.id).map((l: any): Loc => ({
      id: str(l.id), kind: str(l.kind), x: l.x, y: l.y, name: str(l.name), what: str(l.type), description: str(l.description),
      area: str(l.area), ultimate: l.edition === 'ultimate', community: l.confidence === 'community',
    })),
    labels: (Array.isArray(labels) ? labels : []).filter((l: any) => typeof l?.x === 'number').map((l: any) => ({ name: str(l.name), x: l.x, y: l.y })),
    pins: new Set((Array.isArray(pins) ? pins : []).filter((p: unknown) => typeof p === 'string')),
    moved: [],
  }
  const files = await Promise.all(GTAVIMAP_FILES.map(f => fetchJson('gtavimap', `data/gtavi/${f}.json`, refresh).catch(() => null)))
  merge(atlas, gtavimapLocs(files.filter(Boolean)))
  return atlas
}

/** Where the game's camera is, in map units (the build logs world units). */
export function toMap(wx: number, wy: number): [number, number] {
  return [(16384 - wx) / 32, (16384 + wy) / 32]
}

/** A description's "; Label: value" parts as rows, after the text before them. */
export function facts(description: string): [string, [string, string][]] {
  const [first, ...parts] = description.split('; ')
  let text = first ?? ''
  const rows: [string, string][] = []
  for (const p of parts) {
    const i = p.indexOf(': ')
    const k = i > 0 ? p.slice(0, i) : ''
    if (k && k.length <= 24 && !k.includes('.')) rows.push([k.trim(), p.slice(i + 2).trim()])
    else text += '; ' + p
  }
  return [text, rows]
}

export const KIND_PT: Record<string, string> = {
"flamingo": "Flamingos de cocaína",
"card": "Cartas colecionáveis",
"scoop": "Contêineres SCOOP",
"waink": "Escaneamentos WAiNK",
"magazine": "Revistas, livros e gibis",
"meditation": "Pontos de meditação",
"underwater": "Descobertas submarinas",
"kenton": "Conjuntos Kenton",
"playlist": "Playlists únicas",
"hoop": "Cestas de basquete",
"bret": "Alvos do Bret",
"stunt": "Acrobacias e saltos",
"race": "Corridas",
"drone": "Contra-relógio de drone",
"range": "Estandes de tiro",
"arcade": "Videogames, sinuca e minigolfe",
"gang": "Operações de gangue",
"bank": "Bancos e cofres-fortes",
"smash": "Quebra e pega",
"store": "Lojas para assaltar",
"fence": "Receptadores e Pay n Spray",
"kittylab": "Laboratórios Kitty Litter",
"loot": "Caixas amarelas",
"doubloon": "Dobrões",
"watch": "Relógios de luxo",
"clothing": "Roupas",
"easteregg": "Segredos e easter eggs",
"other": "Outros",
"package": "Pacotes escondidos",
"meteorite": "Meteoritos",
"treasure": "Tesouros",
"bottle": "Mensagens na garrafa",
"bookswap": "Trocas de livros",
"mural": "Murais 1010",
"streetart": "Arte de rua Ahol",
"vehicle": "Veículos especiais",
"bridge": "Por baixo da ponte",
"knife": "Voos de faca",
"basejump": "Saltos BASE e paraquedas",
"fishing": "Pontos de pesca",
"hunting": "Caça",
"event": "Eventos aleatórios",
"safe": "Cofres",
"towatm": "Caixas eletrônicos rebocáveis",
"payday": "Empréstimos Payday",
"weapon": "Armas pelo mapa"
}

export const TYPE_PT: Record<string, string> = {
"1010 mural": "Mural 1010",
"ATM": "Caixa eletrônico",
"Airport": "Aeroporto",
"Ammu-Nation": "Ammu-Nation",
"Arcade": "Fliperama",
"Armor Spawn": "Colete à prova de balas",
"BASE jump": "Salto BASE",
"Bank": "Banco",
"Bar": "Bar",
"Basketball hoop": "Cesta de basquete",
"Book swap": "Troca de livros",
"Bus stop": "Ponto de ônibus",
"Café and takeout": "Café e comida para viagem",
"Car Dealership": "Concessionária",
"Car Meet": "Encontro de carros",
"Car wash": "Lava-rápido",
"Cinema": "Cinema",
"City / Town": "Cidade",
"Clothes shop": "Loja de roupas",
"Clothing Pickups": "Roupa para pegar",
"Clothing Souvenir": "Roupa para pegar",
"Clothing Sportswear": "Roupa para pegar",
"Cocaine Flamingo": "Flamingo de cocaína",
"Collectible card": "Carta colecionável",
"Comics": "Gibis",
"Convenience store": "Loja de conveniência",
"Doubloon": "Dobrão",
"Drone race": "Corrida de drone",
"EV charger": "Carregador de carro elétrico",
"Easter Egg": "Easter egg",
"Electronics": "Eletrônicos",
"Fence": "Receptador",
"Ferry": "Balsa",
"Fire station": "Bombeiros",
"Fishing spot": "Ponto de pesca",
"Food and drink": "Comida e bebida",
"Gang compound": "Base de gangue",
"Gang operation": "Operação de gangue",
"Garage": "Garagem",
"Gas station": "Posto de gasolina",
"Golf": "Golfe",
"Gym": "Academia",
"Hair salon": "Salão de beleza",
"Helipad": "Heliponto",
"Hidden package": "Pacote escondido",
"Hospital": "Hospital",
"Hunting": "Caça",
"Jason's Magazine Style": "Estilo de revista do Jason",
"Kitty Litter Lab": "Laboratório Kitty Litter",
"Knife flight": "Voo rasante",
"Landmark": "Ponto turístico",
"Liquor store": "Loja de bebidas",
"Lucia's Magazine Style": "Estilo de revista da Lucia",
"Luxury Watch": "Relógio de luxo",
"Magazine": "Revista",
"Magazine Tattoo": "Tatuagem de revista",
"Marina": "Marina",
"Meditation spot": "Ponto de meditação",
"Message in a bottle": "Mensagem na garrafa",
"Meteorite": "Meteorito",
"Mini golf": "Minigolfe",
"Mod shop": "Oficina de personalização",
"Nightclub": "Boate",
"Parachuting": "Paraquedismo",
"Parking Garage": "Estacionamento",
"Pay 'n' Spray": "Pay 'n' Spray",
"Payday loan": "Empréstimo rápido",
"Phone Store": "Loja de celulares",
"Police station": "Delegacia",
"Pool": "Sinuca",
"Race": "Corrida",
"Random event": "Evento aleatório",
"Safe": "Cofre",
"Safehouse": "Esconderijo",
"Scoop Container": "Contêiner SCOOP",
"Shipwreck": "Naufrágio",
"Shoe shop": "Loja de calçados",
"Shooting range": "Estande de tiro",
"Side Mission": "Missão secundária",
"Smash 'n' Grab": "Quebra e pega",
"Standout vehicle": "Veículo especial",
"Station": "Estação",
"Street food": "Comida de rua",
"Stunt jump": "Salto acrobático",
"Tattoo parlour": "Estúdio de tatuagem",
"Towable ATM": "Caixa eletrônico rebocável",
"Treasure": "Tesouro",
"Under the bridge": "Por baixo da ponte",
"Underwater discovery": "Descoberta submarina",
"Unique Weapon": "Arma única",
"Unique playlist": "Playlist única",
"Vehicle rental": "Aluguel de veículos",
"Vehicle request": "Pedido de veículo",
"Vehicle spawn": "Veículo",
"Vice City Portal": "Portal de Vice City",
"WAiNK curiosity": "Curiosidade WAiNK",
"WAiNK curiosities": "Curiosidade WAiNK",
"WAiNK landmark": "Ponto de interesse WAiNK",
"WAiNK landmarks": "Ponto de interesse WAiNK",
"WAiNK sculpture": "Escultura WAiNK",
"WAiNK sculptures": "Escultura WAiNK",
"Waink Noflusher": "Pichação No Flusher (WAiNK)",
"WAiNK No Flusher tags": "Pichação No Flusher (WAiNK)",
"WAiNK Peewee's billboards": "Outdoors do Peewee's (WAiNK)",
"Weapon pickup": "Arma para pegar",
"Wyman Car": "Carro do Wyman",
"Yellow Loot Box": "Caixa amarela",
"Kenton relic": "Relíquia Kenton",
"Magazine tattoos": "Tatuagens de revista",
"Magazines, books and comics": "Revistas, livros e gibis",
"Magazine styles": "Estilos de revista",
"Ahol Street Art": "Arte de rua Ahol",
"Luxury Watches": "Relógios de luxo",
"Doubloons": "Dobrões",
"Cocaine Flamingos": "Flamingos de cocaína",
"Scoop Containers": "Contêineres SCOOP",
"Unique Playlists": "Playlists únicas",
"Underwater Discoveries": "Descobertas submarinas"
}

export const GROUP_PT: Record<string, string> = {
  Collectibles: 'Colecionáveis', Activities: 'Atividades', Crime: 'Crime', Places: 'Lugares', Other: 'Outros',
}
