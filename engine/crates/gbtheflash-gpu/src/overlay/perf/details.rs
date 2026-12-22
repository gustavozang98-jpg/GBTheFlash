//! All available CPU and GPU timings, alongside the standard F9 panel.
//! Rows are prepared on the panel worker. No GPU waits are made here.

use super::super::{Band, Row, Span, Tone};

const BASE: u16 = 30;
const WIDTH: u16 = 34;
const GAP: u16 = 2;
const TARGET_ROWS: usize = 40;

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn line(text: impl Into<String>, tone: Tone) -> Row {
    Row { band: Band::Plain, spans: vec![span(0, text, tone)] }
}

/// Wrap without discarding characters, including long shader identifiers.
fn wrapped(text: &str, width: usize) -> Vec<String> {
    assert!(width > 0);
    let mut chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    while chars.len() > width {
        let cut = chars[..=width].iter().rposition(|c| c.is_whitespace()).filter(|&i| i > 0).unwrap_or(width);
        out.push(chars[..cut].iter().collect());
        let skip = usize::from(chars[cut].is_whitespace());
        chars.drain(..cut + skip);
    }
    if !chars.is_empty() {
        out.push(chars.iter().collect());
    }
    out
}

fn value(ms: Option<f64>) -> (String, Tone) {
    match ms.filter(|v| v.is_finite() && *v >= 0.0) {
        Some(v) if v >= 100000.0 => (">99999 ms".into(), Tone::Fixed),
        Some(v) if v >= 10.0 => (format!("{v:.1} ms"), Tone::Fixed),
        Some(v) if v < 1.0 => (format!("{v:.2} ms"), Tone::Value),
        Some(v) => (format!("{v:.1} ms"), Tone::Value),
        None => ("n/d".into(), Tone::Dim),
    }
}

fn timed(rows: &mut Vec<Row>, label: &str, ms: Option<f64>) {
    let (value, tone) = value(ms);
    field(rows, label, value, tone);
    if let Some(ms) = ms.filter(|v| v.is_finite() && *v >= 0.0) {
        // A common 50 ms scale makes the rows comparable at the 20 fps target.
        let fraction = ((ms / 50.0).clamp(0.0, 1.0) * f64::from(u16::MAX)).round() as u16;
        let colour = if ms >= 10.0 { [0xed, 0x32, 0x35] } else { [0xb7, 0x4c, 0x57] };
        if let Some(row) = rows.last_mut() {
            row.band = Band::Gauges(vec![(0, WIDTH, fraction, colour)]);
        }
    }
}

fn field(rows: &mut Vec<Row>, label: &str, value: String, tone: Tone) {
    let column = WIDTH - value.chars().count() as u16;
    if label.chars().count() >= usize::from(column) {
        rows.extend(wrapped(label, usize::from(WIDTH)).into_iter().map(|s| line(s, Tone::Dim)));
        rows.push(Row { band: Band::Plain, spans: vec![span(0, "  tempo", Tone::Dim), span(column, value, tone)] });
    } else {
        rows.push(Row { band: Band::Plain, spans: vec![span(0, label, Tone::Dim), span(column, value, tone)] });
    }
}

fn note(rows: &mut Vec<Row>, text: &str) {
    rows.extend(wrapped(text, usize::from(WIDTH)).into_iter().map(|s| line(s, Tone::Dim)));
}

fn details(
    cpu: [Option<f64>; 11],
    phases: [Option<f64>; 5],
    gpu: [Option<f64>; 2],
    sampled: [(Option<f64>, u64); 2],
    passes: [Option<f64>; 3],
    pass_seen: [bool; 3],
    warp: Option<f64>,
    warp_state: &'static str,
    kinds: &[(String, f64)],
    profiling: bool,
) -> Vec<Row> {
    let mut rows = vec![line("TEMPOS CPU", Tone::Heading)];
    note(&mut rows, "Barras de tempo: escala de 0 a 50 ms. Valores maiores saturam.");
    for (label, index) in [
        ("Preparação", 0), ("Espera GPU (soma)", 1), ("Cópias preparo", 2),
        ("Cópia de volta", 3), ("Limite em voo", 4), ("Sincr. / apresentação", 5),
        ("Valor de memória", 6), ("Memória alterada", 7), ("Leitura do jogo", 8),
        ("Trabalho opaco", 9), ("Fence", 10),
    ] {
        timed(&mut rows, label, cpu[index]);
    }
    note(&mut rows, "Espera GPU inclui limite em voo. Tempos de CPU podem se sobrepor.");
    rows.push(line("ETAPAS DO ENVIO (CPU)", Tone::Heading));
    for (label, ms) in [
        ("Antes da preparação", phases[0]),
        ("Preparação inicial", phases[1]),
        ("Verificação de memória", phases[2]),
        ("Listas e preâmbulos", phases[3]),
        ("Cópias e envio prévio", phases[4]),
    ] {
        timed(&mut rows, label, ms);
    }
    note(&mut rows, "Médias por quadro. Etapas incluem esperas internas.");
    rows.push(line("TEMPOS GPU", Tone::Heading));
    if gpu.iter().any(Option::is_some) {
        for (label, ms) in [("Fila gráfica (soma/quadro)", gpu[0]), ("Fila compute (soma/quadro)", gpu[1])] {
            if ms.is_some() {
                timed(&mut rows, label, ms);
            } else {
                field(&mut rows, label, "sem registro".into(), Tone::Dim);
            }
        }
    } else {
        for (label, ms) in [("Fila gráfica (lista média)", sampled[0].0), ("Fila compute (lista média)", sampled[1].0)] {
            if ms.is_some() {
                timed(&mut rows, label, ms);
            } else {
                field(&mut rows, label, "sem amostra".into(), Tone::Dim);
            }
        }
        note(&mut rows, &format!("Amostras gráfica {} / compute {}", sampled[0].1, sampled[1].1));
        note(&mut rows, "Média de listas amostradas na última janela de 1 s.");
        note(&mut rows, "O total GPU do quadro ainda não foi medido.");
        if sampled.iter().all(|(ms, _)| ms.is_none()) {
            note(&mut rows, "Sem amostras concluídas de GPU nesta janela.");
        }
    }
    if warp.is_some() {
        timed(&mut rows, "Frame Warp GPU", warp);
    } else {
        field(&mut rows, "Frame Warp GPU", warp_state.into(), Tone::Dim);
    }
    for (i, (label, ms)) in [
        ("RR guias (amostra)", passes[0]),
        ("RR avaliação (amostra)", passes[1]),
        ("RT builds (lote amostrado)", passes[2]),
    ].into_iter().enumerate() {
        if ms.is_some() {
            timed(&mut rows, label, ms);
        } else {
            let status = if pass_seen[i] { "aguardando amostra" } else { "sem execução recente" };
            field(&mut rows, label, status.into(), Tone::Dim);
        }
    }
    note(&mut rows, "Amostras esparsas de trechos GPU, sem total por quadro.");
    note(&mut rows, "Filas e trechos podem se sobrepor.");
    if !kinds.is_empty() {
        rows.push(line("TRECHOS GPU (ms/quadro)", Tone::Heading));
        for (name, ms) in kinds {
            timed(&mut rows, name, Some(*ms));
        }
        note(&mut rows, "Relatório detalhado: até 40 trechos.");
    } else if profiling {
        note(&mut rows, "Trechos GPU aguardam o relatório detalhado.");
    } else {
        note(&mut rows, "Trechos por passe exigem GBTHEFLASH_CARD_TIMES=1 e aumentam o custo.");
    }
    note(&mut rows, "F9 alterna simples, normal, completo e oculto.");
    rows
}

/// Place timing columns beside the existing hardware and memory rows. The
/// graph and meters remain in the original left column.
fn place(rows: &mut Vec<Row>, details: Vec<Row>) -> u16 {
    let columns = details.len().div_ceil(TARGET_ROWS).clamp(1, 2);
    let height = details.len().div_ceil(columns).max(1);
    let mut slots: Vec<usize> = rows.iter().enumerate()
        .filter_map(|(i, r)| matches!(r.band, Band::Plain | Band::Gauges(_)).then_some(i)).collect();
    while slots.len() < height {
        slots.push(rows.len());
        rows.push(Row { band: Band::Plain, spans: Vec::new() });
    }
    for (i, detail) in details.into_iter().enumerate() {
        let col = i / height;
        let row = i % height;
        let offset = BASE + GAP + col as u16 * (WIDTH + GAP);
        let dest = &mut rows[slots[row]];
        if let Band::Gauges(gauges) = detail.band {
            if !matches!(dest.band, Band::Gauges(_)) {
                dest.band = Band::Gauges(Vec::new());
            }
            if let Band::Gauges(existing) = &mut dest.band {
                existing.extend(gauges.into_iter().map(|(start, width, fraction, colour)| (start + offset, width, fraction, colour)));
            }
        }
        for mut s in detail.spans {
            s.column += offset;
            dest.spans.push(s);
        }
    }
    BASE + GAP + columns as u16 * (WIDTH + GAP) - GAP
}

pub(super) fn append(rows: &mut Vec<Row>, cpu: [Option<f64>; 11]) -> u16 {
    let warp_stats = crate::framewarp::overlay_stats();
    let warp = warp_stats.and_then(|s| (s.gpu_us > 0).then_some(s.gpu_us as f64 / 1000.0));
    let warp_state = match warp_stats.map(|s| s.state) {
        None => "desligado",
        Some(crate::framewarp::WarpState::Active) => "aguardando amostra",
        Some(_) => "em espera",
    };
    let gpu = crate::cardzones::overlay_times();
    let sampled = crate::cardzones::overlay_sample_times();
    let kinds = crate::cardzones::overlay_kinds();
    place(rows, details(cpu, crate::host::overlay_phases(), gpu, sampled,
        crate::cardzones::overlay_pass_times(), crate::cardzones::overlay_pass_seen(),
        warp, warp_state, &kinds, crate::cardzones::times()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_distinguish_missing_zero_and_invalid() {
        assert_eq!(value(None).0, "n/d");
        assert_eq!(value(Some(0.0)).0, "0.00 ms");
        assert_eq!(value(Some(f64::NAN)).0, "n/d");
        assert_eq!(value(Some(-1.0)).0, "n/d");
    }

    #[test]
    fn all_cpu_and_gpu_rows_fit_without_pages() {
        let kinds: Vec<_> = (0..40).map(|i| (format!("shader muito longo {i} abcdefghijklmnopqrstuvwxyz"), 3.5)).collect();
        let d = details([Some(12.3); 11], [Some(2.0); 5], [Some(5.0), None], [(None, 0); 2], [None; 3], [false; 3], Some(2.0), "desligado", &kinds, true);
        let mut rows = vec![line("FPS", Tone::Value), Row { band: Band::Rule, spans: vec![] }];
        let width = place(&mut rows, d);
        let text: Vec<_> = rows.iter().flat_map(|r| r.spans.iter().map(|s| s.text.as_str())).collect();
        for label in ["TEMPOS CPU", "Preparação", "Fence", "TEMPOS GPU", "ETAPAS DO ENVIO (CPU)", "Cópias e envio prévio", "Frame Warp GPU", "TRECHOS GPU (ms/quadro)"] {
            assert!(text.contains(&label), "{label}");
        }
        for row in &rows {
            for s in &row.spans {
                assert!(usize::from(s.column) + s.text.chars().count() <= usize::from(width));
            }
        }
    }

    #[test]
    fn long_names_are_wrapped_without_loss() {
        let name = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let lines = wrapped(name, 12);
        assert_eq!(lines.concat(), name);
        assert!(lines.iter().all(|s| s.chars().count() <= 12));
    }

    #[test]
    fn gpu_sample_counts_and_unavailable_values_are_visible() {
        let rows = details([None; 11], [None; 5], [None; 2], [(Some(4.0), 12), (None, 0)], [None; 3], [true, false, false], None, "desligado", &[], false);
        let text: Vec<_> = rows.iter().flat_map(|r| r.spans.iter().map(|s| s.text.as_str())).collect();
        assert!(text.contains(&"4.0 ms"));
        assert!(text.contains(&"sem amostra"));
        assert!(text.contains(&"aguardando amostra"));
        assert!(text.contains(&"sem execução recente"));
        assert!(text.contains(&"desligado"));
        assert!(text.iter().any(|s| s.contains("gráfica 12")));
    }
}

