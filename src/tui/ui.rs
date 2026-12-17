//! Drawing: reads the state, writes one frame. Only the rows on the screen are formatted.
//!
//! Text from the log and the file name goes through `gorunur` before anything else, so that it
//! cannot control the terminal; widths are those of the terminal's cells, not characters.
//! Colors only repeat what the text already says: the selected row has a `>`, levels are words.

use std::rc::Rc;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::state::{App, Mode, Scroll};
use crate::izle::aralik_yaz;
use crate::kayit::Seviye;
use crate::lang;
use crate::rapor::{KalipSatiri, Siralama, degerler_metni, gorunur, zaman_goster};

/// From this width on the details are beside the list.
const WIDE: u16 = 110;
/// From this size on the details are below the list; on a smaller screen only the list is shown
/// and Enter opens the details on the whole screen.
const STACKED_WIDTH: u16 = 60;
const STACKED_HEIGHT: u16 = 20;
/// Height of the details below the list, with their title.
const STACKED_DETAIL: u16 = 9;
/// The pattern column gives up the time column rather than getting narrower than this.
const MIN_PATTERN: usize = 20;

const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);
const DIM: Style = Style::new().add_modifier(Modifier::DIM);
const SELECTED: Style = Style::new().add_modifier(Modifier::REVERSED);

pub fn draw(frame: &mut Frame, app: &mut App) {
    let mut area = frame.area();
    if area.is_empty() {
        return;
    }
    // The smaller the screen, the less is drawn around the list
    let rules = area.height >= 12;
    if area.height >= 5 {
        title(frame, cut_top(&mut area, 1), app);
    }
    if area.height >= 6 {
        counts(frame, cut_top(&mut area, 1), app);
    }
    if area.height >= 3 || app.mode == Mode::Search {
        footer(frame, cut_bottom(&mut area, 1), app);
    }
    if rules {
        if let Some(warning) = app.live.as_ref().and_then(|live| live.warning.as_ref()) {
            let text = shorten(&gorunur(warning), usize::from(area.width).saturating_sub(2));
            let line = Line::styled(format!(" {text}"), BOLD);
            frame.render_widget(Paragraph::new(line), cut_bottom(&mut area, 1));
        }
        rule(frame, cut_bottom(&mut area, 1), "", false);
    }

    let wide = frame.area().width >= WIDE;
    // A panel on the whole screen starts with a line of its own
    let panel = matches!(app.mode, Mode::Help { .. }) || (app.mode == Mode::Detail && !wide);
    if rules && !panel {
        rule(frame, cut_top(&mut area, 1), "", false);
    }
    match app.mode {
        Mode::Help { from_detail } => help(frame, area, app, from_detail),
        Mode::Detail if !wide => detail(frame, area, app),
        _ if wide => {
            let list_width = area.width * 3 / 5;
            let list_area = Rect {
                width: list_width,
                ..area
            };
            list(frame, list_area, app);
            let border = Rect {
                x: area.x + list_width,
                width: 1,
                ..area
            };
            let bar = vec![Line::styled("│", DIM); usize::from(border.height)];
            frame.render_widget(Paragraph::new(bar), border);
            let detail_area = Rect {
                x: border.x + 1,
                width: area.width - list_width - 1,
                ..area
            };
            detail(frame, detail_area, app);
        }
        _ if frame.area().width >= STACKED_WIDTH && frame.area().height >= STACKED_HEIGHT => {
            let below = cut_bottom(&mut area, STACKED_DETAIL);
            list(frame, area, app);
            detail(frame, below, app);
        }
        _ => list(frame, area, app),
    }
}

/// Takes `height` rows from the top of the area.
fn cut_top(area: &mut Rect, height: u16) -> Rect {
    let height = height.min(area.height);
    let cut = Rect { height, ..*area };
    area.y += height;
    area.height -= height;
    cut
}

/// Takes `height` rows from the bottom of the area.
fn cut_bottom(area: &mut Rect, height: u16) -> Rect {
    let height = height.min(area.height);
    area.height -= height;
    Rect {
        y: area.y + area.height,
        height,
        ..*area
    }
}

/// The program, the file and the order.
fn title(frame: &mut Frame, area: Rect, app: &App) {
    let width = usize::from(area.width);
    let sort = format!(
        "{}: {} ",
        lang::pick("Sıralama", "Sort"),
        match app.sort {
            // The option's name has no Turkish letters; a word on the screen does
            Siralama::Onem => lang::pick("önem", "severity"),
            other => other.gosterilen_ad(),
        }
    );
    // Does the report follow the file? On a narrow screen a static one leaves this out; a
    // watched one leaves the order out instead, a paused screen must not look like a live one
    let alternatives = match &app.live {
        None => vec![
            format!("{}  {sort}", lang::pick("SABİT", "STATIC")),
            sort.clone(),
        ],
        Some(live) => {
            let name = if live.paused {
                lang::pick("DURAKLATILDI", "PAUSED")
            } else {
                lang::pick("CANLI", "LIVE")
            };
            let more = match app.waiting() {
                _ if !live.paused => format!("{name} {}", aralik_yaz(live.interval)),
                0 => name.to_owned(),
                count => format!("{name} +{count}"),
            };
            vec![
                format!("{more}  {sort}"),
                format!("{name}  {sort}"),
                format!("{more} "),
                format!("{name} "),
            ]
        }
    };
    let name = " VEYLOG  ";
    let fits = |right: &&String, file| cells(name) + file + cells(right) <= width;
    let right = alternatives
        .iter()
        .find(|right| fits(right, 14))
        // The file gives way to the state of a watched log, not to the order of a static one
        .or_else(|| {
            let state = app.live.as_ref().and(alternatives.last());
            state.filter(|state| fits(state, 0))
        })
        .cloned()
        .unwrap_or_default();
    let room = width.saturating_sub(cells(name) + cells(&right) + 2);
    let file = shorten_start(&gorunur(&app.summary.dosya), room);
    let gap = width.saturating_sub(cells(name) + cells(&file) + cells(&right));
    let line = Line::from(vec![
        Span::styled(name, BOLD),
        Span::raw(file),
        Span::raw(" ".repeat(gap)),
        Span::raw(right),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

/// Three different counts, each with its name: the records of the file, the records the filter
/// let into the report and the groups the search left visible.
fn counts(frame: &mut Frame, area: Rect, app: &App) {
    let summary = &app.summary;
    let records = |count| lang::counted(count, "kayıt", "record", "records");
    let mut parts = vec![(
        4,
        format!(
            "{} {}",
            lang::pick("Dosya:", "File:"),
            records(summary.kayit_sayisi)
        ),
    )];
    if let Some(filter) = &summary.filtre {
        let text = if area.width >= WIDE {
            filter.aciklama()
        } else {
            records(summary.seviyeler.iter().map(|&(_, count)| count).sum())
        };
        parts.push((3, format!("{} {text}", lang::pick("Filtre:", "Filter:"))));
    }
    let total = summary.analiz.satirlar.len();
    parts.push((
        0,
        format!(
            "{} {} / {}",
            lang::pick("Görünen:", "Shown:"),
            app.visible.len(),
            lang::counted(total, "grup", "group", "groups")
        ),
    ));
    if let Some(limit) = summary.ayarlar.ilk {
        parts.push((2, format!("{} {limit}", lang::option_name("--ilk"))));
    }
    if app.live.as_ref().is_some_and(|live| live.rotated) {
        parts.push((5, lang::pick("döndürüldü", "rotated").to_owned()));
    }
    if !app.query.is_empty() {
        let query = gorunur(&app.query);
        parts.push((1, format!("{} {query}", lang::pick("Arama:", "Search:"))));
    }
    let line = format!(" {}", fit(parts, usize::from(area.width).saturating_sub(1)));
    frame.render_widget(Paragraph::new(line), area);
}

/// The keys of the current mode; while searching, the text being typed.
fn footer(frame: &mut Frame, area: Rect, app: &App) {
    let width = usize::from(area.width);
    let hint = |priority, key: &str, tr: &str, en: &str| {
        (priority, format!("{key} {}", lang::pick(tr, en)))
    };
    let quit = hint(0, "q", "Çık", "Quit");
    let scroll = hint(3, "↑↓", "Kaydır", "Scroll");
    let back = hint(1, "Esc", "Geri", "Back");
    let help = hint(2, "?", "Yardım", "Help");
    let space = lang::pick("Boşluk", "Space");
    let pause = app.live.as_ref().map(|live| {
        if live.paused {
            hint(0, space, "Devam", "Resume")
        } else {
            hint(4, space, "Duraklat", "Pause")
        }
    });
    let parts = match app.mode {
        Mode::Search => {
            // The end of the text is where the user types: the beginning is cut
            let typed = shorten_start(&gorunur(&app.query), width.saturating_sub(2));
            let cursor = 1 + cells(&typed);
            let hints = fit(
                vec![
                    hint(0, "Enter", "Uygula", "Apply"),
                    hint(1, "Esc", "Vazgeç", "Cancel"),
                ],
                usize::MAX,
            );
            let mut line = format!("/{typed}");
            if cursor + 3 + cells(&hints) <= width {
                line += &" ".repeat(width - cursor - cells(&hints));
                line += &hints;
            }
            frame.render_widget(Paragraph::new(line), area);
            let column = cursor.min(width.saturating_sub(1));
            frame.set_cursor_position((area.x + column as u16, area.y));
            return;
        }
        Mode::List => {
            let mut parts = vec![
                hint(4, "↑↓", "Seç", "Select"),
                hint(2, "Enter", "Ayrıntı", "Details"),
                hint(3, "/", "Ara", "Search"),
                hint(5, "s", "Sırala", "Sort"),
            ];
            if !app.query.is_empty() {
                parts.push(hint(6, "Esc", "Aramayı temizle", "Clear search"));
            }
            parts.extend(pause);
            parts.extend([hint(1, "?", "Yardım", "Help"), quit]);
            parts
        }
        Mode::Detail => {
            let sample = if app.sample_shown {
                hint(4, "o", "Örneği gizle", "Hide sample")
            } else {
                hint(4, "o", "Örneği göster", "Show sample")
            };
            let mut parts = vec![scroll, sample];
            parts.extend(pause);
            parts.extend([back, help, quit]);
            parts
        }
        Mode::Help { .. } => vec![scroll, back, quit],
    };
    let line = format!(" {}", fit(parts, width.saturating_sub(1)));
    frame.render_widget(Paragraph::new(line), area);
}

fn list(frame: &mut Frame, mut area: Rect, app: &mut App) {
    if app.visible.is_empty() {
        message(frame, area, &empty_text(app));
        return;
    }
    let summary = Rc::clone(&app.summary);
    let rows = &summary.analiz.satirlar;
    let width = usize::from(area.width);
    // As wide as the largest count of the report: the columns do not move while scrolling
    let largest = rows.iter().map(|row| row.adet).max().unwrap_or(0);
    let count_title = lang::pick("Adet", "Count");
    let count = largest.to_string().len().max(cells(count_title));
    let level = Seviye::HEPSI
        .iter()
        .map(|level| level.ad().len())
        .max()
        .unwrap_or(0);
    let display = summary.zaman_gosterimi();
    let fixed = 2 + count + 2 + level + 2;
    let time = (fixed + display.genislik() + 2 + MIN_PATTERN <= width).then(|| display.genislik());

    if area.height >= 3 {
        let mut header = format!(
            "  {count_title:>count$}  {:<level$}  ",
            lang::pick("Seviye", "Level")
        );
        if let Some(time) = time {
            header += &format!("{:<time$}  ", lang::pick("Son", "Last"));
        }
        header += lang::pick("Kalıp", "Pattern");
        frame.render_widget(
            Paragraph::new(Line::styled(header, DIM)),
            cut_top(&mut area, 1),
        );
    }
    let height = usize::from(area.height);
    app.fit_list(height);
    let lines: Vec<Line> = app
        .visible
        .iter()
        .skip(app.list_top)
        .take(height)
        .map(|&index| {
            let row = &rows[index];
            let selected = Some(index) == app.selected;
            let mut spans = vec![
                Span::raw(format!(
                    "{} {:>count$}  ",
                    if selected { '>' } else { ' ' },
                    row.adet
                )),
                Span::styled(
                    format!("{:<level$}  ", row.seviye.ad()),
                    level_style(row.seviye),
                ),
            ];
            let mut used = fixed;
            if let Some(time) = time {
                spans.push(Span::raw(format!("{}  ", zaman_goster(row.son, display))));
                used += time + 2;
            }
            let room = width.saturating_sub(used);
            let pattern = shorten(&pattern_text(row), room);
            // The highlight covers the whole row
            let rest = room.saturating_sub(cells(&pattern));
            spans.push(Span::raw(pattern));
            spans.push(Span::raw(" ".repeat(rest)));
            let style = if selected { SELECTED } else { Style::new() };
            Line::from(spans).style(style)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// Why there is nothing to list. An empty file, a file in an unknown format, a filter nothing
/// passes and a search nothing matches need different things from the user.
fn empty_text(app: &App) -> String {
    let summary = &app.summary;
    if summary.satir_sayisi == 0 && app.live.is_some() {
        return lang::pick(
            "Henüz kayıt yok; dosya izleniyor.",
            "No records yet; the file is being watched.",
        )
        .to_owned();
    }
    if summary.satir_sayisi == 0 {
        return lang::pick("Dosya boş.", "The file is empty.").to_owned();
    }
    if summary.kayit_sayisi == 0 {
        let lines = lang::counted(summary.satir_sayisi, "satır", "line", "lines");
        return match lang::current() {
            lang::Lang::Tr => format!(
                "Tanınan kayıt yok: {lines} okundu, hiçbiri bir kayıt başlatmıyor. Log başka bir biçimdeyse --desen ya da --zaman-bicimi ile tanıtılabilir."
            ),
            lang::Lang::En => format!(
                "No records recognized: {lines} read, none of them starts a record. If the log has another format, describe it with --pattern or --time-format."
            ),
        };
    }
    if summary.analiz.satirlar.is_empty() {
        return lang::pick("Filtreye uyan kayıt yok.", "No records match the filter.").to_owned();
    }
    let query = gorunur(&app.query);
    match lang::current() {
        lang::Lang::Tr => format!("\"{query}\" için sonuç yok."),
        lang::Lang::En => format!("No results for \"{query}\"."),
    }
}

/// The details of the selected row with their title.
fn detail(frame: &mut Frame, mut area: Rect, app: &mut App) {
    let focused = app.mode == Mode::Detail;
    if area.height >= 2 {
        let name = lang::pick("Ayrıntı", "Details");
        rule(frame, cut_top(&mut area, 1), name, focused);
    }
    let Some(row) = app.selected_row() else {
        return;
    };
    let width = usize::from(area.width);
    let lines = detail_lines(app, row, width.saturating_sub(3));
    scrolled(frame, area, lines, &mut app.detail_scroll);
}

fn detail_lines(app: &App, row: &KalipSatiri, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let labels = [
        lang::pick("Kayıt", "Records"),
        lang::pick("Seviye", "Level"),
        lang::pick("İstisna", "Exception"),
        lang::pick("Dosya", "File"),
        lang::pick("Fonksiyon", "Function"),
        lang::pick("İlk", "First"),
        lang::pick("Son", "Last"),
        lang::pick("Kalıp", "Pattern"),
        lang::pick("Örnek", "Sample"),
        lang::pick("Değerler", "Values"),
    ];
    let [
        records,
        level,
        exception,
        file,
        function,
        first,
        last,
        pattern,
        sample,
        values,
    ] = labels;
    let column = labels.iter().map(|label| cells(label)).max().unwrap_or(0) + 2;
    let mut field = |label: &'static str, text: &str, style: Style| {
        // On a very narrow screen the label stands above its value
        let beside = width >= column + 12;
        let indent = if beside { column } else { 0 };
        if !beside {
            lines.push(Line::styled(label, DIM));
        }
        for (index, part) in wrap(text, width - indent).into_iter().enumerate() {
            let head = if beside && index == 0 { label } else { "" };
            let space = " ".repeat(indent - cells(head).min(indent));
            lines.push(Line::from(vec![
                Span::styled(head, DIM),
                Span::raw(space),
                Span::styled(part, style),
            ]));
        }
    };

    field(records, &row.adet.to_string(), BOLD);
    // Records with different levels can share a group: the highest one is shown
    let highest = if row.adet > 1 {
        lang::pick(" (gruptaki en yüksek)", " (highest in the group)")
    } else {
        ""
    };
    field(
        level,
        &format!("{}{highest}", row.seviye.ad()),
        level_style(row.seviye),
    );
    match &row.parmak_izi {
        Some(fingerprint) => {
            field(exception, &gorunur(&fingerprint.sinif()), BOLD);
            match fingerprint.konum() {
                Some((path, line)) => {
                    let line = line.map(|line| format!(":{line}")).unwrap_or_default();
                    field(file, &format!("{}{line}", gorunur(&path)), BOLD);
                }
                None => field(
                    file,
                    lang::pick(
                        "konum yok: uygulama kodunda bulunamadı",
                        "no location: not found in application code",
                    ),
                    DIM,
                ),
            }
            if let Some(name) = fingerprint.metot() {
                field(function, &gorunur(name), Style::new());
            }
        }
        None => field(
            exception,
            lang::pick(
                "yok; bu kayıtların konumu bilinmiyor",
                "none; the location of these records is unknown",
            ),
            DIM,
        ),
    }
    let zone = app
        .summary
        .saat_dilimi
        .as_ref()
        .map(|zone| format!(" {}", zone.dilim))
        .unwrap_or_default();
    field(first, &format!("{}{zone}", row.ilk), Style::new());
    field(last, &format!("{}{zone}", row.son), Style::new());
    field(pattern, &pattern_text(row), Style::new());

    if app.sample_shown {
        field(
            sample,
            lang::pick(
                "DİKKAT: aşağısı maskelenmemiş; kişisel ya da gizli veri içerebilir. Gizlemek için o.",
                "WARNING: not masked below; it may contain personal or secret data. Press o to hide.",
            ),
            BOLD,
        );
        field("", &gorunur(&row.ornek), Style::new());
        if !row.degiskenler.is_empty() {
            let text = degerler_metni(&row.degiskenler, |value| gorunur(value).into_owned());
            field(values, &text, Style::new());
        }
    } else {
        let text = if app.mode == Mode::Detail {
            lang::pick(
                "gizli; maskelenmemiş mesaj hassas veri içerebilir. Göstermek için o.",
                "hidden; the unmasked message may contain sensitive data. Press o to show.",
            )
        } else {
            lang::pick("gizli (Enter, sonra o)", "hidden (Enter, then o)")
        };
        field(sample, text, DIM);
    }
    lines
}

/// Keyboard help for the list or for the details.
fn help(frame: &mut Frame, mut area: Rect, app: &mut App, from_detail: bool) {
    let name = if from_detail {
        lang::pick("Klavye: ayrıntı", "Keyboard: details")
    } else {
        lang::pick("Klavye: liste", "Keyboard: list")
    };
    if area.height >= 2 {
        rule(frame, cut_top(&mut area, 1), name, true);
    }
    let keys: &[(&str, &str, &str)] = if from_detail {
        &[
            ("↑ ↓, k j", "Kaydır", "Scroll"),
            ("PgUp PgDn", "Bir sayfa kaydır", "Scroll a page"),
            (
                "Home End",
                "Başa ya da sona git",
                "Go to the start or the end",
            ),
            (
                "o",
                "Maskelenmemiş örneği ve değerleri göster ya da gizle",
                "Show or hide the unmasked sample and values",
            ),
            ("Esc, Enter", "Listeye dön", "Back to the list"),
            ("q, Ctrl+C", "Çık", "Quit"),
        ]
    } else {
        &[
            ("↑ ↓, k j", "Satır seç", "Select a row"),
            ("PgUp PgDn", "Bir sayfa git", "Go a page"),
            (
                "Home End",
                "İlk ya da son satıra git",
                "Go to the first or the last row",
            ),
            (
                "/",
                "Kalıp, istisna, dosya ve fonksiyonda ara",
                "Search patterns, exceptions, files and functions",
            ),
            (
                "Enter",
                "Ayrıntıyı aç; aramada: sorguyu uygula",
                "Open the details; in the search: apply it",
            ),
            (
                "Esc",
                "Aramayı temizle; aramada: vazgeç",
                "Clear the search; in the search: cancel it",
            ),
            (
                "s",
                "Sırayı değiştir: önem, adet, yeni",
                "Change the order: severity, count, newest",
            ),
            ("q, Ctrl+C", "Çık", "Quit"),
        ]
    };
    let pause = (
        lang::pick("Boşluk", "Space"),
        "Ekranı duraklat ya da sürdür; okuma sürer",
        "Pause or resume the screen; reading goes on",
    );
    let width = usize::from(area.width).saturating_sub(3);
    let column = 12.min(width / 2);
    let mut lines = Vec::new();
    for &(key, tr, en) in keys.iter().chain(app.live.is_some().then_some(&pause)) {
        for (index, part) in wrap(lang::pick(tr, en), width - column)
            .into_iter()
            .enumerate()
        {
            let head = shorten(if index == 0 { key } else { "" }, column);
            let space = " ".repeat(column - cells(&head));
            lines.push(Line::from(vec![
                Span::styled(head, BOLD),
                Span::raw(space + &part),
            ]));
        }
    }
    lines.push(Line::default());
    let note = lang::pick(
        "Kalıplar maskelenir ama tamamen anonim değildir: tanınmayan değerler içlerinde kalabilir. Paylaşmadan önce okuyun.",
        "Patterns are masked but not fully anonymous: values that were not recognized can remain in them. Read them before sharing.",
    );
    lines.extend(
        wrap(note, width)
            .into_iter()
            .map(|part| Line::styled(part, DIM)),
    );
    scrolled(frame, area, lines, &mut app.help_scroll);
}

/// Draws the visible part of a longer text, one column from the left. If not everything fits,
/// the last column shows where there is more.
fn scrolled(frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>, scroll: &mut Scroll) {
    let height = usize::from(area.height);
    let total = lines.len();
    scroll.fit(total, height);
    let top = scroll.top;
    let inner = Rect {
        x: area.x + 1.min(area.width),
        width: area.width.saturating_sub(2),
        ..area
    };
    let shown: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
    frame.render_widget(Paragraph::new(shown), inner);
    if scroll.overflows() && area.width >= 3 && height > 0 {
        let column = area.x + area.width - 1;
        let mut mark = |row: u16, arrow: &'static str| {
            let cell = Rect::new(column, area.y + row, 1, 1);
            frame.render_widget(Paragraph::new(arrow), cell);
        };
        if top > 0 {
            mark(0, "↑");
        }
        if top + height < total {
            mark(area.height - 1, "↓");
        }
    }
}

/// A short text in place of the list.
fn message(frame: &mut Frame, area: Rect, text: &str) {
    let inner = Rect {
        x: area.x + 1.min(area.width),
        width: area.width.saturating_sub(2),
        ..area
    };
    let lines: Vec<Line> = wrap(text, usize::from(inner.width))
        .into_iter()
        .map(Line::raw)
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

/// A horizontal line, with a name in it if there is one. The panel the keys act on has its name
/// highlighted.
fn rule(frame: &mut Frame, area: Rect, name: &'static str, focused: bool) {
    let mut spans = Vec::new();
    let mut used = 0;
    if !name.is_empty() {
        let style = if focused { SELECTED } else { BOLD };
        spans.push(Span::styled("─", DIM));
        spans.push(Span::styled(format!(" {name} "), style));
        used = cells(name) + 3;
    }
    let rest = usize::from(area.width).saturating_sub(used);
    spans.push(Span::styled("─".repeat(rest), DIM));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn level_style(level: Seviye) -> Style {
    if level >= Seviye::Error {
        Style::new().fg(Color::Red)
    } else if level == Seviye::Warning {
        Style::new().fg(Color::Yellow)
    } else {
        Style::new()
    }
}

/// The pattern as it is shown: without control characters, placeholders in the user's language.
fn pattern_text(row: &KalipSatiri) -> String {
    lang::placeholders(&gorunur(&row.kalip)).into_owned()
}

/// Joins the parts with two spaces. While they do not fit, the part with the largest number is
/// left out; the last one is shortened.
fn fit(mut parts: Vec<(u8, String)>, width: usize) -> String {
    loop {
        let texts: Vec<&str> = parts.iter().map(|(_, text)| text.as_str()).collect();
        let line = texts.join("  ");
        if cells(&line) <= width || parts.len() <= 1 {
            return shorten(&line, width);
        }
        let least = parts
            .iter()
            .enumerate()
            .max_by_key(|(_, (priority, _))| *priority)
            .map_or(0, |(index, _)| index);
        parts.remove(least);
    }
}

/// The number of terminal cells a text takes: `ş` one, `漢` two, a combining mark none.
fn cells(text: &str) -> usize {
    Span::raw(text).width()
}

/// Calls `visit` with each user-perceived character and its width until it returns false. An
/// emoji of several code points is never cut in the middle.
fn graphemes(text: &str, mut visit: impl FnMut(&str, usize) -> bool) {
    let span = Span::raw(text);
    for grapheme in span.styled_graphemes(Style::new()) {
        if !visit(grapheme.symbol, cells(grapheme.symbol)) {
            return;
        }
    }
}

/// Shortens a text to `width` cells, with `…` at the end if something is left out.
fn shorten(text: &str, width: usize) -> String {
    let mut fitting = String::new();
    let mut used = 0;
    let mut cut = false;
    // The length that leaves room for `…`
    let mut keep = 0;
    graphemes(text, |symbol, cells| {
        if used + cells > width {
            cut = true;
            return false;
        }
        used += cells;
        fitting.push_str(symbol);
        if used < width {
            keep = fitting.len();
        }
        true
    });
    if cut {
        fitting.truncate(keep);
        if width > 0 {
            fitting.push('…');
        }
    }
    fitting
}

/// Shortens a text to `width` cells by cutting its beginning: the end of a path is its file.
fn shorten_start(text: &str, width: usize) -> String {
    if cells(text) <= width {
        return text.to_owned();
    }
    let mut parts: Vec<(String, usize)> = Vec::new();
    graphemes(text, |symbol, cells| {
        parts.push((symbol.to_owned(), cells));
        true
    });
    let mut used = 1;
    let mut start = parts.len();
    while start > 0 && used + parts[start - 1].1 <= width {
        start -= 1;
        used += parts[start].1;
    }
    if width == 0 {
        return String::new();
    }
    let end: String = parts[start..].iter().map(|(symbol, _)| &**symbol).collect();
    format!("…{end}")
}

/// Breaks a text into lines of at most `width` cells, at a space if there is one. A path or a
/// class name longer than a line is broken anywhere. An empty text is one empty line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    // The place after the last space of the line
    let mut space = None;
    graphemes(text, |symbol, size| {
        // The line is full and a word ends here: the break replaces the space
        if symbol == " " && used + size > width {
            lines.push(std::mem::take(&mut line));
            (used, space) = (0, None);
            return true;
        }
        while used + size > width && !line.is_empty() {
            let rest = space
                .take()
                .map_or_else(String::new, |at| line.split_off(at));
            lines.push(std::mem::replace(&mut line, rest));
            used = cells(&line);
        }
        line.push_str(symbol);
        used += size;
        if symbol == " " {
            space = Some(line.len());
        }
        true
    });
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_shortened_by_cells() {
        for (text, width, end, start) in [
            ("kısa", 4, "kısa", "kısa"),
            ("uzunca", 4, "uzu…", "…nca"),
            // Two cells each: the fourth cell cannot hold half a letter
            ("漢字漢字", 4, "漢…", "…字"),
            ("漢字漢字", 5, "漢字…", "…漢字"),
            // The accent stays on its letter, the emoji is not split
            ("e\u{301}e\u{301}e\u{301}", 2, "e\u{301}…", "…e\u{301}"),
            ("👩\u{200d}💻abc", 3, "👩\u{200d}💻…", "…bc"),
            ("uzun", 1, "…", "…"),
            ("uzun", 0, "", ""),
            ("", 0, "", ""),
        ] {
            assert_eq!(shorten(text, width), end, "{text} {width}");
            assert_eq!(shorten_start(text, width), start, "{text} {width}");
        }
    }

    #[test]
    fn lines_are_filled_and_broken_at_spaces() {
        for (text, width, expected) in [
            ("", 5, &[""][..]),
            ("aaa bbb ccc", 11, &["aaa bbb ccc"]),
            // The space after a full line disappears into the break
            ("aaa bbb ccc", 7, &["aaa bbb", "ccc"]),
            ("aaa bbb ccc", 8, &["aaa bbb ", "ccc"]),
            ("aaa bbb ccc", 6, &["aaa ", "bbb ", "ccc"]),
            ("aaa bbb ", 7, &["aaa bbb"]),
            // No space: anywhere
            ("app/Models/Urun.php", 8, &["app/Mode", "ls/Urun.", "php"]),
            ("a app/Models", 6, &["a ", "app/Mo", "dels"]),
            ("漢字漢字", 5, &["漢字", "漢字"]),
            // A letter wider than the line still appears
            ("漢字", 1, &["漢", "字"]),
        ] {
            assert_eq!(wrap(text, width), expected, "{text} {width}");
        }
    }

    #[test]
    fn the_least_important_part_is_left_out_first() {
        let parts = || {
            vec![
                (2, "bir".to_owned()),
                (0, "iki".to_owned()),
                (1, "üç".to_owned()),
            ]
        };
        assert_eq!(fit(parts(), 12), "bir  iki  üç");
        assert_eq!(fit(parts(), 11), "iki  üç");
        assert_eq!(fit(parts(), 6), "iki");
        assert_eq!(fit(parts(), 2), "i…");
        assert_eq!(fit(Vec::new(), 5), "");
    }
}
