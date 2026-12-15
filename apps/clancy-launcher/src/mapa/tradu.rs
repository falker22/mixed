//! The map's items in Portuguese: the names' common words and the descriptions' common
//! sentences. The points come in English (Open GTA 6 Map, GTAVIMap); proper names stay as they
//! are, and a sentence not in the table stays in English (the card offers a translator for it).

/// Parts of names, in the order tried (longer first where one holds another).
const NAMES: &[(&str, &str)] = &[
    ("Yellow Loot Box", "Caixa amarela"),
    ("Meteorite Fragment", "Fragmento de meteorito"),
    ("Meteorite", "Meteorito"),
    ("SCOOP Containers", "Contêineres SCOOP"),
    ("SCOOP Container", "Contêiner SCOOP"),
    ("Towable ATM", "Caixa eletrônico rebocável"),
    ("ATM", "Caixa eletrônico"),
    ("Gold Doubloon", "Dobrão de ouro"),
    ("Electric Vehicle Charger", "Carregador de carro elétrico"),
    ("EV Charger", "Carregador elétrico"),
    ("Street Food Vendor", "Vendedor de comida de rua"),
    ("Cocaine Flamingo", "Flamingo de cocaína"),
    ("Scuba Gear", "Equipamento de mergulho"),
    ("Street Trash", "Lixo de rua"),
    ("Street Art", "Arte de rua"),
    ("Manhole Tag", "Marca de bueiro"),
    ("Book Swap", "Troca de livros"),
    ("Stunt Jump", "Salto acrobático"),
    ("Baseball Bat", "Taco de beisebol"),
    ("Pipe Wrench", "Chave de cano"),
    ("Mailbox", "Caixa de correio"),
    ("Safe", "Cofre"),
    ("Cafe", "Café"),
    ("Hoop", "Cesta"),
    ("Wheel", "Roda"),
    ("Pallet", "Palete"),
    ("Mattress", "Colchão"),
    ("Fridge", "Geladeira"),
    ("Container", "Contêiner"),
    ("Luxury Watch", "Relógio de luxo"),
    ("Watch", "Relógio"),
    ("Magazine", "Revista"),
    ("Treasure", "Tesouro"),
    ("Shipwreck", "Naufrágio"),
    ("Wreck", "Naufrágio"),
    ("(roof)", "(telhado)"),
    ("(rooftop)", "(cobertura)"),
    ("(phone box)", "(orelhão)"),
    ("(dock)", "(cais)"),
    ("(Standard)", "(Padrão)"),
    ("(Silver)", "(Prata)"),
    ("(Gold)", "(Ouro)"),
    ("(Platinum)", "(Platina)"),
    ("(White)", "(Branca)"),
    ("(Pink)", "(Rosa)"),
    ("(Blue Deep Red)", "(Azul e vermelho-escuro)"),
    ("(Deep Red)", "(Vermelho-escuro)"),
    ("(Blue)", "(Azul)"),
    ("(Red)", "(Vermelha)"),
    ("(Green)", "(Verde)"),
    ("(Black)", "(Preta)"),
    ("(Purple)", "(Roxa)"),
];

/// Whole sentences, with each number written as N (put back in order).
const SENTENCES: &[(&str, &str)] = &[
    ("A meteorite fragment on the bottom, about N m under water.", "Um fragmento de meteorito no fundo, a uns N m de profundidade."),
    ("A meteorite fragment lying on the ground.", "Um fragmento de meteorito caído no chão."),
    ("A gold doubloon on the sea floor, about N m under water.", "Um dobrão de ouro no fundo do mar, a uns N m de profundidade."),
    ("No code needed.", "Não precisa de código."),
    ("Open it with the Cut-Off Tool.", "Abra com a serra (Cut-Off Tool)."),
    ("Random contents (a card, cash, jewelry...).", "Conteúdo aleatório (uma carta, dinheiro, joias...)."),
    ("On the roof.", "No telhado."),
    ("On the rooftop.", "Na cobertura."),
    ("On the roof of the building.", "No telhado do prédio."),
    ("In the garage.", "Na garagem."),
    ("On the dock.", "No cais."),
    ("Under the bridge.", "Debaixo da ponte."),
    ("At the top of the tower.", "No alto da torre."),
    ("On top of the tower.", "No alto da torre."),
    ("Inside the building.", "Dentro do prédio."),
    ("On the table.", "Em cima da mesa."),
    ("Behind the house.", "Atrás da casa."),
    ("Two safes here, in different rooms or on different floors.", "Dois cofres aqui, em cômodos ou andares diferentes."),
    ("Can contain cash.", "Pode ter dinheiro."),
    ("Can contain money.", "Pode ter dinheiro."),
    ("Contains cash.", "Tem dinheiro."),
    ("Can contain $N.", "Pode ter $N."),
    ("Can contain a wallet.", "Pode ter uma carteira."),
    ("Can contain a collectible card.", "Pode ter uma carta colecionável."),
    ("A card can be inside.", "Pode ter uma carta dentro."),
    ("Contents are random.", "O conteúdo é aleatório."),
    ("It needs a code that is set in the game: look for it nearby, on a note, a computer or a person.", "Precisa de um código definido no jogo: procure por perto, num bilhete, num computador ou com alguém."),
    ("One needs a code that is set in the game: look for it nearby, on a note, a computer or a person.", "Um deles precisa de um código definido no jogo: procure por perto, num bilhete, num computador ou com alguém."),
    ("The other needs no code.", "O outro não precisa de código."),
    ("Its position is estimated from the trailers and screenshots.", "A posição foi estimada pelos trailers e imagens."),
    ("Stunt jump on the roof.", "Salto acrobático no telhado."),
    ("Scan it with WAiNK.", "Escaneie com o WAiNK."),
    ("Scan it with the WAiNK app (a path tag, not a real manhole cover).", "Escaneie com o app WAiNK (é uma marca no chão, não uma tampa de bueiro de verdade)."),
    ("A viable robbery target now that you have a dye pack jammer.", "Dá para assaltar agora que você tem o bloqueador de tinta."),
    ("Garage offering repairs and resprays to lower recognition.", "Oficina que conserta e repinta para baixar o reconhecimento."),
    ("They also buy and register vehicles with standard trackers.", "Também compra e registra veículos com rastreador comum."),
    ("Ammu-Nation distributor that stocks guns, mods, ammo, and equipment.", "Ammu-Nation com armas, modificações, munição e equipamento."),
    ("Pawn shop that buys collectibles, like cards, doubloons and meteorites.", "Loja de penhores que compra colecionáveis, como cartas, dobrões e meteoritos."),
    ("Electronics shop selling headphones, earbuds, and phone cases.", "Loja de eletrônicos com fones e capinhas de celular."),
    ("Liquor store selling beer, snacks, and smokes.", "Loja de bebidas com cerveja, salgadinhos e cigarros."),
    ("Large bank with marked bills on site.", "Banco grande com notas marcadas."),
    ("Small bank with marked bills on site.", "Banco pequeno com notas marcadas."),
    ("Loan store with marked bills on site.", "Financeira com notas marcadas."),
    ("Small, high-end jewelry store with luxury pieces for wealthy clientele.", "Joalheria pequena e cara, com peças de luxo."),
    ("Small, low-end jewelry store with a range of merchandise.", "Joalheria pequena e simples, com peças variadas."),
    ("Meditate once as Jason and once as Lucia.", "Medite uma vez como Jason e outra como Lucia."),
    ("Drive-thru car wash that offers a quick in-and-out service.", "Lava-rápido drive-thru, entra e sai."),
    ("Clothing store specializing in denim, selling everyday attire, footwear, and accessories.", "Loja de roupas de jeans, roupas do dia a dia, calçados e acessórios."),
    ("Retail chain selling athletic clothing, footwear, and accessories.", "Rede de lojas de roupa esportiva, calçados e acessórios."),
    ("Shoe store specializing in sneakers and accessories.", "Loja de tênis e acessórios."),
    ("Fashion retailer selling vibrant clubwear, footwear, and accessories.", "Loja de roupa de balada, calçados e acessórios."),
    ("Fashion retailer selling high-end clothes, footwear, and accessories.", "Loja de roupa de grife, calçados e acessórios."),
    ("Vintage store selling clothing, footwear, and accessories at a bargain.", "Brechó com roupas, calçados e acessórios baratos."),
    ("High-end shoe store specializing in dress shoes, boots, and sandals.", "Sapataria de luxo com sapatos sociais, botas e sandálias."),
    ("Shoe store selling discount sneakers, boots, and sandals.", "Sapataria barata com tênis, botas e sandálias."),
    ("Challenge: Land a front flip.", "Desafio: aterrisse com um mortal para a frente."),
    ("Challenge: Land a backflip.", "Desafio: aterrisse com um mortal para trás."),
    ("Challenge: Land the jump using a personal vehicle.", "Desafio: complete o salto com um veículo seu."),
    ("A member reports the code N.", "Um jogador informou o código N."),
    ("A member found a watch and cash.", "Um jogador achou um relógio e dinheiro."),
];

/// "Label: value" starts, the value kept (translated if it is a common word).
const LABELS: &[(&str, &str)] = &[
    ("Security: ", "Segurança: "),
    ("Take value: ", "Valor do roubo: "),
    ("Set: ", "Conjunto: "),
    ("Style: ", "Estilo: "),
    ("Inventory: ", "Estoque: "),
    ("Robbery: ", "Assalto: "),
    ("Gang: ", "Gangue: "),
    ("Price: ", "Preço: "),
    ("Parking spots: ", "Vagas: "),
    ("Code: ", "Código: "),
    ("Unlocked: Chapter ", "Liberado: Capítulo "),
    ("The code is one of: ", "O código é um destes: "),
    ("Challenge: ", "Desafio: "),
];

const VALUES: &[(&str, &str)] = &[
    ("Low", "baixa"),
    ("Medium", "média"),
    ("High", "alta"),
    ("Standard", "padrão"),
    ("Expanded", "ampliado"),
    ("Teller", "caixa"),
    ("Vault", "cofre-forte"),
    ("Independent", "independente"),
    ("Casual", "casual"),
    ("Formal", "social"),
    ("Sportswear", "esportiva"),
    ("Souvenir", "lembrança"),
    ("Thrift", "brechó"),
    ("Unisex", "unissex"),
    ("Beauty Salon", "salão de beleza"),
];

fn en() -> bool {
    crate::mapa::util::en()
}

/// A name in Portuguese: its common words, the rest kept.
pub fn name(s: &str) -> String {
    if en() || s.is_empty() {
        return s.to_owned();
    }
    let mut out = s.to_owned();
    for (e, p) in NAMES {
        if out.contains(e) {
            out = out.replace(e, p);
        }
    }
    // "Hoop 12 - Vice-Dale County" -> "Cesta 12 - Condado de Vice-Dale".
    if let Some(i) = out.find(" County") {
        let head = &out[..i];
        let start = [head.rfind(" - ").map(|j| j + 3), head.rfind(": ").map(|j| j + 2), head.rfind('(').map(|j| j + 1)].into_iter().flatten().max().unwrap_or(0);
        let place = out[start..i].trim().to_owned();
        out = format!("{}Condado de {}{}", &out[..start], place, &out[i + 7..]);
    }
    out
}

/// A sentence with its numbers taken out (as N) and the numbers.
fn template(s: &str) -> (String, Vec<String>) {
    let (mut t, mut nums, mut cur) = (String::new(), Vec::new(), String::new());
    let b: Vec<char> = s.chars().collect();
    for (i, &c) in b.iter().enumerate() {
        let decimal = c == '.' && !cur.is_empty() && b.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || decimal {
            cur.push(c);
        } else {
            if !cur.is_empty() {
                t.push('N');
                nums.push(std::mem::take(&mut cur));
            }
            t.push(c);
        }
    }
    if !cur.is_empty() {
        t.push('N');
        nums.push(cur);
    }
    (t, nums)
}

fn refill(pt: &str, nums: &[String]) -> String {
    let mut it = nums.iter();
    let mut out = String::new();
    for c in pt.chars() {
        if c == 'N' && let Some(n) = it.next() {
            out.push_str(n);
        } else {
            out.push(c);
        }
    }
    out
}

/// One sentence in Portuguese, or none if it is not known.
fn sentence(s: &str) -> Option<String> {
    let (end, body) = match s.strip_suffix(';') {
        Some(b) => (";", b),
        None => ("", s),
    };
    let (t, nums) = template(body);
    if let Some((_, p)) = SENTENCES.iter().find(|(e, _)| *e == t) {
        return Some(refill(p, &nums) + end);
    }
    if let Some(rest) = body.strip_prefix("One of Kenton's treasures in the ").and_then(|r| r.strip_suffix(" wreck: dive down and dig it up with the metal detector.")) {
        return Some(format!("Um dos tesouros do Kenton no naufrágio {rest}: mergulhe e desenterre com o detector de metais.{end}"));
    }
    for (e, p) in LABELS {
        if let Some(v) = body.strip_prefix(e) {
            let v = VALUES.iter().find(|(ve, _)| *ve == v).map_or(v, |(_, vp)| vp);
            let v = v.replace("Chapter", "Capítulo");
            return Some(format!("{p}{v}{end}"));
        }
    }
    None
}

/// A description in Portuguese, sentence by sentence; what is not known stays in English.
/// The second value says whether all of it was translated.
pub fn text(s: &str) -> (String, bool) {
    if en() || s.trim().is_empty() {
        return (s.to_owned(), true);
    }
    let mut out = String::new();
    let mut all = true;
    let mut start = 0;
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut cut = |end: usize, out: &mut String, all: &mut bool| {
        let part = s[start..end].trim();
        if !part.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            match sentence(part) {
                Some(p) => out.push_str(&p),
                None => {
                    *all = false;
                    out.push_str(part);
                }
            }
        }
        start = end;
    };
    for (k, &(i, c)) in chars.iter().enumerate() {
        let next_space = chars.get(k + 1).is_some_and(|(_, n)| n.is_whitespace());
        if matches!(c, '.' | '!' | '?' | ';') && next_space {
            cut(i + c.len_utf8(), &mut out, &mut all);
        }
    }
    cut(s.len(), &mut out, &mut all);
    (out, all)
}

/// A link to read a description in Portuguese with an online translator.
pub fn translator_link(s: &str) -> String {
    let mut q = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => q.push(b as char),
            b' ' => q.push_str("%20"),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://translate.google.com/?sl=en&tl=pt&op=translate&text={q}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_sentences() {
        crate::mapa::util::set_en(false);
        assert_eq!(name("Cocaine Flamingo: Leonard County #2"), "Flamingo de cocaína: Condado de Leonard #2");
        assert_eq!(name("Hoop 12 - Vice-Dale County"), "Cesta 12 - Condado de Vice-Dale");
        assert_eq!(name("Santiago Lopez (Standard)"), "Santiago Lopez (Padrão)");
        assert_eq!(text("A meteorite fragment on the bottom, about 39 m under water.").0, "Um fragmento de meteorito no fundo, a uns 39 m de profundidade.");
        let (t, all) = text("Security: Low; Take value: $1,200 - $3,400");
        assert_eq!(t, "Segurança: baixa; Valor do roubo: $1,200 - $3,400");
        assert!(all);
        let (t, all) = text("Behind the house. Next to a red car.");
        assert_eq!(t, "Atrás da casa. Next to a red car.");
        assert!(!all);
    }
}
