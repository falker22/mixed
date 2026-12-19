//! "Analyze my last game": the build's own log (`play.log`) read back as a short report (frame
//! rate by how busy the scene was, hitches, the card's memory, the PC's), and every log of that
//! game put together in one file on the Desktop, to send as it is.

use std::path::{Path, PathBuf};

/// What one game's log says, in figures.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Minutes between the log's first and last line.
    pub minutes: f32,
    /// Frame rate samples in play (a scene drawn: at least 100 draws a frame).
    pub samples: usize,
    pub fps_mean: f32,
    pub fps_low: f32,
    /// Median frame rate of the samples (the honest centre; the mean is pulled by menus).
    pub fps_median: f32,
    /// The 1% worst sample: the floor a player feels, by the samples' own method.
    pub fps_p1: f32,
    /// Mean frame rate by draws a frame: under 3000, 3000 to 6999, 7000 and more (none: no sample).
    pub by_draws: [Option<f32>; 3],
    /// The worst time spent preparing a frame (the processor's part), ms.
    pub prepare_max: f32,
    pub hitches: usize,
    pub hitches_100: usize,
    pub hitch_worst: u32,
    /// The card's own memory in use at most, and the smallest budget Windows gave, MB.
    pub vram_peak: u32,
    pub budget_min: u32,
    /// The game's process in the PC's memory at most, MB.
    pub ram_peak: u32,
    pub game_events: usize,
}

fn clock(line: &str) -> Option<f32> {
    // 2026-12-15T19:52:57.433675Z
    let t = line.get(11..19)?;
    let mut it = t.split(':').map(|v| v.parse::<f32>().ok());
    Some(it.next()?? * 60.0 + it.next()?? + it.next()?? / 60.0)
}

fn number_before(text: &str, unit: &str) -> Option<f32> {
    let i = text.find(unit)?;
    text[..i].trim_end().rsplit([' ', '(']).next()?.parse().ok()
}

fn number_after(text: &str, key: &str) -> Option<u32> {
    let i = text.find(key)? + key.len();
    text[i..].trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// The log's text without colour codes.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The `q` quantile of sorted samples (nearest rank, clamped).
fn percentile(sorted: &[f32], q: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() as f32 * q) as usize).min(sorted.len() - 1);
    sorted[i]
}

pub fn analyze(text: &str) -> Report {
    let mut r = Report::default();
    let (mut first, mut last) = (None, None);
    let mut fps = Vec::new();
    let mut buckets: [Vec<f32>; 3] = Default::default();
    for line in text.lines() {
        if let Some(t) = clock(line) {
            first.get_or_insert(t);
            last = Some(t);
        }
        if line.contains(" fps, ") && line.contains("draws/frame") {
            let (Some(f), Some(d)) = (number_before(line, " fps,"), number_before(line, " draws/frame")) else { continue };
            if d < 100.0 {
                continue;
            }
            fps.push(f);
            buckets[if d < 3000.0 { 0 } else if d < 7000.0 { 1 } else { 2 }].push(f);
            if let Some(p) = number_before(line, " ms preparing") {
                r.prepare_max = r.prepare_max.max(p);
            }
        } else if line.contains("hitch: a frame of ") {
            r.hitches += 1;
            if let Some(ms) = number_after(line, "hitch: a frame of ") {
                if ms >= 100 {
                    r.hitches_100 += 1;
                }
                r.hitch_worst = r.hitch_worst.max(ms);
            }
        } else if line.contains("the card's own in use ") {
            if let Some(v) = number_after(line, "the card's own in use ") {
                r.vram_peak = r.vram_peak.max(v);
            }
            if let Some(b) = number_after(line, "of a budget of ") {
                r.budget_min = if r.budget_min == 0 { b } else { r.budget_min.min(b) };
            }
        } else if line.contains("memory: process ") {
            if let Some(m) = number_after(line, "memory: process ") {
                r.ram_peak = r.ram_peak.max(m);
            }
        } else if line.contains("game event name=") {
            r.game_events += 1;
        }
    }
    if let (Some(a), Some(b)) = (first, last) {
        // Past midnight (UTC), the clock starts over.
        r.minutes = if b >= a { b - a } else { b + 24.0 * 60.0 - a };
    }
    let mean = |v: &[f32]| (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32);
    r.samples = fps.len();
    r.fps_mean = mean(&fps).unwrap_or(0.0);
    if !fps.is_empty() {
        let mut s = fps.clone();
        s.sort_by(f32::total_cmp);
        r.fps_low = s[(s.len() as f32 * 0.05) as usize];
        r.fps_median = percentile(&s, 0.50);
        r.fps_p1 = percentile(&s, 0.01);
    }
    r.by_draws = [mean(&buckets[0]), mean(&buckets[1]), mean(&buckets[2])];
    r
}

/// The report as lines to read, in Portuguese or English.
pub fn summary(r: &Report, english: bool) -> Vec<String> {
    let t = |pt: &str, en: &str| if english { en.to_owned() } else { pt.to_owned() };
    let fps = |v: Option<f32>| v.map_or("—".to_owned(), |f| format!("{f:.1}"));
    let mut out = vec![
        format!("{} {:.0} min", t("Duração:", "Length:"), r.minutes),
        format!(
            "{} {:.1} · {} {:.1} · {} {:.1} · {} {:.1} ({} {})",
            t("FPS mediana:", "Median FPS:"),
            r.fps_median,
            t("1% pior:", "1% worst:"),
            r.fps_p1,
            t("médio:", "mean:"),
            r.fps_mean,
            t("pior 5%:", "worst 5%:"),
            r.fps_low,
            r.samples,
            t("medições", "samples")
        ),
        format!(
            "{} {} · {} {} · {} {}",
            t("Cenas leves (<3000 draws):", "Light scenes (<3000 draws):"),
            fps(r.by_draws[0]),
            t("médias:", "medium:"),
            fps(r.by_draws[1]),
            t("cheias (7000+):", "busy (7000+):"),
            fps(r.by_draws[2])
        ),
        format!(
            "{} {} · {} {} · {} {} ms",
            t("Engasgos:", "Hitches:"),
            r.hitches,
            t("acima de 100 ms:", "over 100 ms:"),
            r.hitches_100,
            t("o pior:", "worst:"),
            r.hitch_worst
        ),
        format!("{} {:.1} ms", t("Processador, pior tempo preparando um quadro:", "Processor, worst frame preparation:"), r.prepare_max),
        format!("VRAM: {} {:.1} GB {} {:.1} GB", t("pico", "peak"), r.vram_peak as f32 / 1024.0, t("de um orçamento de", "of a budget of"), r.budget_min as f32 / 1024.0),
        format!("RAM {} {:.1} GB", t("do jogo, pico:", "of the game, peak:"), r.ram_peak as f32 / 1024.0),
    ];
    if r.minutes > 0.0 && r.hitches > 0 {
        out.push(format!("{} {:.1}", t("Engasgos por minuto:", "Hitches a minute:"), r.hitches as f32 / r.minutes));
    }
    out
}

/// One measured session kept for comparison: appended to `logs/session-history.csv`
/// (stamp, config key, minutes, samples, median, 1% worst, mean). The config key is a
/// hash of the launcher choices, so sessions are only compared like for like. The same
/// session recorded twice (same samples and median as the last line) is kept once.
/// Idea credited to Launcher do Rafa (MIT, RParagon); reimplemented.
pub fn record_session(logs: &Path, r: &Report, config_key: &str, stamp: &str) -> std::io::Result<bool> {
    if r.samples == 0 {
        return Ok(false);
    }
    let path = logs.join("session-history.csv");
    let line = format!("{stamp},{config_key},{:.1},{},{:.1},{:.1},{:.1}", r.minutes, r.samples, r.fps_median, r.fps_p1, r.fps_mean);
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    fn tail(s: &str) -> Vec<&str> { s.rsplit(',').take(4).collect() }
    if before.lines().last().is_some_and(|last| tail(last) == tail(&line)) {
        return Ok(false);
    }
    std::fs::create_dir_all(logs)?;
    let mut all = before;
    if all.is_empty() {
        all.push_str("stamp,config,minutes,samples,median_fps,p1_fps,mean_fps\n");
    }
    all.push_str(&line);
    all.push('\n');
    std::fs::write(&path, all)?;
    Ok(true)
}

/// A short key for a configuration text (FNV-1a, hex): same choices, same key.
pub fn config_key(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn desktop() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    [home.join("Desktop"), home.join("OneDrive").join("Desktop"), home.join("Área de Trabalho")].into_iter().find(|p| p.is_dir())
}

/// Every log of the last game in one text file: the report first, then `play-out.log`
/// (what the build found at its start) and `play.log`, colour codes taken out. Written to the
/// Desktop (or beside `play.log`); its path.
pub fn bundle(play_log: &Path, english: bool) -> std::io::Result<PathBuf> {
    let text = plain(&std::fs::read_to_string(play_log)?);
    let dir = play_log.parent().unwrap_or(Path::new("."));
    let out_log = std::fs::read_to_string(dir.join("play-out.log")).map(|t| plain(&t)).unwrap_or_default();
    let r = analyze(&text);
    let mut all = String::new();
    all.push_str("=== Mixed: relatório do último jogo ===\r\n");
    for l in summary(&r, english) {
        all.push_str(&l);
        all.push_str("\r\n");
    }
    all.push_str("\r\n=== play-out.log ===\r\n");
    all.push_str(&out_log);
    all.push_str("\r\n=== play.log ===\r\n");
    all.push_str(&text);
    let name = format!("Mixed-relatorio-{}.txt", crate::paths::stamp_now());
    let target = desktop().unwrap_or_else(|| dir.to_path_buf()).join(name);
    std::fs::write(&target, all)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_figures_of_a_log() {
        let log = "2026-12-15T19:52:55.237907Z  WARN clancy_gpu::hitch: hitch: a frame of 169 ms where the 30 before ran at 16.6 ms (median); frame 123
2026-12-15T19:53:57.433675Z  INFO clancy_gpu::host: 30.0 fps, 33.3 ms/frame (1.5 ms preparing: copies 0.1 ms 0.3 MB; 0.0 ms on the GPU), 7550 draws/frame; dropped
2026-12-15T19:54:57.433675Z  INFO clancy_gpu::host: 50.0 fps, 20.0 ms/frame (2.5 ms preparing: copies 0.1 ms 0.3 MB), 1200 draws/frame; dropped
2026-12-15T19:54:58.433675Z  INFO clancy_gpu::host: 49.1 fps, 20.4 ms/frame (0.1 ms preparing), 1 draws/frame; dropped
2026-12-15T19:55:02.517038Z  INFO clancy_gpu::host:   card memory, the system's count: the card's own in use 10297 MB of a budget of 12518 MB, the PC's
2026-12-15T19:55:02.517038Z  INFO clancy_gpu::shadow: memory: process 8429 MB private and resident
2026-12-15T19:57:55.237907Z  WARN clancy_gpu::hitch: hitch: a frame of 66 ms where";
        let r = analyze(log);
        assert_eq!(r.samples, 2);
        assert_eq!(r.fps_mean, 40.0);
        assert_eq!((r.fps_median, r.fps_p1), (50.0, 30.0));
        assert_eq!(percentile(&[10.0, 20.0, 30.0, 40.0], 0.01), 10.0);
        assert_ne!(config_key("a=1"), config_key("a=2"));
        assert_eq!(r.by_draws, [Some(50.0), None, Some(30.0)]);
        assert_eq!((r.hitches, r.hitches_100, r.hitch_worst), (2, 1, 169));
        assert_eq!((r.vram_peak, r.budget_min, r.ram_peak), (10297, 12518, 8429));
        assert_eq!(r.prepare_max, 2.5);
        assert!((r.minutes - 5.0).abs() < 0.01);
        assert_eq!(plain("\u{1b}[2mx\u{1b}[0m y"), "x y");
    }
}
