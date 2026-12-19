//! Achievements ("Conquistas") of the hub's own, made from what the map already has: each kind
//! of item of Open GTA 6 Map that can be found gives a few steps (the first one, a quarter, half,
//! all of them), each group gives one for finishing it, and the count of everything found gives
//! milestones. They are not the game's (Xbox or Steam) achievements: they move when a place is
//! ticked as found on the Map page, and by themselves once the link to the game exists.
//!
//! The ones reached are kept with their day in `BuildHub-dados\mapa\conquistas.txt`, one per line:
//! `id<TAB>yyyy-mm-dd`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::mapa::atlas::Atlas;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub fn label(self) -> &'static str {
        match self {
            Rarity::Common => tr!("COMUM", "COMMON"),
            Rarity::Rare => tr!("RARA", "RARE"),
            Rarity::Epic => tr!("ÉPICA", "EPIC"),
            Rarity::Legendary => tr!("LENDÁRIA", "LEGENDARY"),
        }
    }

    pub fn from_points(points: u32) -> Self {
        if points >= 150 {
            Rarity::Legendary
        } else if points >= 60 {
            Rarity::Epic
        } else if points >= 20 {
            Rarity::Rare
        } else {
            Rarity::Common
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ach {
    pub id: String,
    pub icon: String,
    /// Vector icon key for `crate::mapa::icons::draw_medal`.
    pub icon_key: String,
    pub title: String,
    pub what: String,
    /// The group of the map it is under ("" for milestones, "Special" for regional/combo/streak).
    pub group: String,
    pub have: usize,
    pub need: usize,
    pub points: u32,
    pub rarity: Rarity,
}

impl Ach {
    pub fn reached(&self) -> bool {
        self.have >= self.need
    }
}

/// A kind's name in the window's language (the project names them in English).
/// A point's type (and a GTAVIMap collection's name) in the language chosen.
pub fn type_name(english: &str) -> String {
    if crate::mapa::util::en() || english.is_empty() {
        return english.to_owned();
    }
    let pt = match english {
        "1010 mural" => "Mural 1010",
        "ATM" => "Caixa eletrônico",
        "Airport" => "Aeroporto",
        "Ammu-Nation" => "Ammu-Nation",
        "Arcade" => "Fliperama",
        "Armor Spawn" => "Colete à prova de balas",
        "BASE jump" => "Salto BASE",
        "Bank" => "Banco",
        "Bar" => "Bar",
        "Basketball hoop" => "Cesta de basquete",
        "Book swap" => "Troca de livros",
        "Bus stop" => "Ponto de ônibus",
        "Café and takeout" => "Café e comida para viagem",
        "Car Dealership" => "Concessionária",
        "Car Meet" => "Encontro de carros",
        "Car wash" => "Lava-rápido",
        "Cinema" => "Cinema",
        "City / Town" => "Cidade",
        "Clothes shop" => "Loja de roupas",
        "Clothing Pickups" | "Clothing Souvenir" | "Clothing Sportswear" => "Roupa para pegar",
        "Cocaine Flamingo" => "Flamingo de cocaína",
        "Collectible card" => "Carta colecionável",
        "Comics" => "Gibis",
        "Convenience store" => "Loja de conveniência",
        "Doubloon" => "Dobrão",
        "Drone race" => "Corrida de drone",
        "EV charger" => "Carregador de carro elétrico",
        "Easter Egg" => "Easter egg",
        "Electronics" => "Eletrônicos",
        "Fence" => "Receptador",
        "Ferry" => "Balsa",
        "Fire station" => "Bombeiros",
        "Fishing spot" => "Ponto de pesca",
        "Food and drink" => "Comida e bebida",
        "Gang compound" => "Base de gangue",
        "Gang operation" => "Operação de gangue",
        "Garage" => "Garagem",
        "Gas station" => "Posto de gasolina",
        "Golf" => "Golfe",
        "Gym" => "Academia",
        "Hair salon" => "Salão de beleza",
        "Helipad" => "Heliponto",
        "Hidden package" => "Pacote escondido",
        "Hospital" => "Hospital",
        "Hunting" => "Caça",
        "Jason's Magazine Style" => "Estilo de revista do Jason",
        "Kitty Litter Lab" => "Laboratório Kitty Litter",
        "Knife flight" => "Voo rasante",
        "Landmark" => "Ponto turístico",
        "Liquor store" => "Loja de bebidas",
        "Lucia's Magazine Style" => "Estilo de revista da Lucia",
        "Luxury Watch" => "Relógio de luxo",
        "Magazine" => "Revista",
        "Magazine Tattoo" => "Tatuagem de revista",
        "Marina" => "Marina",
        "Meditation spot" => "Ponto de meditação",
        "Message in a bottle" => "Mensagem na garrafa",
        "Meteorite" => "Meteorito",
        "Mini golf" => "Minigolfe",
        "Mod shop" => "Oficina de personalização",
        "Nightclub" => "Boate",
        "Parachuting" => "Paraquedismo",
        "Parking Garage" => "Estacionamento",
        "Pay 'n' Spray" => "Pay 'n' Spray",
        "Payday loan" => "Empréstimo rápido",
        "Phone Store" => "Loja de celulares",
        "Police station" => "Delegacia",
        "Pool" => "Sinuca",
        "Race" => "Corrida",
        "Random event" => "Evento aleatório",
        "Safe" => "Cofre",
        "Safehouse" => "Esconderijo",
        "Scoop Container" => "Contêiner SCOOP",
        "Shipwreck" => "Naufrágio",
        "Shoe shop" => "Loja de calçados",
        "Shooting range" => "Estande de tiro",
        "Side Mission" => "Missão secundária",
        "Smash 'n' Grab" => "Quebra e pega",
        "Standout vehicle" => "Veículo especial",
        "Station" => "Estação",
        "Street food" => "Comida de rua",
        "Stunt jump" => "Salto acrobático",
        "Tattoo parlour" => "Estúdio de tatuagem",
        "Towable ATM" => "Caixa eletrônico rebocável",
        "Treasure" => "Tesouro",
        "Under the bridge" => "Por baixo da ponte",
        "Underwater discovery" => "Descoberta submarina",
        "Unique Weapon" => "Arma única",
        "Unique playlist" => "Playlist única",
        "Vehicle rental" => "Aluguel de veículos",
        "Vehicle request" => "Pedido de veículo",
        "Vehicle spawn" => "Veículo",
        "Vice City Portal" => "Portal de Vice City",
        "WAiNK curiosity" | "WAiNK curiosities" => "Curiosidade WAiNK",
        "WAiNK landmark" | "WAiNK landmarks" => "Ponto de interesse WAiNK",
        "WAiNK sculpture" | "WAiNK sculptures" => "Escultura WAiNK",
        "Waink Noflusher" | "WAiNK No Flusher tags" => "Pichação No Flusher (WAiNK)",
        "WAiNK Peewee's billboards" => "Outdoors do Peewee's (WAiNK)",
        "Weapon pickup" => "Arma para pegar",
        "Wyman Car" => "Carro do Wyman",
        "Yellow Loot Box" => "Caixa amarela",
        "Kenton relic" => "Relíquia Kenton",
        "Magazine tattoos" => "Tatuagens de revista",
        "Magazines, books and comics" => "Revistas, livros e gibis",
        "Magazine styles" => "Estilos de revista",
        "Ahol Street Art" => "Arte de rua Ahol",
        "Luxury Watches" => "Relógios de luxo",
        "Doubloons" => "Dobrões",
        "Cocaine Flamingos" => "Flamingos de cocaína",
        "Scoop Containers" => "Contêineres SCOOP",
        "Unique Playlists" => "Playlists únicas",
        "Underwater Discoveries" => "Descobertas submarinas",
        _ => {
            // Card sets keep their names; "... card" becomes "Carta ...".
            if let Some(set) = english.strip_suffix(" card") {
                return format!("Carta {set}");
            }
            return english.to_owned();
        }
    };
    pt.to_owned()
}

pub fn kind_name(key: &str, english: &str) -> String {
    if crate::mapa::util::en() {
        return english.to_owned();
    }
    let pt = match key {
        "flamingo" => "Flamingos de cocaína",
        "card" => "Cartas colecionáveis",
        "scoop" => "Contêineres SCOOP",
        "waink" => "Escaneamentos WAiNK",
        "magazine" => "Revistas, livros e gibis",
        "meditation" => "Pontos de meditação",
        "underwater" => "Descobertas submarinas",
        "kenton" => "Conjuntos Kenton",
        "playlist" => "Playlists únicas",
        "hoop" => "Cestas de basquete",
        "bret" => "Alvos do Bret",
        "stunt" => "Acrobacias e saltos",
        "race" => "Corridas",
        "drone" => "Contra-relógio de drone",
        "range" => "Estandes de tiro",
        "arcade" => "Videogames, sinuca e minigolfe",
        "gang" => "Operações de gangue",
        "bank" => "Bancos e cofres-fortes",
        "smash" => "Quebra e pega",
        "store" => "Lojas para assaltar",
        "fence" => "Receptadores e Pay n Spray",
        "kittylab" => "Laboratórios Kitty Litter",
        "loot" => "Caixas amarelas",
        "doubloon" => "Dobrões",
        "watch" => "Relógios de luxo",
        "clothing" => "Roupas",
        "easteregg" => "Segredos e easter eggs",
        "other" => "Outros",
        "package" => "Pacotes escondidos",
        "meteorite" => "Meteoritos",
        "treasure" => "Tesouros",
        "bottle" => "Mensagens na garrafa",
        "bookswap" => "Trocas de livros",
        "mural" => "Murais 1010",
        "streetart" => "Arte de rua Ahol",
        "vehicle" => "Veículos especiais",
        "bridge" => "Por baixo da ponte",
        "knife" => "Voos de faca",
        "basejump" => "Saltos BASE e paraquedas",
        "fishing" => "Pontos de pesca",
        "hunting" => "Caça",
        "event" => "Eventos aleatórios",
        "safe" => "Cofres",
        "towatm" => "Caixas eletrônicos rebocáveis",
        "payday" => "Empréstimos Payday",
        "weapon" => "Armas pelo mapa",
        _ => english,
    };
    pt.to_owned()
}

/// A group's name in the window's language.
pub fn group_name(g: &str) -> &str {
    group_title(g)
}

fn group_title(g: &str) -> &str {
    match g {
        "Collectibles" => tr!("Colecionáveis", "Collectibles"),
        "Activities" => tr!("Atividades", "Activities"),
        "Crime" => tr!("Crime", "Crime"),
        "Other" => tr!("Outros", "Other"),
        "Special" => tr!("Especiais", "Special"),
        _ => g,
    }
}

fn group_icon(g: &str) -> &str {
    match g {
        "Collectibles" => "🎁",
        "Activities" => "🏁",
        "Crime" => "💀",
        "Other" => "❓",
        _ => "🏆",
    }
}

/// Milestones of everything found: how many, name and points.
fn milestones() -> [(usize, &'static str, u32); 8] {
    [
        (10, tr!("Turista em Leonida", "Tourist in Leonida"), 10),
        (50, tr!("Morador", "Local"), 15),
        (100, tr!("Explorador", "Explorer"), 20),
        (250, tr!("Caçador de tesouros", "Treasure hunter"), 30),
        (500, tr!("Veterano de Leonida", "Leonida veteran"), 40),
        (1000, tr!("Lenda das ruas", "Street legend"), 60),
        (2500, tr!("Obsessivo", "Obsessive"), 80),
        (5000, tr!("Sem limites", "Limitless"), 100),
    ]
}

/// Every achievement, with how far `taken` has gone; with `standard`, the Ultimate Edition's
/// places do not count.
pub fn list(a: &Atlas, taken: &BTreeSet<String>, standard: bool) -> Vec<Ach> {
    let mut count: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for l in a.locs.iter().filter(|l| !(standard && l.ultimate)) {
        let c = count.entry(l.kind.as_str()).or_default();
        c.0 += 1;
        if taken.contains(&l.id) {
            c.1 += 1;
        }
    }
    let mut out = Vec::new();
    let (mut all, mut all_found) = (0, 0);
    let mut groups: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for k in a.kinds.iter().filter(|k| k.found) {
        let (total, found) = count.get(k.key.as_str()).copied().unwrap_or_default();
        if total == 0 {
            continue;
        }
        all += total;
        all_found += found;
        let g = groups.entry(k.group.as_str()).or_default();
        g.0 += total;
        g.1 += found;
        let name = kind_name(&k.key, &k.name);
        let steps: &[u32] = if total >= 10 { &[1, 25, 50, 100] } else if total >= 2 { &[1, 100] } else { &[100] };
        for &p in steps {
            let need = if p == 1 { 1 } else { (total * p as usize).div_ceil(100) };
            let (tier, what, points) = match p {
                1 => (tr!("Primeira descoberta", "First find"), trf!("Encontre 1 item de {name}.", "Find 1 of {name}."), 5),
                25 => (tr!("Pegando o jeito", "Getting the hang of it"), trf!("Encontre {need} de {total} (25%).", "Find {need} of {total} (25%)."), 10),
                50 => (tr!("Meio caminho", "Halfway there"), trf!("Encontre {need} de {total} (metade).", "Find {need} of {total} (half)."), 20),
                _ => (tr!("Completo", "Complete"), trf!("Encontre todos os {total}.", "Find all {total}."), 30 + (total as u32 / 10).min(70)),
            };
            out.push(Ach {
                id: format!("kind:{}:{p}", k.key),
                icon: k.icon.clone(),
                icon_key: k.key.clone(),
                title: format!("{tier}: {name}"),
                what,
                group: k.group.clone(),
                have: found.min(need),
                need,
                points,
                rarity: Rarity::from_points(points),
            });
        }
    }
    for (g, (total, found)) in groups {
        let name = group_title(g);
        out.push(Ach {
            id: format!("group:{g}"),
            icon: group_icon(g).to_owned(),
            icon_key: "crown".into(),
            title: trf!("Mestre: {name}", "Master: {name}"),
            what: trf!("Encontre tudo de {name} ({total} itens).", "Find everything in {name} ({total} items)."),
            group: g.to_owned(),
            have: found.min(total),
            need: total,
            points: 150,
            rarity: Rarity::Legendary,
        });
    }
    for (need, name, points) in milestones() {
        if need >= all {
            continue;
        }
        out.push(Ach {
            id: format!("all:{need}"),
            icon: "🏆".into(),
            icon_key: "trophy".into(),
            title: name.to_owned(),
            what: trf!("Encontre {need} itens no mapa, de qualquer tipo.", "Find {need} items on the map, of any kind."),
            group: String::new(),
            have: all_found.min(need),
            need,
            points,
            rarity: Rarity::from_points(points),
        });
    }
    if all > 0 {
        out.push(Ach {
            id: "all:100%".into(),
            icon: "👑".into(),
            icon_key: "crown".into(),
            title: "100% Leonida".into(),
            what: trf!("Encontre todos os {all} itens do mapa.", "Find all {all} items on the map."),
            group: String::new(),
            have: all_found.min(all),
            need: all,
            points: 500,
            rarity: Rarity::Legendary,
        });
    }
    out
}

/// Full achievement list: standard map achievements + creative regional, combination and streak ones.
pub fn list_full(
    a: &Atlas,
    taken: &BTreeSet<String>,
    standard: bool,
    recent_pickups: &[std::time::Instant],
    unlocked: &BTreeMap<String, String>,
) -> Vec<Ach> {
    let mut out = list(a, taken, standard);

    let foundable_kinds: BTreeSet<&str> = a.kinds.iter().filter(|k| k.found).map(|k| k.key.as_str()).collect();
    let collectible_kinds: BTreeSet<&str> = a
        .kinds
        .iter()
        .filter(|k| k.found && k.group == "Collectibles")
        .map(|k| k.key.as_str())
        .collect();

    let mut kind_found: BTreeMap<&str, usize> = BTreeMap::new();
    let mut area_counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for l in a.locs.iter().filter(|l| !(standard && l.ultimate) && foundable_kinds.contains(l.kind.as_str())) {
        let is_taken = taken.contains(&l.id);
        if is_taken {
            *kind_found.entry(l.kind.as_str()).or_default() += 1;
        }
        if !l.area.is_empty() {
            let e = area_counts.entry(l.area.as_str()).or_default();
            e.0 += 1;
            if is_taken {
                e.1 += 1;
            }
        }
    }

    // 1. Combination achievements ("Um de cada", "Luxo em Leonida", "Do fundo do mar ao céu")
    let distinct_kinds = kind_found.len();
    for (need, title, what, points) in [
        (5usize, tr!("Um pouco de tudo", "A bit of everything"), tr!("Encontre pelo menos 1 item em 5 categorias diferentes.", "Find at least 1 item in 5 different categories."), 25u32),
        (10usize, tr!("Colecionador eclético", "Eclectic collector"), tr!("Encontre pelo menos 1 item em 10 categorias diferentes.", "Find at least 1 item in 10 different categories."), 60u32),
    ] {
        if foundable_kinds.len() >= need {
            out.push(Ach {
                id: format!("combo:variety:{need}"),
                icon: "✦".into(),
                icon_key: "combo".into(),
                title: title.into(),
                what: what.into(),
                group: "Special".into(),
                have: distinct_kinds.min(need),
                need,
                points,
                rarity: Rarity::from_points(points),
            });
        }
    }

    let active_collectibles: Vec<&str> = collectible_kinds
        .iter()
        .copied()
        .filter(|k| a.locs.iter().any(|l| l.kind == *k && !(standard && l.ultimate)))
        .collect();
    if active_collectibles.len() >= 4 {
        let have = active_collectibles.iter().filter(|k| kind_found.get(*k).copied().unwrap_or(0) > 0).count();
        let need = active_collectibles.len();
        out.push(Ach {
            id: "combo:all_collectibles_one".into(),
            icon: "✦".into(),
            icon_key: "star".into(),
            title: tr!("Degustação completa", "Full sampler").into(),
            what: trf!("Encontre pelo menos 1 item de cada uma das {need} categorias de colecionáveis.", "Find at least 1 item in each of the {need} collectible categories."),
            group: "Special".into(),
            have: have.min(need),
            need,
            points: 80,
            rarity: Rarity::Epic,
        });
    }

    let has_kind = |k: &str| usize::from(kind_found.get(k).copied().unwrap_or(0) > 0);
    if foundable_kinds.contains("watch") && foundable_kinds.contains("doubloon") {
        let have = has_kind("watch") + has_kind("doubloon");
        out.push(Ach {
            id: "combo:luxury".into(),
            icon: "⌚".into(),
            icon_key: "watch".into(),
            title: tr!("Vida de luxo", "High life").into(),
            what: tr!("Encontre pelo menos 1 relógio de luxo e 1 dobrão.", "Find at least 1 luxury watch and 1 doubloon.").into(),
            group: "Special".into(),
            have,
            need: 2,
            points: 30,
            rarity: Rarity::Rare,
        });
    }
    if foundable_kinds.contains("underwater") && (foundable_kinds.contains("stunt") || foundable_kinds.contains("basejump")) {
        let air = usize::from(kind_found.get("stunt").copied().unwrap_or(0) > 0 || kind_found.get("basejump").copied().unwrap_or(0) > 0);
        let have = has_kind("underwater") + air;
        out.push(Ach {
            id: "combo:sea_and_sky".into(),
            icon: "🌊".into(),
            icon_key: "underwater".into(),
            title: tr!("Do fundo do mar ao céu", "Deep sea to sky").into(),
            what: tr!("Encontre 1 descoberta submarina e complete 1 salto acrobático ou BASE.", "Find 1 underwater discovery and 1 stunt or BASE jump.").into(),
            group: "Special".into(),
            have,
            need: 2,
            points: 35,
            rarity: Rarity::Rare,
        });
    }

    // 2. Regional achievements ("Limpe [Região]" & "Volta por Leonida")
    let regions_visited = area_counts.values().filter(|(_, f)| *f > 0).count();
    let total_regions = area_counts.len();
    for (need, title, points) in [
        (3usize, tr!("Pé na estrada", "Road trip"), 20u32),
        (6usize, tr!("Volta por Leonida", "Around Leonida"), 50u32),
    ] {
        if total_regions >= need {
            out.push(Ach {
                id: format!("region:visited:{need}"),
                icon: "🧭".into(),
                icon_key: "region".into(),
                title: title.into(),
                what: trf!("Encontre itens em {need} regiões diferentes do mapa.", "Find items in {need} different map regions."),
                group: "Special".into(),
                have: regions_visited.min(need),
                need,
                points,
                rarity: Rarity::from_points(points),
            });
        }
    }

    let mut major_areas: Vec<(&str, usize, usize)> = area_counts
        .into_iter()
        .filter(|(_, (total, _))| *total >= 10)
        .map(|(name, (total, found))| (name, total, found))
        .collect();
    major_areas.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    major_areas.truncate(10);
    for (area, total, found) in major_areas {
        let slug: String = area.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let points = (40 + (total as u32 / 5)).min(120);
        out.push(Ach {
            id: format!("region:clear:{slug}"),
            icon: "🧭".into(),
            icon_key: "region".into(),
            title: trf!("Limpe {area}", "Clear {area}"),
            what: trf!("Encontre todos os {total} itens em {area}.", "Find all {total} items in {area}."),
            group: "Special".into(),
            have: found.min(total),
            need: total,
            points,
            rarity: Rarity::from_points(points),
        });
    }

    // 3. Streak / Session achievements (persisted once unlocked)
    let in_10m = recent_pickups.iter().filter(|t| t.elapsed().as_secs() <= 600).count();
    let in_30m = recent_pickups.iter().filter(|t| t.elapsed().as_secs() <= 1800).count();
    for (id, count, need, title, what, points) in [
        ("streak:3_10m", in_10m, 3usize, tr!("Na sequência", "On a roll"), tr!("Pegue 3 itens em menos de 10 minutos.", "Pick up 3 items within 10 minutes."), 20u32),
        ("streak:5_10m", in_10m, 5usize, tr!("Mão quente", "Hot streak"), tr!("Pegue 5 itens em menos de 10 minutos.", "Pick up 5 items within 10 minutes."), 45u32),
        ("streak:10_30m", in_30m, 10usize, tr!("Maratona de Leonida", "Leonida marathon"), tr!("Pegue 10 itens em menos de 30 minutos.", "Pick up 10 items within 30 minutes."), 75u32),
    ] {
        let have = if unlocked.contains_key(id) { need } else { count.min(need) };
        out.push(Ach {
            id: id.into(),
            icon: "⚡".into(),
            icon_key: "streak".into(),
            title: title.into(),
            what: what.into(),
            group: "Special".into(),
            have,
            need,
            points,
            rarity: Rarity::from_points(points),
        });
    }

    out
}

pub fn file() -> PathBuf {
    crate::mapa::map::dir().join("conquistas.txt")
}

/// The ones reached so far, by id, with their day; `None` when nothing was ever kept.
pub fn load() -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(file()).ok()?;
    Some(parse(&text))
}

pub fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let (id, day) = l.split_once('\t').unwrap_or((l, ""));
            let id = id.trim();
            (!id.is_empty()).then(|| (id.to_owned(), day.trim().to_owned()))
        })
        .collect()
}

pub fn text(got: &BTreeMap<String, String>) -> String {
    got.iter().map(|(id, day)| format!("{id}\t{day}")).collect::<Vec<_>>().join("\r\n")
}

pub fn save(got: &BTreeMap<String, String>) -> std::io::Result<()> {
    std::fs::create_dir_all(crate::mapa::map::dir())?;
    crate::atomic::write_atomic(&file(), text(got))
}

/// Today, `yyyy-mm-dd` (UTC is close enough for a day).
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    day_of(secs / 86_400)
}

/// The civil date of a day counted from 1970-01-01.
pub fn day_of(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `yyyy-mm-dd` as the window's language writes it.
pub fn show_day(day: &str) -> String {
    match (crate::mapa::util::en(), day.splitn(3, '-').collect::<Vec<_>>().as_slice()) {
        (false, [y, m, d]) => format!("{d}/{m}/{y}"),
        _ => day.to_owned(),
    }
}

/// What newly reached achievements to keep and announce: the ones of `list` reached and not in
/// `got`. They are put in `got` with `day`.
pub fn newly_reached(list: &[Ach], got: &mut BTreeMap<String, String>, day: &str) -> Vec<Ach> {
    let mut new = Vec::new();
    for a in list.iter().filter(|a| a.reached()) {
        if !got.contains_key(&a.id) {
            got.insert(a.id.clone(), day.to_owned());
            new.push(a.clone());
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapa::atlas::{Kind, Loc};

    fn atlas() -> Atlas {
        let kind = |key: &str, group: &str, found: bool| Kind { key: key.into(), name: key.into(), colour: [0; 3], icon: "x".into(), group: group.into(), found };
        let loc = |id: &str, kind: &str, ultimate: bool| Loc {
            id: id.into(),
            key: String::new(),
            kind: kind.into(),
            x: 0.0,
            y: 0.0,
            name: id.into(),
            what: String::new(),
            description: String::new(),
            screenshot: None,
            area: String::new(),
            ultimate,
            community: false,
        };
        let mut locs: Vec<Loc> = (0..20).map(|i| loc(&format!("package-{i:03}"), "package", false)).collect();
        locs.push(loc("bottle-001", "bottle", false));
        locs.push(loc("bottle-002", "bottle", true));
        locs.push(loc("shop-001", "shop", false));
        Atlas {
            moved: vec![],
            groups: vec!["Collectibles".into(), "Places".into()],
            kinds: vec![kind("package", "Collectibles", true), kind("bottle", "Collectibles", true), kind("shop", "Places", false)],
            locs,
            labels: vec![],
            pins: vec![],
            ..Atlas::default()
        }
    }

    #[test]
    fn steps_follow_the_kinds_and_the_edition() {
        let a = atlas();
        let none = BTreeSet::new();
        let l = list(&a, &none, false);
        let ids: Vec<&str> = l.iter().map(|x| x.id.as_str()).collect();
        assert!(ids.contains(&"kind:package:1") && ids.contains(&"kind:package:25") && ids.contains(&"kind:package:100"));
        assert!(ids.contains(&"kind:bottle:1") && ids.contains(&"kind:bottle:100") && !ids.contains(&"kind:bottle:25"));
        assert!(!ids.iter().any(|i| i.contains("shop")), "places are not found");
        assert!(ids.contains(&"group:Collectibles") && ids.contains(&"all:10") && ids.contains(&"all:100%"));
        assert!(!ids.contains(&"all:50"), "a milestone above everything there is is left out");
        let quarter = l.iter().find(|x| x.id == "kind:package:25").unwrap();
        assert_eq!(quarter.need, 5);
        // The standard edition leaves the Ultimate bottle out: one bottle, one step.
        let std = list(&a, &none, true);
        assert!(std.iter().any(|x| x.id == "kind:bottle:100") && !std.iter().any(|x| x.id == "kind:bottle:1"));
    }

    #[test]
    fn reaching_is_kept_once() {
        let a = atlas();
        let taken: BTreeSet<String> = (0..5).map(|i| format!("package-{i:03}")).collect();
        let mut got = BTreeMap::new();
        let new = newly_reached(&list(&a, &taken, false), &mut got, "2026-12-14");
        let ids: Vec<&str> = new.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["kind:package:1", "kind:package:25"]);
        assert!(newly_reached(&list(&a, &taken, false), &mut got, "2026-12-15").is_empty());
        assert_eq!(parse(&text(&got)), got);
        assert_eq!(got["kind:package:1"], "2026-12-14");
    }

    #[test]
    fn days_are_civil_dates() {
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(20_436), "2025-12-14");
        assert_eq!(day_of(11_016), "2000-02-29");
    }
}
