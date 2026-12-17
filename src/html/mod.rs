//! HTML output (`--format html`): the report as one file that opens in a browser without a
//! server or a connection. Style and script are embedded at compile time; the page asks for
//! nothing else, and its content security policy forbids it to.
//!
//! The report is complete without the script: all of its tables and details are plain HTML. The
//! script adds search, filter, order and the choice of the theme, and shows their controls only
//! after it has started.
//!
//! The page is made to be kept and passed on, so it holds less than the other formats: no sample
//! messages, no values of `<*>` and no directories outside the project. What is left out is not
//! hidden, it is not in the file. Patterns and file names can still say something about people or
//! about the company; the page says so.
//!
//! The document is written piece by piece, it is never whole in memory.

mod escape;
mod weave;

use std::borrow::Cow;
use std::io::{self, Write};

use crate::ani_artis::AniArtislar;
use crate::datetime::{DateTime, format_duration};
use crate::karsilastirma::Karsilastirma;
use crate::kayit::Seviye;
use crate::lang::{self, Lang, pick};
use crate::parmak_izi::ParmakIzi;
use crate::rapor::{
    KalipSatiri, Ozet, Siralama, ZamanGosterimi, ani_artis_aciklamasi, ani_artis_basligi,
    artis_yaz, karsilastirma_basligi, karsilastirma_bolumleri, ondalik, ondalik_kisa, zaman_goster,
};
use escape::{pattern, text, untrusted};
use weave::{Loom, stitched};

const STYLE: &str = include_str!("style.css");
const SCRIPT: &str = include_str!("report.js");
/// SHA-256 of the two files, in base64: the only style and the only script the page may use, so
/// that a piece of log that somehow became markup still could not run. `tests/html.rs` compares
/// them with the files and prints the new ones when a file has changed.
const STYLE_HASH: &str = "PyQGIAnO51uLd8KxxNa5Ty9EhQxKA66Iq+BeDEiYF9k=";
const SCRIPT_HASH: &str = "IeZf1reREoZ4A/4WD091z9zLPsqqYyOirPAYGQ5WHKM=";

/// Writes the report as an HTML document. `--top` and `--sort` apply here too.
pub fn yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    let source = source_name(&ozet.dosya);
    write!(
        cikti,
        r#"<!DOCTYPE html>
<html lang="{}">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'sha256-{STYLE_HASH}'; script-src 'sha256-{SCRIPT_HASH}'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<title>veylog: {}</title>
<style>{STYLE}</style>
</head>
<body>
"#,
        lang::current().code(),
        untrusted(source)
    )?;
    weave::write_motifs(cikti)?;
    weave::write_border(cikti, ozet)?;
    write_header(cikti, ozet, source)?;
    writeln!(cikti, "<main>")?;
    let times = ozet.zaman_gosterimi();
    let loom = Loom::new(ozet);
    write_groups(cikti, ozet, times, &loom)?;
    if let Some(comparison) = &ozet.karsilastirma {
        write_comparison(cikti, ozet, comparison, times, &loom)?;
    }
    if let Some(spikes) = &ozet.ani_artislar {
        write_spikes(cikti, ozet, spikes, times, &loom)?;
    }
    writeln!(cikti, "</main>")?;
    write_footer(cikti, ozet)?;
    writeln!(cikti, "<script>{SCRIPT}</script>\n</body>\n</html>")
}

/// The name of a file without its directories: they can name the user or the server.
fn source_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

fn write_header(cikti: &mut impl Write, ozet: &Ozet, source: &str) -> io::Result<()> {
    writeln!(
        cikti,
        r#"<header>
<div class="top">
<p class="brand">{}<span class="unseen">VEYLOG</span></p>
<label class="needs-js" hidden>{}<select id="theme" autocomplete="off"><option value="auto">{}</option><option value="light">{}</option><option value="dark">{}</option></select></label>
</div>
<h1>{}</h1>
<dl class="facts">"#,
        stitched("VEYLOG"),
        text(pick("Tema", "Theme")),
        text(pick("Sistem", "System")),
        text(pick("Açık", "Light")),
        text(pick("Koyu", "Dark")),
        untrusted(source),
    )?;
    if let Some((oldest, newest)) = ozet.zaman_araligi {
        let end = if oldest.same_day(newest) {
            zaman_goster(newest, ZamanGosterimi::Saat)
        } else {
            newest.to_string()
        };
        write_fact(
            cikti,
            pick("Zaman aralığı", "Time range"),
            format!("{oldest} – {end}"),
        )?;
        let zone = match &ozet.saat_dilimi {
            Some(zone) => Cow::Owned(zone.aciklama()),
            None => Cow::Borrowed(pick("logda yazılı değil", "not written in the log")),
        };
        write_fact(cikti, pick("Saat dilimi", "Time zone"), zone)?;
    }
    if let Some(filter) = &ozet.filtre {
        write_fact(cikti, pick("Filtre", "Filter"), filter.aciklama())?;
    }
    writeln!(cikti, "</dl>")?;
    write_overview(cikti, ozet)?;
    // On a wide screen the script shows the details of one group here, from the group's own row
    writeln!(
        cikti,
        "<aside id=\"panel\" aria-labelledby=\"panel-title\" hidden>\n<h2 id=\"panel-title\">{}</h2>\n<p id=\"panel-empty\">{}</p>\n<div id=\"panel-body\" aria-live=\"polite\"></div>\n</aside>",
        text(pick("Seçili grup", "Selected group")),
        text(pick(
            "Seçili grup yok. Ayrıntısını görmek için listeden bir kalıp seçin.",
            "No group is selected. Choose a pattern in the list to see its details."
        )),
    )?;
    writeln!(
        cikti,
        "<p class=\"sharing\">{} {}</p>\n</header>",
        text(pick(
            "Sabit rapor: logun bir andaki özeti.",
            "Static report: the log at one moment.",
        )),
        text(pick(
            "Paylaşmadan önce kalıpları ve dosya adlarını kontrol edin: kişisel ya da kurumsal bilgi içerebilirler.",
            "Check the patterns and file names before you share this report: they can contain personal or company information.",
        ))
    )
}

fn write_fact<'a>(
    cikti: &mut impl Write,
    name: &str,
    value: impl Into<Cow<'a, str>>,
) -> io::Result<()> {
    writeln!(
        cikti,
        "<div><dt>{}</dt><dd>{}</dd></div>",
        text(name),
        text(value)
    )
}

/// The totals, the levels and what the comparison and the spikes found.
fn write_overview(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    let records = |lowest: Seviye| -> usize {
        let levels = ozet.seviyeler.iter();
        levels
            .filter(|(level, _)| *level >= lowest)
            .map(|(_, count)| count)
            .sum()
    };
    let groups = &ozet.analiz.satirlar;
    let in_report = match ozet.disarida_kalan(groups) {
        0 => String::new(),
        left_out => {
            let count = groups.len() - left_out;
            match lang::current() {
                Lang::Tr => format!("{count} tanesi raporda"),
                Lang::En => format!("{count} in this report"),
            }
        }
    };
    let file = pick("Dosyadaki kayıtlar", "Records in the file");
    let mut totals = vec![(file, ozet.kayit_sayisi, String::new())];
    // Without a filter the two numbers are the same one
    if ozet.filtre.is_some() {
        let name = pick("Filtreye uyan", "Matching the filter");
        totals.push((name, records(Seviye::Debug), String::new()));
    } else {
        totals[0].2 = pick("filtre verilmedi", "no filter given").to_owned();
    }
    let severe = pick("ERROR ve üstü", "ERROR and above");
    totals.push((severe, records(Seviye::Error), String::new()));
    totals.push((pick("Gruplar", "Groups"), groups.len(), in_report));
    writeln!(cikti, "<div class=\"overview\">\n<dl class=\"totals\">")?;
    for (name, count, note) in totals {
        write!(
            cikti,
            "<div><dt>{}</dt><dd>{}<span class=\"unseen\">{count}</span>",
            text(name),
            stitched(&count.to_string())
        )?;
        if !note.is_empty() {
            write!(cikti, "<span class=\"small\">{}</span>", text(note))?;
        }
        writeln!(cikti, "</dd></div>")?;
    }
    writeln!(
        cikti,
        "</dl>\n<section aria-labelledby=\"levels\">\n<h2 id=\"levels\">{}</h2>",
        text(pick("Seviye dağılımı", "Records by level"))
    )?;
    if ozet.seviyeler.iter().all(|(_, count)| *count == 0) {
        writeln!(cikti, "<p>{}</p>", text(pick("Kayıt yok.", "No records.")))?;
    } else {
        // The key of the woven border, with its numbers
        writeln!(cikti, "<dl class=\"levels\">")?;
        for &(level, count) in &ozet.seviyeler {
            writeln!(
                cikti,
                r#"<div><dt><svg class="sample" aria-hidden="true"><rect width="100%" height="100%" fill="url(#t-{})"/></svg>{}</dt><dd>{count}</dd></div>"#,
                level_class(level),
                level.ad(),
            )?;
        }
        writeln!(cikti, "</dl>")?;
    }
    writeln!(cikti, "</section>")?;

    if ozet.karsilastirma.is_some() || ozet.ani_artislar.is_some() {
        writeln!(cikti, "<div>")?;
        if let Some(comparison) = &ozet.karsilastirma {
            writeln!(
                cikti,
                "<h2>{} · {}</h2>\n<dl class=\"changes\">",
                text(pick("Karşılaştırma", "Comparison")),
                comparison.nokta
            )?;
            for (name, changes) in [
                (pick("Yeni", "New"), &comparison.yeni),
                (pick("Artan", "Increased"), &comparison.artan),
                (pick("Kaybolan", "Gone"), &comparison.kaybolan),
            ] {
                writeln!(cikti, "<dt>{}</dt><dd>{}</dd>", text(name), changes.len())?;
            }
            writeln!(
                cikti,
                "</dl>\n<p class=\"jump\"><a href=\"#comparison\">{}</a></p>",
                text(pick("Karşılaştırmaya git", "Go to the comparison"))
            )?;
        }
        if let Some(spikes) = &ozet.ani_artislar {
            writeln!(
                cikti,
                "<h2>{}</h2>\n<dl class=\"changes\"><dt>{}</dt><dd>{}</dd></dl>\n<p class=\"jump\"><a href=\"#spikes\">{}</a></p>",
                text(pick("Ani artışlar", "Spikes")),
                text(pick("Bulunan", "Found")),
                if spikes.yeterli() {
                    text(spikes.artislar.len().to_string())
                } else {
                    text(pick("ölçülemedi", "not measured"))
                },
                text(pick("Ani artışlara git", "Go to the spikes"))
            )?;
        }
        writeln!(cikti, "</div>")?;
    }
    writeln!(cikti, "</div>")
}

fn write_groups(
    cikti: &mut impl Write,
    ozet: &Ozet,
    times: ZamanGosterimi,
    loom: &Loom,
) -> io::Result<()> {
    let rows = ozet.gosterilecek_satirlar();
    writeln!(
        cikti,
        "<section class=\"section\" aria-labelledby=\"groups\">\n<div class=\"heading\">\n<h2 id=\"groups\">{}</h2>",
        text(pick("Hata grupları", "Groups"))
    )?;
    if rows.is_empty() {
        let reason = if ozet.satir_sayisi == 0 {
            pick("Dosya boş.", "The file is empty.")
        } else if ozet.kayit_sayisi == 0 {
            pick(
                "Dosyada tanınan bir log kaydı yok.",
                "The file has no record in a known log format.",
            )
        } else {
            pick(
                "Filtreye uyan kayıt yok. Dosyada kayıt var; filtreyi genişletmeyi deneyin.",
                "No record matches the filter. The file has records; try a wider filter.",
            )
        };
        return writeln!(
            cikti,
            "</div>\n<p class=\"empty\">{}</p>\n</section>",
            text(reason)
        );
    }
    // Only the number changes, so the script needs no text of its own
    let total = rows.len();
    let counter = format!("<b id=\"shown\">{total}</b> / {total}");
    writeln!(
        cikti,
        "<p role=\"status\" aria-atomic=\"true\">{}</p>\n</div>",
        match lang::current() {
            Lang::Tr => format!("Görünen {counter} grup"),
            Lang::En if total == 1 => format!("Showing {counter} group"),
            Lang::En => format!("Showing {counter} groups"),
        }
    )?;
    write_left_out(cikti, ozet, &ozet.analiz.satirlar)?;
    write_tools(cikti, rows)?;

    writeln!(
        cikti,
        "<div class=\"split\" id=\"split\">\n<div class=\"scroll\"><table class=\"rows\" id=\"group-table\" aria-labelledby=\"groups\">\n<thead><tr>"
    )?;
    let sorted_by = match ozet.ayarlar.siralama {
        Siralama::Onem => "level",
        Siralama::Adet => "count",
        Siralama::Yeni => "first",
    };
    for (key, class, name) in [
        ("count", " class=\"n\"", pick("Adet", "Count")),
        ("level", "", pick("Seviye", "Level")),
        ("", "", pick("Kalıp", "Pattern")),
        ("first", "", pick("İlk", "First")),
        ("", " class=\"lane\"", pick("Zaman", "Time")),
        ("last", "", pick("Son", "Last")),
    ] {
        write!(cikti, "<th scope=\"col\"{class}")?;
        if !key.is_empty() {
            write!(cikti, " data-key=\"{key}\"")?;
        }
        if key == sorted_by {
            write!(cikti, " aria-sort=\"descending\"")?;
        }
        write!(cikti, ">{}</th>", text(name))?;
    }
    writeln!(cikti, "</tr></thead>\n<tbody>")?;
    for row in rows {
        // Numbers the program made; nothing of the log is in an attribute
        writeln!(
            cikti,
            "<tr data-count=\"{}\" data-level=\"{}\" data-first=\"{}\" data-last=\"{}\">",
            row.adet,
            row.seviye as u8,
            time_key(row.ilk),
            time_key(row.son),
        )?;
        writeln!(cikti, "<td class=\"n\">{}</td>", row.adet)?;
        write_cells(
            cikti,
            row,
            row.seviye,
            row.adet,
            (row.ilk, row.son),
            times,
            loom,
        )?;
    }
    writeln!(
        cikti,
        "</tbody></table></div>\n</div>\n<p class=\"hint\">{}{}</p>\n<p class=\"empty\" id=\"no-match\" hidden>{}</p>\n<p class=\"more\" id=\"more\" hidden>{} <b id=\"rest\"></b> <button type=\"button\">{}</button></p>\n</section>",
        text(pick(
            "Zaman sütunundaki iplik grubun ilk kaydından son kaydına uzanır; aradaki dağılımı göstermez. Kayıt sayısı arttıkça kalınlaşır.",
            "The thread in the Time column goes from the first record of the group to the last; it does not show how they are spread. More records make it thicker."
        )),
        text(if ozet.karsilastirma.is_some() {
            pick(
                " Dik çizgi karşılaştırma anıdır.",
                " The vertical line is the time of the comparison.",
            )
        } else {
            ""
        }),
        text(pick(
            "Aramayla ve seçilen seviyeyle eşleşen grup yok. Aramayı değiştirin ya da sıfırlayın.",
            "No group matches the search and the level. Change the search or reset it."
        )),
        // Drawing tens of thousands of rows at once takes seconds; the script shows 500 at a time
        text(pick(
            "Eşleşen ama listelenmeyen grup:",
            "Matching groups not listed yet:"
        )),
        text(pick("500 grup daha göster", "Show 500 more"))
    )
}

/// Search, level and reset; hidden until the script has started.
fn write_tools(cikti: &mut impl Write, rows: &[KalipSatiri]) -> io::Result<()> {
    write!(
        cikti,
        r#"<div class="tools needs-js" hidden>
<label class="search">{}<input id="search" type="search" autocomplete="off" spellcheck="false"></label>
<label>{}<select id="level" autocomplete="off"><option value="">{}</option>"#,
        text(pick(
            "Kalıp, istisna, dosya ya da fonksiyon ara",
            "Search patterns, exceptions, files and functions"
        )),
        text(pick("Grubun seviyesi", "Level of the group")),
        text(pick("Hepsi", "All")),
    )?;
    // Only the levels in the table, the most severe first
    for level in Seviye::HEPSI.into_iter().rev() {
        if rows.iter().any(|row| row.seviye == level) {
            write!(
                cikti,
                "<option value=\"{}\">{}</option>",
                level as u8,
                level.ad()
            )?;
        }
    }
    let option = lang::option_name("--seviye");
    writeln!(
        cikti,
        "</select></label>\n<button id=\"reset\" type=\"button\">{}</button>\n</div>\n<p class=\"hint needs-js\" hidden>{}</p>",
        text(pick("Sıfırla", "Reset")),
        text(match lang::current() {
            Lang::Tr => format!(
                "Yalnızca bu rapordaki gruplarda arar. Seviye, grubun en yüksek seviyesiyle birebir eşleşir; komut satırındaki {option} ise o seviye ve üstündeki kayıtları seçer."
            ),
            Lang::En => format!(
                "Looks only at the groups in this report. The level matches a group's highest level exactly; {option} on the command line selects records at that level and above."
            ),
        })
    )
}

fn write_comparison(
    cikti: &mut impl Write,
    ozet: &Ozet,
    comparison: &Karsilastirma,
    times: ZamanGosterimi,
    loom: &Loom,
) -> io::Result<()> {
    writeln!(
        cikti,
        "<section class=\"section\" id=\"comparison\" aria-labelledby=\"comparison-title\">\n<h2 id=\"comparison-title\">{}</h2>\n<dl class=\"facts\">",
        text(karsilastirma_basligi(comparison))
    )?;
    let [before, after] = pick(["Önce", "Sonra"], ["Before", "After"]);
    for (name, window) in [(before, &comparison.once), (after, &comparison.sonra)] {
        let records = lang::counted(window.kayit_sayisi, "kayıt", "record", "records");
        let hourly = ondalik_kisa(window.saatlik(window.kayit_sayisi));
        let rate = match lang::current() {
            Lang::Tr => format!("saatte {hourly}"),
            Lang::En => format!("{hourly} per hour"),
        };
        write_fact(
            cikti,
            name,
            format!(
                "{} – {} · {} · {records}, {rate}",
                window.baslangic,
                window.bitis,
                format_duration(window.saniye)
            ),
        )?;
    }
    writeln!(cikti, "</dl>")?;
    for (title, changes) in karsilastirma_bolumleri(comparison) {
        let count = match changes.len() {
            0 => pick("yok", "none").to_owned(),
            count => count.to_string(),
        };
        writeln!(cikti, "<h3>{}: {count}</h3>", text(&*title))?;
        if changes.is_empty() {
            continue;
        }
        write_left_out(cikti, ozet, changes)?;
        // A pattern seen in only one half has no ratio
        let rates = changes
            .iter()
            .any(|change| change.once > 0 && change.sonra > 0);
        let mut columns = vec![(true, before), (true, after)];
        if rates {
            columns.push((false, pick("Sıklık", "Frequency")));
        }
        open_table(cikti, &title, &columns)?;
        for change in ozet.sinirla(changes) {
            let row = &ozet.analiz.satirlar[change.satir];
            writeln!(
                cikti,
                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td>",
                change.once, change.sonra
            )?;
            if rates {
                writeln!(
                    cikti,
                    "<td class=\"period\">{}</td>",
                    text(artis_yaz(change, &comparison.once, &comparison.sonra))
                )?;
            }
            write_cells(
                cikti,
                row,
                row.seviye,
                row.adet,
                (row.ilk, row.son),
                times,
                loom,
            )?;
        }
        writeln!(cikti, "</tbody></table></div>")?;
    }
    writeln!(cikti, "</section>")
}

/// The level and the times are those of the spike's records, not of the whole group.
fn write_spikes(
    cikti: &mut impl Write,
    ozet: &Ozet,
    spikes: &AniArtislar,
    times: ZamanGosterimi,
    loom: &Loom,
) -> io::Result<()> {
    let title = ani_artis_basligi(spikes);
    writeln!(
        cikti,
        "<section class=\"section\" id=\"spikes\" aria-labelledby=\"spikes-title\">\n<h2 id=\"spikes-title\">{}</h2>",
        text(&*title)
    )?;
    if !spikes.artislar.is_empty() {
        write_left_out(cikti, ozet, &spikes.artislar)?;
        let columns = [
            (true, pick("Zirve", "Peak")),
            (true, pick("Olağan", "Usual")),
            (true, pick("Puan", "Score")),
            (false, pick("Artış", "Spike")),
        ];
        open_table(cikti, &title, &columns)?;
        for spike in ozet.sinirla(&spikes.artislar) {
            writeln!(
                cikti,
                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"period\">{}</td>",
                spike.zirve_adet,
                text(ondalik(spike.olagan)),
                text(ondalik_kisa(spike.puan)),
                text(ani_artis_aciklamasi(spike, times)),
            )?;
            let row = &ozet.analiz.satirlar[spike.satir];
            let span = (spike.ilk, spike.son);
            write_cells(
                cikti,
                row,
                spike.seviye,
                spike.kayit_sayisi,
                span,
                times,
                loom,
            )?;
        }
        writeln!(cikti, "</tbody></table></div>")?;
    }
    writeln!(cikti, "</section>")
}

fn write_footer(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    writeln!(
        cikti,
        "<footer>\n<p>{}: {}</p>\n<p>{}</p>\n<p>veylog {}</p>\n</footer>",
        text(pick("Gruplama", "Grouping")),
        text(ozet.kalip_cumlesi()),
        text(pick(
            "Bu sayfa logun bir andaki özetidir; kendini yenilemez ve internete bağlanmaz. Ham örnek mesajlar, yığın izleri ve proje dışındaki klasör adları dosyaya konmadı.",
            "This page is a summary of the log at one moment; it does not update itself and does not connect to the internet. Raw sample messages, stack traces and directories outside the project are not in the file.",
        )),
        env!("CARGO_PKG_VERSION")
    )
}

/// Opens the table of a comparison or of the spikes. `columns`: the columns before the level,
/// and whether each is a number.
fn open_table(cikti: &mut impl Write, title: &str, columns: &[(bool, &str)]) -> io::Result<()> {
    write!(
        cikti,
        "<div class=\"scroll\"><table class=\"rows\" aria-label=\"{}\">\n<thead><tr>",
        text(title)
    )?;
    let common = pick(
        ["Seviye", "Kalıp", "İlk", "Zaman", "Son"],
        ["Level", "Pattern", "First", "Time", "Last"],
    );
    let columns = columns.iter().copied();
    for (number, name) in columns.chain(common.map(|name| (false, name))) {
        let class = if number { " class=\"n\"" } else { "" };
        write!(cikti, "<th scope=\"col\"{class}>{}</th>", text(name))?;
    }
    writeln!(cikti, "</tr></thead>\n<tbody>")
}

/// The cells every row ends with: level, pattern with its details, times, location.
fn write_cells(
    cikti: &mut impl Write,
    row: &KalipSatiri,
    level: Seviye,
    count: usize,
    (first, last): (DateTime, DateTime),
    times: ZamanGosterimi,
    loom: &Loom,
) -> io::Result<()> {
    write!(
        cikti,
        "<td>{}</td>\n<th scope=\"row\" class=\"pattern\"><details><summary><code class=\"find\">{}</code></summary>\n<dl class=\"detail\">",
        level_label(level),
        pattern(&row.kalip)
    )?;
    let fingerprint = row.parmak_izi.as_ref();
    let file = fingerprint.and_then(shown_file);
    let no_place = if fingerprint.is_some() {
        pick(
            "uygulama kodunda bulunamadı",
            "not found in application code",
        )
    } else {
        pick("istisna kaydı değil", "not an exception")
    };
    if let Some(fingerprint) = fingerprint {
        write!(
            cikti,
            "<dt>{}</dt><dd class=\"find\">{}</dd>",
            text(pick("İstisna", "Exception")),
            breakable(&fingerprint.sinif())
        )?;
    }
    write!(cikti, "<dt>{}</dt>", text(pick("Dosya", "File")))?;
    match &file {
        Some(file) => write!(cikti, "<dd class=\"find\">{}</dd>", breakable(file))?,
        None => write!(cikti, "<dd>{}</dd>", text(no_place))?,
    }
    if let Some(function) = fingerprint.and_then(ParmakIzi::metot) {
        write!(
            cikti,
            "<dt>{}</dt><dd class=\"find\">{}</dd>",
            text(pick("Fonksiyon", "Function")),
            breakable(function)
        )?;
    }
    writeln!(
        cikti,
        "<dt>{}</dt><dd>{first}</dd><dt>{}</dt><dd>{last}</dd></dl></details>",
        text(pick("İlk", "First")),
        text(pick("Son", "Last")),
    )?;
    match &file {
        Some(file) => write!(cikti, "<p class=\"place\">{}", breakable(file))?,
        None => write!(cikti, "<p class=\"place none\">{}", text(no_place))?,
    }
    writeln!(cikti, "</p></th>")?;
    let moment = |time: DateTime| {
        format!(
            "<td><time datetime=\"{}\">{}</time></td>",
            time.to_string().replace(' ', "T"),
            zaman_goster(time, times)
        )
    };
    write!(cikti, "{}", moment(first))?;
    loom.write_thread(cikti, level, count, first, last)?;
    writeln!(cikti, "{}</tr>", moment(last))
}

/// A long path or class breaks after one of its parts, not in the middle of a name.
fn breakable(name: &str) -> String {
    let parts = name.split_inclusive(['/', '\\']);
    let parts: Vec<String> = parts.map(|part| untrusted(part).to_string()).collect();
    parts.join("<wbr>")
}

/// `app/Services/Cart.php:88`. A path the project's root is not known for is absolute; only its
/// file name is written (`…/Cart.php:88`), because its directories can name the user.
fn shown_file(fingerprint: &ParmakIzi) -> Option<String> {
    let (file, line) = fingerprint.konum()?;
    // `C:\…`, and wrappers such as `phar:///…`
    let absolute = file.starts_with(['/', '\\']) || file.contains(':');
    let mut shown = if absolute {
        format!("…/{}", source_name(&file))
    } else {
        file.into_owned()
    };
    if let Some(line) = line {
        shown.push_str(&format!(":{line}"));
    }
    Some(shown)
}

/// Says how many rows `--top` left out. They are not in the document at all.
fn write_left_out<T>(cikti: &mut impl Write, ozet: &Ozet, list: &[T]) -> io::Result<()> {
    if ozet.disarida_kalan(list) == 0 {
        return Ok(());
    }
    let (shown, total) = (ozet.sinirla(list).len(), list.len());
    let all = lang::option_name("--hepsi");
    writeln!(
        cikti,
        "<p class=\"hint\">{}</p>",
        text(match lang::current() {
            Lang::Tr => format!(
                "{total} satırdan {shown} tanesi rapora eklendi. Tümünü görmek için {all} kullanın."
            ),
            Lang::En => format!(
                "{shown} of {total} rows are in this report. Use {all} to include all of them."
            ),
        })
    )
}

fn level_label(level: Seviye) -> String {
    format!(
        "<span class=\"level {}\">{}</span>",
        level_class(level),
        level.ad()
    )
}

fn level_class(level: Seviye) -> &'static str {
    match level {
        Seviye::Emergency | Seviye::Alert | Seviye::Critical => "crit",
        Seviye::Error => "err",
        Seviye::Warning => "warn",
        Seviye::Notice => "note",
        Seviye::Info => "info",
        Seviye::Debug => "debug",
    }
}

/// The time as a number that sorts like the time: 20261024140311.
fn time_key(time: DateTime) -> String {
    time.to_string()
        .chars()
        .filter(char::is_ascii_digit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rapor::RaporAyarlari;

    const LOG: &str = include_str!("../../ornekler/laravel.log");

    #[test]
    fn only_the_name_of_a_file_is_shown() {
        for (path, name) in [
            ("storage/logs/laravel.log", "laravel.log"),
            (r"C:\Users\ali\shop\laravel.log", "laravel.log"),
            ("/home/ali/laravel.log", "laravel.log"),
            ("laravel.log", "laravel.log"),
            ("<standard input>", "<standard input>"),
            ("/", "/"),
            ("", ""),
        ] {
            assert_eq!(source_name(path), name);
        }
    }

    /// With the project's root known, without it, and on Windows.
    #[test]
    fn directories_outside_the_project_are_not_shown() {
        let trace = |root: &str| {
            format!("\n[stacktrace]\n#0 {root}vendor/laravel/framework/a.php(1): total()\n")
        };
        for (root, trace, shown) in [
            (
                "/home/ali/shop/",
                trace("/home/ali/shop/"),
                "app/Cart.php:7",
            ),
            ("/home/ali/shop/", String::new(), "…/Cart.php:7"),
            (r"C:\\\\Users\\\\ali\\\\", String::new(), "…/Cart.php:7"),
        ] {
            let log = format!(
                "[2026-10-24 10:00:00] local.ERROR: x {{\"exception\":\"[object] (RuntimeException(code: 0): x at {root}app/Cart.php:7){trace}\"}}"
            );
            let summary = Ozet::metinden("a.log", &log, &RaporAyarlari::default()).unwrap();
            let fingerprint = summary.analiz.satirlar[0].parmak_izi.as_ref().unwrap();
            assert_eq!(shown_file(fingerprint).as_deref(), Some(shown), "{root}");
        }
    }

    #[test]
    fn times_sort_as_numbers() {
        let key = |time| time_key(DateTime::from_record(time));
        assert_eq!(key("2026-10-24 09:05:01"), "20261024090501");
        // Another day with an earlier hour is later
        assert!(key("2026-10-25 01:00:00") > key("2026-10-24 23:00:00"));
    }

    /// Takes this many bytes, then fails like a full disk.
    struct Full(usize);

    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.0 == 0 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let taken = bytes.len().min(self.0);
            self.0 -= taken;
            Ok(taken)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn an_error_of_the_output_is_returned_wherever_it_happens() {
        let settings = RaporAyarlari {
            karsilastir: crate::datetime::TimePoint::parse("15:00"),
            ani_artis: Some(10),
            ..RaporAyarlari::default()
        };
        let summary = Ozet::metinden("a.log", LOG, &settings).unwrap();
        let mut whole = Vec::new();
        yaz(&mut whole, &summary).unwrap();
        for size in (0..whole.len()).step_by(97).chain([whole.len() - 1]) {
            let error = yaz(&mut Full(size), &summary).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::StorageFull, "{size}");
        }
        yaz(&mut Full(whole.len()), &summary).unwrap();
    }
}
