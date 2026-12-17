//! Mixed: where the title's code handles its save block (`JSAV`), found in the loaded image
//! with no fixed addresses, so that a title update does not break it.
//!
//! The save proper starts with the magic `JSAV` (`0x5641534A` read as a little-endian `u32`).
//! The code that reads a save compares a value against that magic; the code that writes one
//! stores it. Both carry the magic as an instruction's immediate, so the executable sections are
//! searched for its four bytes, and each hit is decoded from the start of the function it is in
//! (the image's exception table, `.pdata`, gives the bounds) to find the instruction whose
//! immediate it is: a `cmp` or `test` is a read, a store to memory a write, a load into a
//! register is noted as such (it may be compared later).
//!
//! This only finds and logs (`CLANCY_JSAV_FIND=1`, or with `CLANCY_JSAV=1`); nothing is patched.

use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};

/// `JSAV` as a little-endian `u32`.
pub const MAGIC: u32 = u32::from_le_bytes(*b"JSAV");

/// What an instruction does with the magic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Compared against (`cmp`, `test`): the save is read here.
    Read,
    /// Stored to memory: the save is written here.
    Write,
    /// Put in a register; what happens next is not followed.
    Load,
    /// Another instruction with the magic as its immediate.
    Other,
}

/// One instruction with the magic as its immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The instruction's address.
    pub at: u64,
    /// The function it is in (start, end), from the exception table; `None` when the table has
    /// no entry for it.
    pub function: Option<(u64, u64)>,
    pub use_: Use,
    /// The instruction as text, for the log.
    pub text: String,
}

/// The functions of an exception table (`RUNTIME_FUNCTION` entries: begin, end, unwind RVAs),
/// as (begin, end) RVAs, sorted. An entry whose unwind info chains to its parent
/// (`UNW_FLAG_CHAININFO`) is a part of the parent: it is given the parent's begin, so a hit in
/// the part is decoded from the parent's start.
pub fn functions(pdata: &[u8], image: &[u8]) -> Vec<(u32, u32)> {
    let rd = |b: &[u8], at: usize| b.get(at..at + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let mut out = Vec::with_capacity(pdata.len() / 12);
    for entry in pdata.chunks_exact(12) {
        let (Some(begin), Some(end), Some(unwind)) = (rd(entry, 0), rd(entry, 4), rd(entry, 8)) else { continue };
        if begin == 0 || end <= begin {
            continue;
        }
        let mut first = begin;
        // Follow chained unwind info (at most a few links) to the parent's begin.
        let mut info = unwind as usize;
        for _ in 0..8 {
            let Some(&head) = image.get(info) else { break };
            const UNW_FLAG_CHAININFO: u8 = 0x4;
            if (head >> 3) & UNW_FLAG_CHAININFO == 0 {
                break;
            }
            let Some(&codes) = image.get(info + 2) else { break };
            // The chained RUNTIME_FUNCTION follows the unwind codes, padded to an even count.
            let after = info + 4 + (codes as usize).next_multiple_of(2) * 2;
            let (Some(pbegin), Some(punwind)) = (rd(image, after), rd(image, after + 8)) else { break };
            first = pbegin;
            info = punwind as usize;
        }
        out.push((first, end));
    }
    out.sort_unstable();
    out
}

/// The function `rva` is in, among `funcs` (sorted, as [`functions`] gives them): the widest
/// range that holds it.
fn containing(funcs: &[(u32, u32)], rva: u32) -> Option<(u32, u32)> {
    let after = funcs.partition_point(|&(b, _)| b <= rva);
    funcs[..after].iter().rev().take(64).filter(|&&(_, e)| rva < e).min_by_key(|&&(b, _)| b).copied()
}

/// The instructions of `code` (which starts at RVA `start` of an image at `base`) that have the
/// magic as an immediate, each decoded from its function's start where `funcs` names it, else
/// from up to 15 bytes before it.
pub fn find(code: &[u8], start: u32, base: u64, funcs: &[(u32, u32)]) -> Vec<Found> {
    let needle = MAGIC.to_le_bytes();
    let mut found: Vec<Found> = Vec::new();
    let mut i = 0;
    while let Some(k) = code.get(i..).and_then(|rest| rest.windows(4).position(|w| w == needle)) {
        let hit = i + k;
        i = hit + 1;
        let hit_rva = start + hit as u32;
        let function = containing(funcs, hit_rva).filter(|&(b, e)| b >= start && (e - start) as usize <= code.len());
        // From the function's start first; where that does not land on the hit (a gap of data
        // in a chained function), backing up from the hit.
        let tries: Vec<(u32, usize)> = function
            .map(|(b, e)| (b, (e - start) as usize))
            .into_iter()
            .chain((1..=15u32).filter_map(|back| hit_rva.checked_sub(back)).filter(|&r| r >= start).map(|r| (r, (hit + 4).min(code.len()))))
            .collect();
        for (from, to) in tries {
            let from_at = (from - start) as usize;
            let mut decoder = Decoder::with_ip(64, &code[from_at..to], base + u64::from(from), DecoderOptions::NONE);
            let mut got = None;
            for insn in &mut decoder {
                let (a, b) = (insn.ip() - base, insn.ip() - base + insn.len() as u64);
                if u64::from(hit_rva) < a || u64::from(hit_rva) + 4 > b {
                    if a > u64::from(hit_rva) {
                        break;
                    }
                    continue;
                }
                if insn.is_invalid() {
                    break;
                }
                let has = (0..insn.op_count()).any(|n| {
                    matches!(insn.op_kind(n), OpKind::Immediate32 | OpKind::Immediate32to64) && insn.immediate(n) as u32 == MAGIC
                });
                if has {
                    let use_ = match insn.mnemonic() {
                        Mnemonic::Cmp | Mnemonic::Test => Use::Read,
                        Mnemonic::Mov if insn.op0_kind() == OpKind::Memory => Use::Write,
                        Mnemonic::Mov => Use::Load,
                        _ => Use::Other,
                    };
                    got = Some(Found {
                        at: insn.ip(),
                        function: function.map(|(b, e)| (base + u64::from(b), base + u64::from(e))),
                        use_,
                        text: format!("{:?} op0 {:?} mem {:?}+{:#x} ({} bytes)", insn.mnemonic(), insn.op0_kind(), insn.memory_base(), insn.memory_displacement64(), insn.len()),
                    });
                }
                break;
            }
            if let Some(f) = got {
                if !found.iter().any(|g| g.at == f.at) {
                    found.push(f);
                }
                break;
            }
        }
    }
    found
}

/// The image's exception table and code, read where the image is mapped at `base`: the
/// headers give the table's RVA and size. `None` where the headers are not there.
///
/// # Safety
/// `base` is a mapped image of `size` bytes.
pub unsafe fn exception_table(base: usize, size: usize) -> Option<(u32, u32)> {
    // SAFETY: the caller's mapped image.
    let image = unsafe { std::slice::from_raw_parts(base as *const u8, size.min(0x1000)) };
    let rd32 = |at: usize| image.get(at..at + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let rd16 = |at: usize| image.get(at..at + 2).map(|s| u16::from_le_bytes(s.try_into().unwrap()));
    if image.get(0..2) != Some(b"MZ") {
        return None;
    }
    let pe = rd32(0x3C)? as usize;
    if image.get(pe..pe + 4) != Some(b"PE\0\0") {
        return None;
    }
    let opt = pe + 24;
    if rd16(opt)? != 0x20B {
        return None;
    }
    // PE32+: data directories at 112; the exception table is the fourth.
    let dir = opt + 112 + 3 * 8;
    let (rva, len) = (rd32(dir)?, rd32(dir + 4)?);
    (rva != 0 && len != 0 && (rva as usize + len as usize) <= size).then_some((rva, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compare_is_a_read_and_a_store_a_write() {
        // cmp dword [rcx], 'JSAV'; jne +0; mov dword [rdx], 'JSAV'; mov eax, 'JSAV'; ret
        let mut code = vec![0x81, 0x39];
        code.extend(MAGIC.to_le_bytes());
        code.extend([0x75, 0x00, 0xC7, 0x02]);
        code.extend(MAGIC.to_le_bytes());
        code.push(0xB8);
        code.extend(MAGIC.to_le_bytes());
        code.push(0xC3);
        let funcs = [(0x1000, 0x1000 + code.len() as u32)];
        let found = find(&code, 0x1000, 0x1_4000_0000, &funcs);
        let uses: Vec<Use> = found.iter().map(|f| f.use_).collect();
        assert_eq!(uses, [Use::Read, Use::Write, Use::Load]);
        assert_eq!(found[0].at, 0x1_4000_1000);
        assert_eq!(found[0].function, Some((0x1_4000_1000, 0x1_4000_1000 + code.len() as u64)));
    }

    #[test]
    fn without_a_table_entry_the_instruction_is_found_by_backing_up() {
        // nop; nop; cmp eax, 'JSAV' (3D imm32)
        let mut code = vec![0x90, 0x90, 0x3D];
        code.extend(MAGIC.to_le_bytes());
        let found = find(&code, 0x2000, 0, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].at, found[0].use_, found[0].function), (0x2002, Use::Read, None));
    }

    #[test]
    fn the_bytes_in_data_are_not_taken_for_an_instruction() {
        let mut code = vec![0xC3, 0xCC, 0xCC];
        code.extend(MAGIC.to_le_bytes());
        code.extend([0xCC; 8]);
        let funcs = [(0x1000, 0x1001)];
        assert!(find(&code, 0x1000, 0, &funcs).is_empty());
    }

    #[test]
    fn a_chained_part_takes_its_parents_begin() {
        // Image: unwind info for the part at 0x100 chains to the parent (0x40..0x80, unwind 0x200).
        let mut image = vec![0u8; 0x300];
        image[0x100] = 1 | (0x4 << 3); // version 1, UNW_FLAG_CHAININFO
        image[0x102] = 0; // no codes
        image[0x104..0x108].copy_from_slice(&0x40u32.to_le_bytes());
        image[0x108..0x10C].copy_from_slice(&0x80u32.to_le_bytes());
        image[0x10C..0x110].copy_from_slice(&0x200u32.to_le_bytes());
        image[0x200] = 1;
        let mut pdata = Vec::new();
        for (b, e, u) in [(0x40u32, 0x80u32, 0x200u32), (0x90, 0xA0, 0x100)] {
            pdata.extend(b.to_le_bytes());
            pdata.extend(e.to_le_bytes());
            pdata.extend(u.to_le_bytes());
        }
        assert_eq!(functions(&pdata, &image), [(0x40, 0x80), (0x40, 0xA0)]);
        assert_eq!(containing(&functions(&pdata, &image), 0x95), Some((0x40, 0xA0)));
    }
}
