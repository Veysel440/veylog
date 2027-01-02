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

mod chart;
mod escape;

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Write};

use crate::ani_artis::AniArtislar;
use crate::datetime::{DateTime, format_duration};
use crate::duzenli::Duzenliler;
use crate::gorunmeyen::Oneri;
use crate::hafiza::HafizaOzeti;
use crate::hafiza::isaret::SatirIsareti;
use crate::kalite::Kalite;
use crate::karsilastirma::{Degisim, Karsilastirma};
use crate::kayit::Seviye;
use crate::lang::{self, Lang, pick};
use crate::parmak_izi::ParmakIzi;
use crate::rapor::{
    DosyaAdlari, KalipSatiri, Ozet, Siralama, ZamanGosterimi, ani_artis_aciklamasi,
    ani_artis_basligi, arada_metni, bellek_aciklamasi, degerler_metni, degisim_metni,
    degisim_sayisi, dosya_adi, genel_degisim_cumlesi, gorunur, guven_metni, guvenli_aciklamasi,
    istisna_etiketi, kanit_metni, karisik_aciklamasi, karisik_etiketi, karisik_notu,
    karsilastirma_basligi, karsilastirma_bolumleri, kullanici_etiketi, kullanici_metni, ondalik,
    ondalik_kisa, suren_cumlesi, tanik_etiketi, tanik_notu, zaman_goster,
};
use chart::Scale;
use escape::{pattern, text, untrusted};

const STYLE: &str = include_str!("style.css");
const SCRIPT: &str = include_str!("report.js");
/// SHA-256 of the two files, in base64: the only style and the only script the page may use, so
/// that a piece of log that somehow became markup still could not run. `tests/html.rs` compares
/// them with the files and prints the new ones when a file has changed.
const STYLE_HASH: &str = "puDA0xRumMOSthM71au1RgKRGwtH4m/+LIFRJJkk4tU=";
const SCRIPT_HASH: &str = "D0zuHQwVJ6cAHF7M0N1SqunpeaMuFU5ScVYXs0oL/j4=";

/// Groups named at the top of the page.
const FIRST: usize = 3;

/// Writes the report as an HTML document. `--top` and `--sort` apply here too.
pub fn yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    let source = dosya_adi(&ozet.dosya);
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
    let scale = Scale::new(ozet);
    write_header(cikti, ozet, source, &scale)?;
    writeln!(cikti, "<main>")?;
    write_groups(cikti, ozet, &scale)?;
    if let Some(comparison) = &ozet.karsilastirma {
        write_comparison(cikti, ozet, comparison, &scale)?;
    }
    if let Some(spikes) = &ozet.ani_artislar {
        write_spikes(cikti, ozet, spikes, &scale)?;
    }
    if let Some(periodic) = &ozet.duzenliler {
        write_periodic(cikti, ozet, periodic, &scale)?;
    }
    if let Some(memory) = &ozet.hafiza {
        write_memory(cikti, ozet, memory, &scale)?;
    }
    if let Some(quality) = &ozet.kalite {
        write_quality(cikti, quality)?;
    }
    if !ozet.dosyalar.is_empty() {
        write_files(cikti, ozet)?;
    }
    writeln!(cikti, "</main>")?;
    write_footer(cikti, ozet)?;
    writeln!(cikti, "<script>{SCRIPT}</script>\n</body>\n</html>")
}

fn write_header(
    cikti: &mut impl Write,
    ozet: &Ozet,
    source: &str,
    scale: &Scale,
) -> io::Result<()> {
    writeln!(
        cikti,
        r#"<header>
<div class="top">
<p class="brand">veylog</p>
<div class="title">
<h1>{}</h1>
<dl class="facts">"#,
        untrusted(source),
    )?;
    write_facts(cikti, ozet)?;
    writeln!(
        cikti,
        r#"</dl>
</div>
<label class="needs-js" hidden>{}<select id="theme" autocomplete="off"><option value="dark">{}</option><option value="light">{}</option><option value="auto">{}</option></select></label>
</div>"#,
        text(pick("Tema", "Theme")),
        text(pick("Koyu", "Dark")),
        text(pick("Açık", "Light")),
        text(pick("Sistem", "System")),
    )?;
    write_overview(cikti, ozet, scale)?;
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

/// What the whole report is about: its time, and what was left out of it.
fn write_facts(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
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
    if ozet.ayarlar.guvenli {
        write_fact(cikti, pick("Güvenli", "Safe"), guvenli_aciklamasi())?;
    }
    if let Some(missing) = &ozet.analiz.eksikler {
        write_fact(
            cikti,
            pick("Bellek sınırı", "Memory limit"),
            bellek_aciklamasi(missing),
        )?;
    }
    if let Some(mixed) = ozet.analiz.karisiklar() {
        write_fact(cikti, pick("Karışık", "Mixed"), karisik_aciklamasi(mixed))?;
    }
    if let Some(unseen) = &ozet.analiz.gorunmeyenler {
        write!(
            cikti,
            "<div><dt>{}</dt><dd>{}",
            text(pick("Uyarı", "Warning")),
            text(unseen.cumlesi())
        )?;
        // This format never shows a folder (`dosya_adi`), so neither does the command
        let call = ozet.ayarlar.cagri.as_deref();
        for Oneri { once, kod, sonra } in unseen.oneriler(
            call.filter(|call| !call.klasorlu()),
            ozet.ayarlar.ayri_yaz.is_some(),
        ) {
            write!(cikti, "<br>{}", text(once))?;
            if let Some(command) = &kod {
                write!(cikti, "<code>{}</code>", untrusted(command))?;
            }
            write!(cikti, "{}", text(sonra))?;
        }
        writeln!(cikti, "</dd></div>")?;
    }
    Ok(())
}

/// The place for the details of one group beside the list; empty and hidden until the script
/// fills it.
fn write_panel(cikti: &mut impl Write) -> io::Result<()> {
    // On a wide screen the script shows the details of one group here, from the group's own row
    writeln!(
        cikti,
        "<aside id=\"panel\" aria-labelledby=\"panel-title\" hidden>\n<div class=\"actions\"><h2 id=\"panel-title\">{}</h2><button id=\"previous\" type=\"button\" aria-label=\"{}\">{}</button><button id=\"next\" type=\"button\" aria-label=\"{}\">{}</button><button class=\"copy\" type=\"button\">{}<span>{}</span><span role=\"status\" hidden>{}</span></button></div>\n<p id=\"panel-empty\">{}</p>\n<div id=\"panel-body\" aria-live=\"polite\"></div>\n</aside>",
        text(pick("Seçili grup", "Selected group")),
        text(pick("Önceki grup", "Previous group")),
        icon("M3.5 10 8 5.5l4.5 4.5"),
        text(pick("Sonraki grup", "Next group")),
        icon("M3.5 6 8 10.5 12.5 6"),
        icon("M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3"),
        text(pick("Kopyala", "Copy")),
        text(pick("Kopyalandı", "Copied")),
        text(pick(
            "Seçili grup yok. Ayrıntısını görmek için listeden bir kalıp seçin.",
            "No group is selected. Choose a pattern in the list to see its details."
        )),
    )
}

/// A sign drawn with one line, for a button that has a name too.
fn icon(path: &str) -> String {
    format!(r#"<svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><path d="{path}"/></svg>"#)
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

/// The totals, what the sections below found, where to start, and the timeline.
fn write_overview(cikti: &mut impl Write, ozet: &Ozet, scale: &Scale) -> io::Result<()> {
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
    writeln!(cikti, "<dl class=\"totals\">")?;
    for (name, count, note) in totals {
        write!(cikti, "<div><dt>{}</dt><dd>{count}", text(name))?;
        if !note.is_empty() {
            write!(cikti, "<span class=\"small\">{}</span>", text(note))?;
        }
        writeln!(cikti, "</dd></div>")?;
    }
    writeln!(cikti, "</dl>")?;
    if ozet.karsilastirma.is_some()
        || ozet.ani_artislar.is_some()
        || ozet.duzenliler.is_some()
        || ozet.hafiza.is_some()
        || ozet.kalite.is_some()
    {
        writeln!(cikti, "<div class=\"news\">")?;
        if let Some(memory) = &ozet.hafiza {
            writeln!(
                cikti,
                "<h2>{}</h2>\n<dl class=\"changes\">{}<dt>{}</dt><dd>{}</dd></dl>\n<p class=\"jump\"><a href=\"#memory\">{}</a></p>",
                text(pick("Hafıza", "Memory")),
                match memory.geri_gelen.len() {
                    0 => String::new(),
                    count => format!(
                        "<dt>{}</dt><dd>{count}</dd>",
                        text(pick("Geri geldi", "Came back"))
                    ),
                },
                text(pick("İlk kez", "First seen")),
                if memory.yeni_dosya {
                    text(pick("dosya yeni", "new file"))
                } else {
                    text(memory.ilk_kez.len().to_string())
                },
                text(pick("Hafızaya git", "Go to the memory"))
            )?;
        }
        if let Some(comparison) = &ozet.karsilastirma {
            writeln!(
                cikti,
                "<h2>{} · {}</h2>\n<dl class=\"changes\">",
                text(pick("Karşılaştırma", "Comparison")),
                match &comparison.gecis {
                    Some(change) => text(format!("{} → {}", change.eski, change.yeni)).to_string(),
                    None => comparison.nokta.to_string(),
                }
            )?;
            for (_, name, changes) in changes_of(comparison) {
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
        if let Some(periodic) = &ozet.duzenliler {
            writeln!(
                cikti,
                "<h2>{}</h2>\n<dl class=\"changes\"><dt>{}</dt><dd>{}</dd></dl>\n<p class=\"jump\"><a href=\"#periodic\">{}</a></p>",
                text(pick("Düzenli hatalar", "Periodic errors")),
                text(pick("Bulunan", "Found")),
                if periodic.en_uzun.is_some() {
                    text(periodic.hatalar.len().to_string())
                } else {
                    text(pick("ölçülemedi", "not measured"))
                },
                text(pick("Düzenli hatalara git", "Go to the periodic errors"))
            )?;
        }
        if let Some(quality) = &ozet.kalite {
            writeln!(
                cikti,
                "<h2>{}</h2>\n<dl class=\"changes\"><dt>{}</dt><dd>{}</dd></dl>\n<p class=\"jump\"><a href=\"#quality\">{}</a></p>",
                text(pick("Log kalitesi", "Log quality")),
                text(pick("Eksik bilgi", "Missing information")),
                quality.bulgular().len(),
                text(pick("Log kalitesine git", "Go to the log quality"))
            )?;
        }
        writeln!(cikti, "</div>")?;
    }
    write_first(cikti, ozet)?;
    writeln!(
        cikti,
        "<section class=\"map\" aria-labelledby=\"levels\">\n<h2 id=\"levels\">{}</h2>",
        text(pick("Seviyeler ve zaman", "Levels and time"))
    )?;
    if ozet.seviyeler.iter().all(|(_, count)| *count == 0) {
        writeln!(cikti, "<p>{}</p>", text(pick("Kayıt yok.", "No records.")))?;
    } else {
        scale.write_chart(cikti, ozet)?;
        writeln!(
            cikti,
            "<p class=\"hint\">{}{}</p>",
            text(pick(
                "Her sayı bir gruptaki kayıt sayısıdır ve grubun ilk görüldüğü anda durur. Çizgi son kayda uzanır, aradaki dağılımı göstermez. Gruba gitmek için sayıya basın; bir zaman seçmek için üstteki iki tutamağı kaydırın.",
                "Each number counts the records of one group and stands where the group was first seen. The line goes to the last record and does not show how they are spread. Press a number to go to its group; move the two handles above to choose a time."
            )),
            text(if ozet.disarida_kalan(groups) > 0 {
                pick(
                    " Yalnızca rapora eklenen gruplar çizildi.",
                    " Only the groups in this report are drawn.",
                )
            } else {
                ""
            })
        )?;
    }
    writeln!(cikti, "</section>")
}

/// What to read first: how many severe records there are, and the first groups of the report.
fn write_first(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    let rows = ozet.gosterilecek_satirlar();
    if rows.is_empty() {
        return Ok(());
    }
    let title = match ozet.ayarlar.siralama {
        Siralama::Onem => pick("Önce bunlara bakın", "Start here"),
        Siralama::Adet => pick("En sık görülenler", "Most frequent"),
        Siralama::Yeni => pick("En yeniler", "Newest"),
        Siralama::Kullanici => pick("En çok kullanıcının gördükleri", "Seen by the most users"),
    };
    let severe = |level: &Seviye| *level >= Seviye::Error;
    let levels = ozet.seviyeler.iter().filter(|(level, _)| severe(level));
    let records: usize = levels.map(|(_, count)| count).sum();
    // Every severe record is in a group whose highest level is severe
    let groups = ozet.analiz.satirlar.iter();
    let groups = groups.filter(|row| severe(&row.seviye)).count();
    let lead = match lang::current() {
        Lang::Tr if records == 0 => "ERROR ya da daha ağır kayıt yok.".to_owned(),
        Lang::En if records == 0 => "No record is at ERROR or above.".to_owned(),
        Lang::Tr => format!("ERROR ve üstü {records} kayıt {groups} grupta toplanıyor."),
        Lang::En => format!(
            "{} at ERROR or above, in {}.",
            lang::counted(records, "", "record", "records"),
            lang::counted(groups, "", "group", "groups")
        ),
    };
    writeln!(
        cikti,
        "<section class=\"first\" aria-labelledby=\"first\">\n<h2 id=\"first\">{}</h2>\n<p class=\"lead\">{}</p>\n<ol>",
        text(title),
        text(lead)
    )?;
    for (at, row) in rows.iter().take(FIRST).enumerate() {
        write!(
            cikti,
            "<li class=\"{0}\"><a href=\"#g{at}\"><span class=\"level {0}\"><span>{1}</span></span> <span class=\"times\">{2}</span> <span class=\"message\">{3}</span>",
            level_class(row.seviye),
            row.seviye.ad(),
            text(lang::counted(row.adet, "kayıt", "record", "records")),
            marked(&row.kalip)
        )?;
        if let Some(file) = row.parmak_izi.as_ref().and_then(shown_file) {
            write!(cikti, " <span class=\"place\">{}</span>", breakable(&file))?;
        }
        writeln!(cikti, "</a></li>")?;
    }
    writeln!(cikti, "</ol>\n</section>")
}

/// The lists of the comparison: the number of their mark, their name and their groups.
fn changes_of(comparison: &Karsilastirma) -> [(usize, &'static str, &[Degisim]); 4] {
    [
        (NEW, pick("Yeni", "New"), &comparison.yeni),
        (INCREASED, pick("Artan", "Increased"), &comparison.artan),
        (DECREASED, pick("Azalan", "Decreased"), &comparison.azalan),
        (GONE, pick("Kaybolan", "Gone"), &comparison.kaybolan),
    ]
}

/// What a part of the report says about a group: its name and the sentence.
type Finding = (&'static str, String);

/// What the rest of the report says about the group of a row in the main table. A row of another
/// table is about one of these already.
#[derive(Default)]
struct Known<'a> {
    marks: &'a str,
    findings: &'a [Finding],
}

/// This many spikes of one group are in its details; the others are counted.
const SPIKES: usize = 3;

/// The findings about each group, by its place in the report, which its details gather under "What
/// is known". They are the sentences of their own parts, in the order of the parts: nothing is
/// concluded from them and none is called more important. A part that was not asked for is not
/// there, and a part that found nothing about a group does not say so.
fn findings_of(ozet: &Ozet, times: ZamanGosterimi) -> HashMap<usize, Vec<Finding>> {
    let rows = ozet.gosterilecek_satirlar();
    let mut findings: HashMap<usize, Vec<Finding>> = HashMap::new();
    let mut add = |at: usize, name, text| {
        if at < rows.len() {
            findings.entry(at).or_default().push((name, text));
        }
    };
    if let Some(comparison) = &ozet.karsilastirma {
        let name = pick("Karşılaştırma", "Comparison");
        for (_, mark, list) in changes_of(comparison) {
            for change in list {
                let text = degisim_metni(change, comparison);
                add(change.satir, name, format!("{mark}: {text}"));
            }
        }
    }
    if let Some(spikes) = &ozet.ani_artislar {
        let name = pick("Ani artış", "Spike");
        let mut counts: HashMap<usize, usize> = HashMap::new();
        for spike in &spikes.artislar {
            let count = counts.entry(spike.satir).or_default();
            *count += 1;
            if *count <= SPIKES {
                let text = ani_artis_aciklamasi(spike, times);
                add(spike.satir, name, format!("{text}; {}", guven_metni(spike)));
            }
        }
        for (at, count) in counts.into_iter().filter(|&(_, count)| count > SPIKES) {
            let more = format!("+{} {}", count - SPIKES, pick("başka", "more"));
            add(at, name, more);
        }
    }
    if let Some(periodic) = &ozet.duzenliler {
        for one in &periodic.hatalar {
            add(one.satir, pick("Düzen", "Schedule"), one.aciklamasi());
        }
    }
    if let Some(memory) = &ozet.hafiza {
        for &at in &memory.ilk_kez {
            let text = pick("ilk kez görüldü", "seen for the first time");
            add(at, pick("Hafıza", "Memory"), text.to_owned());
        }
    }
    for (at, row) in rows.iter().enumerate() {
        if let Some(mark) = row.isaret {
            add(at, pick("Durum", "Status"), mark.metni());
        }
        if let Some(users) = kullanici_metni(row) {
            add(at, pick("Kullanıcı", "Users"), users);
        }
    }
    findings
}

/// The place of a group in the report → its marks: their number in the page and their names.
type Changes = HashMap<usize, Vec<(usize, &'static str)>>;

// The marks of the comparison
const NEW: usize = 0;
const INCREASED: usize = 1;
const GONE: usize = 2;
const DECREASED: usize = 5;
// The marks of the memory: seen for the first time; marked as fixed, and seen again
const FIRST_SEEN: usize = 3;
const CAME_BACK: usize = 4;
/// Every mark, in the order of the filters.
const MARKS: [usize; 6] = [NEW, INCREASED, DECREASED, GONE, FIRST_SEEN, CAME_BACK];

fn write_groups(cikti: &mut impl Write, ozet: &Ozet, scale: &Scale) -> io::Result<()> {
    let rows = ozet.gosterilecek_satirlar();
    writeln!(
        cikti,
        "<section class=\"board\" aria-labelledby=\"groups\">\n<div class=\"deck\">\n<div class=\"heading\">\n<h2 id=\"groups\">{}</h2>",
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
            "</div>\n</div>\n<p class=\"empty\">{}</p>\n</section>",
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
    // The place of a group in the report → what the comparison and the memory say about it
    let mut changes: Changes = HashMap::new();
    if let Some(comparison) = &ozet.karsilastirma {
        for (kind, name, list) in changes_of(comparison) {
            for change in list.iter().filter(|change| change.satir < rows.len()) {
                changes.entry(change.satir).or_default().push((kind, name));
            }
        }
    }
    if let Some(memory) = &ozet.hafiza {
        for (kind, name, list) in [
            (FIRST_SEEN, pick("İlk kez", "First seen"), &memory.ilk_kez),
            (
                CAME_BACK,
                pick("Geri geldi", "Came back"),
                &memory.geri_gelen,
            ),
        ] {
            for &at in list.iter().filter(|&&at| at < rows.len()) {
                changes.entry(at).or_default().push((kind, name));
            }
        }
    }
    write_search(cikti)?;
    writeln!(cikti, "</div>")?;
    write_filters(cikti, rows, &changes)?;
    writeln!(cikti, "<div class=\"list\">")?;
    write_left_out(cikti, ozet, &ozet.analiz.satirlar)?;

    writeln!(
        cikti,
        "<div class=\"scroll\"><table class=\"rows\" id=\"group-table\" aria-labelledby=\"groups\">\n<thead><tr>"
    )?;
    let sorted_by = match ozet.ayarlar.siralama {
        Siralama::Onem => "level",
        Siralama::Adet => "count",
        Siralama::Yeni => "first",
        // Not a column of the table
        Siralama::Kullanici => "users",
    };
    for (key, class, name) in [
        ("count", " class=\"n\"", pick("Adet", "Count")),
        ("level", "", pick("Seviye", "Level")),
        ("", "", pick("Kalıp", "Pattern")),
        ("first", "", pick("İlk", "First")),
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
    let findings = findings_of(ozet, scale.times);
    for (at, row) in rows.iter().enumerate() {
        let marks = changes.get(&at).map_or(&[][..], Vec::as_slice);
        let list = |of: fn(&(usize, &str)) -> String, between| {
            marks.iter().map(of).collect::<Vec<_>>().join(between)
        };
        let change = match marks {
            [] => String::new(),
            _ => format!(" data-change=\"{}\"", list(|mark| mark.0.to_string(), " ")),
        };
        // Numbers the program made; nothing of the log is in an attribute
        writeln!(
            cikti,
            "<tr id=\"g{at}\" data-count=\"{}\" data-level=\"{}\" data-first=\"{}\" data-last=\"{}\"{change}>",
            row.adet,
            row.seviye as u8,
            time_key(row.ilk),
            time_key(row.son),
        )?;
        writeln!(
            cikti,
            "<td class=\"n total {}\">{}</td>",
            level_class(row.seviye),
            row.adet
        )?;
        write_cells(
            cikti,
            row,
            row.seviye,
            row.adet,
            (row.ilk, row.son),
            Known {
                marks: &list(|mark| mark.1.to_owned(), " · "),
                findings: findings.get(&at).map_or(&[], Vec::as_slice),
            },
            scale,
        )?;
    }
    writeln!(
        cikti,
        "</tbody></table></div>\n<p class=\"empty\" id=\"no-match\" hidden>{}</p>\n<p class=\"more\" id=\"more\" hidden>{} <b id=\"rest\"></b> <button type=\"button\">{}</button></p>\n<p class=\"hint\">{}{}</p>",
        text(pick(
            "Aramayla ve seçilen filtrelerle eşleşen grup yok. Birini değiştirin ya da hepsini sıfırlayın.",
            "No group matches the search and the filters. Change one of them or reset all."
        )),
        // Drawing tens of thousands of rows at once takes seconds; the script shows 500 at a time
        text(pick(
            "Eşleşen ama listelenmeyen grup:",
            "Matching groups not listed yet:"
        )),
        text(pick("500 grup daha göster", "Show 500 more")),
        text(pick(
            "Saatlerin üstündeki çizgi grubun ilk kaydından son kaydına uzanır; aradaki dağılımı göstermez. Kayıt sayısı arttıkça kalınlaşır.",
            "The line above the times goes from the first record of the group to the last; it does not show how they are spread. More records make it thicker."
        )),
        text(if ozet.karsilastirma.is_some() {
            pick(
                " Dik çizgi karşılaştırma anıdır.",
                " The vertical line is the time of the comparison.",
            )
        } else {
            ""
        }),
    )?;
    write_tools_hint(cikti)?;
    writeln!(cikti, "</div>")?;
    write_panel(cikti)?;
    writeln!(cikti, "</section>")
}

/// The search over the list; hidden until the script has started.
fn write_search(cikti: &mut impl Write) -> io::Result<()> {
    let what = pick(
        "Kalıp, istisna, dosya ya da fonksiyon ara",
        "Search patterns, exceptions, files and functions",
    );
    writeln!(
        cikti,
        r#"<label class="search needs-js" hidden>{}<span>{}</span><input id="search" type="search" autocomplete="off" spellcheck="false" placeholder="{}"><kbd>Ctrl K</kbd></label>"#,
        icon("M11 11l3.5 3.5M12 7A5 5 0 1 1 2 7a5 5 0 0 1 10 0z"),
        text(what),
        text(what),
    )
}

/// The filters beside the list: the levels, what the comparison found, the time that is chosen on
/// the timeline, and reset. Hidden until the script has started.
fn write_filters(
    cikti: &mut impl Write,
    rows: &[KalipSatiri],
    changes: &Changes,
) -> io::Result<()> {
    write!(
        cikti,
        "<div class=\"rail needs-js\" hidden>\n<div class=\"chips\" role=\"group\" aria-label=\"{}\">\n<p>{}</p>",
        text(pick("Filtreler", "Filters")),
        text(pick("Seviye", "Level")),
    )?;
    // Only the levels in the table, the most severe first
    for level in Seviye::HEPSI.into_iter().rev() {
        let count = rows.iter().filter(|row| row.seviye == level).count();
        if count > 0 {
            write!(
                cikti,
                "<button class=\"level {}\" type=\"button\" data-level=\"{}\" aria-pressed=\"false\"><span>{}</span> <b>{count}</b></button>",
                level_class(level),
                level as u8,
                level.ad()
            )?;
        }
    }
    let mut heading = "";
    for kind in MARKS {
        let mut found = changes.values().flatten().filter(|(one, _)| *one == kind);
        if let Some((_, name)) = found.next() {
            let of = if matches!(kind, FIRST_SEEN | CAME_BACK) {
                pick("Hafıza", "Memory")
            } else {
                pick("Karşılaştırma", "Comparison")
            };
            if heading != of {
                write!(cikti, "\n<p>{}</p>", text(of))?;
                heading = of;
            }
            write!(
                cikti,
                "<button type=\"button\" data-change=\"{kind}\" aria-pressed=\"false\"><span>{}</span> <b>{}</b></button>",
                text(*name),
                found.count() + 1
            )?;
        }
    }
    writeln!(
        cikti,
        "</div>\n<p id=\"chosen-time\" hidden>{} <b></b></p>\n<button id=\"reset\" type=\"button\" disabled>{}{}</button>\n</div>",
        text(pick("Zaman", "Time")),
        icon("M3 8a5 5 0 1 0 1.6-3.7M4.5 1.6v2.9h2.9"),
        text(pick("Sıfırla", "Reset")),
    )
}

/// What the search and the level of the page mean, next to `--level`.
fn write_tools_hint(cikti: &mut impl Write) -> io::Result<()> {
    let option = lang::option_name("--seviye");
    writeln!(
        cikti,
        "<p class=\"hint needs-js\" hidden>{}</p>",
        text(match lang::current() {
            Lang::Tr => format!(
                "Arama ve filtreler yalnızca bu rapordaki gruplara bakar. Seviye, grubun en yüksek seviyesiyle birebir eşleşir; komut satırındaki {option} ise o seviye ve üstündeki kayıtları seçer. Zaman seçilince ilk ve son kaydı arasında o zamana değen gruplar kalır. Klavye: Ctrl K arar, listede ↑ ve ↓ gruplar arasında gezer, Esc aramayı temizler."
            ),
            Lang::En => format!(
                "The search and the filters look only at the groups in this report. A level matches a group's highest level exactly; {option} on the command line selects records at that level and above. A chosen time keeps the groups whose first and last record span a part of it. Keyboard: Ctrl K searches, ↑ and ↓ in the list go from group to group, Esc clears the search."
            ),
        })
    )
}

fn write_comparison(
    cikti: &mut impl Write,
    ozet: &Ozet,
    comparison: &Karsilastirma,
    scale: &Scale,
) -> io::Result<()> {
    writeln!(
        cikti,
        "<section class=\"section\" id=\"comparison\" aria-labelledby=\"comparison-title\">\n<h2 id=\"comparison-title\">{}</h2>\n<dl class=\"facts\">",
        text(karsilastirma_basligi(comparison))
    )?;
    let folder = (comparison.gecis.as_ref()).and_then(|change| change.klasor.as_deref());
    if let Some(folder) = folder {
        write_fact(cikti, pick("Klasör", "Folder"), gorunur(folder))?;
    }
    let [before, after] = pick(["Önce", "Sonra"], ["Before", "After"]);
    for (name, window) in [(before, &comparison.once), (after, &comparison.sonra)] {
        if name == after
            && let Some(gap) = arada_metni(comparison)
        {
            write_fact(cikti, pick("Arada", "Gap"), gap)?;
        }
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
    let sentences = [suren_cumlesi(comparison), genel_degisim_cumlesi(comparison)];
    for sentence in sentences.into_iter().flatten() {
        writeln!(cikti, "<p>{}</p>", text(&*sentence))?;
    }
    for (title, changes) in karsilastirma_bolumleri(comparison) {
        writeln!(
            cikti,
            "<h3>{}: {}</h3>",
            text(&*title),
            text(degisim_sayisi(changes))
        )?;
        if changes.is_empty() {
            continue;
        }
        write_left_out(cikti, ozet, changes)?;
        // A pattern seen in only one half has no ratio
        let one_half = changes.iter().any(|change| change.dolu.is_some());
        let last = if one_half {
            pick("Kanıt", "Evidence")
        } else {
            pick("Sıklık", "Frequency")
        };
        open_table(
            cikti,
            &title,
            &[(true, before), (true, after), (false, last)],
        )?;
        for change in ozet.sinirla(changes) {
            let row = &ozet.analiz.satirlar[change.satir];
            writeln!(
                cikti,
                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td>\n<td class=\"period\">{}</td>",
                change.once,
                change.sonra,
                text(kanit_metni(change, comparison))
            )?;
            write_cells(
                cikti,
                row,
                row.seviye,
                row.adet,
                (row.ilk, row.son),
                Known::default(),
                scale,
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
    scale: &Scale,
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
                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"period\">{}; {}</td>",
                spike.zirve_adet,
                text(ondalik(spike.olagan)),
                text(ondalik_kisa(spike.puan)),
                text(ani_artis_aciklamasi(spike, scale.times)),
                text(guven_metni(spike)),
            )?;
            let row = &ozet.analiz.satirlar[spike.satir];
            let span = (spike.ilk, spike.son);
            write_cells(
                cikti,
                row,
                spike.seviye,
                spike.kayit_sayisi,
                span,
                Known::default(),
                scale,
            )?;
        }
        writeln!(cikti, "</tbody></table></div>")?;
    }
    writeln!(cikti, "</section>")
}

/// The groups that repeat on a schedule.
fn write_periodic(
    cikti: &mut impl Write,
    ozet: &Ozet,
    periodic: &Duzenliler,
    scale: &Scale,
) -> io::Result<()> {
    let title = periodic.basligi();
    writeln!(
        cikti,
        "<section class=\"section\" id=\"periodic\" aria-labelledby=\"periodic-title\">\n<h2 id=\"periodic-title\">{}</h2>",
        text(&*title)
    )?;
    if !periodic.hatalar.is_empty() {
        write_left_out(cikti, ozet, &periodic.hatalar)?;
        let columns = [
            (true, pick("Adet", "Count")),
            (false, pick("Düzen", "Schedule")),
        ];
        open_table(cikti, &title, &columns)?;
        for one in ozet.sinirla(&periodic.hatalar) {
            writeln!(
                cikti,
                "<tr><td class=\"n\">{}</td><td class=\"period\">{}</td>",
                one.kayit,
                text(one.aciklamasi()),
            )?;
            let row = &ozet.analiz.satirlar[one.satir];
            let span = (row.ilk, row.son);
            write_cells(
                cikti,
                row,
                row.seviye,
                row.adet,
                span,
                Known::default(),
                scale,
            )?;
        }
        writeln!(cikti, "</tbody></table></div>")?;
    }
    writeln!(cikti, "</section>")
}

/// The groups that no earlier report has seen.
fn write_memory(
    cikti: &mut impl Write,
    ozet: &Ozet,
    memory: &HafizaOzeti,
    scale: &Scale,
) -> io::Result<()> {
    let groups = &ozet.analiz.satirlar;
    let title = memory.basligi(dosya_adi(&memory.dosya));
    writeln!(
        cikti,
        "<section class=\"section\" id=\"memory\" aria-labelledby=\"memory-title\">\n<h2 id=\"memory-title\">{}</h2>",
        untrusted(&title)
    )?;
    if let Some(marks) = memory.isaret_cumlesi() {
        writeln!(cikti, "<p>{}</p>", text(&marks))?;
    }
    for (title, list) in memory.listeler() {
        let count = match list.len() {
            0 => pick("yok", "none").to_owned(),
            count => count.to_string(),
        };
        writeln!(cikti, "<h3>{}: {count}</h3>", text(title))?;
        if list.is_empty() {
            continue;
        }
        write_left_out(cikti, ozet, list)?;
        open_table(cikti, title, &[(true, pick("Adet", "Count"))])?;
        for &at in ozet.sinirla(list) {
            let row = &groups[at];
            writeln!(cikti, "<tr><td class=\"n\">{}</td>", row.adet)?;
            let span = (row.ilk, row.son);
            write_cells(
                cikti,
                row,
                row.seviye,
                row.adet,
                span,
                Known::default(),
                scale,
            )?;
        }
        writeln!(cikti, "</tbody></table></div>")?;
    }
    writeln!(cikti, "</section>")
}

/// What the log does not say, and how much of its errors it has shown.
fn write_quality(cikti: &mut impl Write, quality: &Kalite) -> io::Result<()> {
    let (title, rows) = quality.bolum();
    writeln!(
        cikti,
        "<section class=\"section\" id=\"quality\" aria-labelledby=\"quality-title\">\n<h2 id=\"quality-title\">{}</h2>\n<ul>",
        text(title)
    )?;
    for row in rows {
        writeln!(
            cikti,
            "<li>{}<p class=\"hint\">{}</p></li>",
            text(row.baslik),
            text(row.aciklama)
        )?;
    }
    writeln!(cikti, "</ul>\n</section>")
}

/// The files of the report, if there is more than one: their names without directories and
/// their numbers of lines and records.
fn write_files(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    let title = pick("Dosyalar", "Files");
    writeln!(
        cikti,
        "<section class=\"section\" id=\"files\" aria-labelledby=\"files-title\">\n<h2 id=\"files-title\">{}: {}</h2>",
        text(title),
        ozet.dosyalar.len()
    )?;
    write_left_out(cikti, ozet, &ozet.dosyalar)?;
    let [lines, records, file] = pick(["Satır", "Kayıt", "Dosya"], ["Lines", "Records", "File"]);
    writeln!(
        cikti,
        "<div class=\"scroll\"><table class=\"rows\" aria-label=\"{}\">\n<thead><tr><th scope=\"col\" class=\"n\">{}</th><th scope=\"col\" class=\"n\">{}</th><th scope=\"col\">{}</th></tr></thead>\n<tbody>",
        text(title),
        text(lines),
        text(records),
        text(file)
    )?;
    // Numbered where two files have the same name, as in the rows
    let names = DosyaAdlari::yeni(&ozet.dosyalar).yalin;
    for (one, name) in ozet.sinirla(&ozet.dosyalar).iter().zip(&names) {
        writeln!(
            cikti,
            "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td><th scope=\"row\" class=\"pattern\"><code>{}</code></th></tr>",
            one.sayilar.satir,
            one.sayilar.kayit,
            untrusted(name)
        )?;
    }
    writeln!(cikti, "</tbody></table></div>\n</section>")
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

/// Opens the table of a section. `columns`: the columns before the level,
/// and whether each is a number.
fn open_table(cikti: &mut impl Write, title: &str, columns: &[(bool, &str)]) -> io::Result<()> {
    write!(
        cikti,
        "<div class=\"scroll\"><table class=\"rows\" aria-label=\"{}\">\n<thead><tr>",
        text(title)
    )?;
    let common = pick(
        ["Seviye", "Kalıp", "İlk", "Son"],
        ["Level", "Pattern", "First", "Last"],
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
    known: Known<'_>,
    scale: &Scale,
) -> io::Result<()> {
    write!(
        cikti,
        "<td class=\"level {}\"><span>{}</span></td>\n<th scope=\"row\" class=\"pattern\"><details><summary><code class=\"find\">{}</code></summary>\n<dl class=\"detail\">",
        level_class(level),
        level.ad(),
        marked(&row.kalip)
    )?;
    let fingerprint = row.parmak_izi.as_ref();
    let file = fingerprint.and_then(shown_file);
    let response = fingerprint.and_then(ParmakIzi::yanit);
    let no_place = if !row.taniklar.is_empty() {
        pick("birbirinden farklı hatalar", "different errors")
    } else if response.is_some() {
        pick("sunucunun yanıtı", "the server's response")
    } else if fingerprint.is_some() {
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
            text(match response {
                Some(_) => pick("Yanıt", "Response"),
                None => pick("İstisna", "Exception"),
            }),
            breakable(&fingerprint.tam_sinif_metni())
        )?;
    }
    if response.is_none() {
        write!(cikti, "<dt>{}</dt>", text(pick("Dosya", "File")))?;
        match &file {
            Some(file) => write!(cikti, "<dd class=\"find\">{}</dd>", breakable(file))?,
            None => write!(cikti, "<dd>{}</dd>", text(no_place))?,
        }
    }
    if let Some(function) = fingerprint.and_then(ParmakIzi::metot) {
        write!(
            cikti,
            "<dt>{}</dt><dd class=\"find\">{}</dd>",
            text(pick("Fonksiyon", "Function")),
            breakable(function)
        )?;
    }
    // Names only, no directories: what the page promises at its end
    let chains = row.onceki_istisnalar.parcalar(row.adet, str::to_owned);
    let previous = match &chains[..] {
        [] => String::new(),
        _ => format!(
            "<dt>{}</dt><dd class=\"find\">{}</dd>",
            text(pick("Önceki istisna", "Previous exception")),
            untrusted(&chains.join(", "))
        ),
    };
    // One finding alone is not gathered: it is where it has always been
    let kinds = known.findings.chunk_by(|one, other| one.0 == other.0);
    let gathered = kinds.count() + usize::from(!chains.is_empty()) > 1;
    if !gathered {
        write!(cikti, "{previous}")?;
    }
    write!(
        cikti,
        "<dt>{}</dt><dd>{first}</dd><dt>{}</dt><dd>{last}</dd></dl>",
        text(pick("İlk", "First")),
        text(pick("Son", "Last")),
    )?;
    if gathered {
        write!(
            cikti,
            "\n<p class=\"known\">{}</p>\n<dl class=\"detail\">{previous}",
            text(pick("Ne biliniyor", "What is known"))
        )?;
        for (name, said) in known.findings {
            write!(
                cikti,
                "<dt>{}</dt><dd>{}</dd>",
                text(*name),
                untrusted(said)
            )?;
        }
        write!(cikti, "</dl>")?;
    }
    writeln!(cikti, "</details>")?;
    write!(cikti, "<div class=\"about\">")?;
    if !known.marks.is_empty() {
        write!(cikti, "<p class=\"change\">{}</p>", text(known.marks))?;
    }
    if let Some(mark) = row.isaret {
        let label = SatirIsareti::etiketi();
        write!(
            cikti,
            "<p class=\"inside\">{label}: {}</p>",
            text(mark.metni())
        )?;
    }
    if row.karisik {
        let note = format!("{}: {}", karisik_etiketi(), karisik_notu());
        write!(cikti, "<p class=\"change\">{}</p>", text(&note))?;
    }
    for (index, kind) in row.taniklar.iter().enumerate() {
        let label = match index {
            0 => format!("{}: ", tanik_etiketi()),
            _ => String::new(),
        };
        write!(
            cikti,
            "<p class=\"inside\">{}<code class=\"find\">{}</code> ({})</p>",
            text(&label),
            marked(&kind.kalip),
            text(tanik_notu(kind))
        )?;
    }
    let texts = &row.istisna_metinleri;
    let marked_text = |text: &str| format!("<code class=\"find\">{}</code>", marked(text));
    for (index, part) in texts.parcalar(row.adet, marked_text).iter().enumerate() {
        let label = match index {
            0 => format!("{}: ", istisna_etiketi()),
            _ => String::new(),
        };
        // `marked` has escaped the log's text; the rest is the program's own
        write!(cikti, "<p class=\"inside\">{}{part}</p>", text(&label))?;
    }
    // Of the whole row, so not where the cells are those of a spike
    if count == row.adet {
        if let Some(users) = kullanici_metni(row) {
            let label = kullanici_etiketi();
            write!(cikti, "<p class=\"inside\">{label}: {}</p>", text(&users))?;
        }
        let logs = row.dosyalar.yalin();
        if !logs.is_empty() {
            let names = degerler_metni(&logs, |name| {
                format!("<code class=\"find\">{}</code>", untrusted(name))
            });
            write!(cikti, "<p class=\"inside\">log: {names}</p>")?;
        }
    }
    match &file {
        Some(file) => write!(cikti, "<p class=\"place\">{}</p>", breakable(file))?,
        None => write!(cikti, "<p class=\"place none\">{}</p>", text(no_place))?,
    }
    if let Some(fingerprint) = fingerprint {
        let class = fingerprint.tam_sinif_metni();
        let name = class.rsplit('\\').next().unwrap_or(&class);
        write!(cikti, "<p class=\"kind\">{}</p>", untrusted(name))?;
    }
    writeln!(cikti, "</div></th>")?;
    let moment = |time: DateTime| {
        // The day above the hour where both are written
        format!(
            "<time datetime=\"{}\">{}</time>",
            time.to_string().replace(' ', "T"),
            zaman_goster(time, scale.times).replace(' ', " <wbr>")
        )
    };
    write!(cikti, "<td class=\"from {}\">", level_class(level))?;
    scale.write_track(cikti, count, first, last)?;
    writeln!(
        cikti,
        "{}</td>\n<td class=\"to\">{}</td></tr>",
        moment(first),
        moment(last)
    )
}

/// A pattern with its placeholders (`<NUM>`, `<*>`) set apart from the words of the message.
fn marked(kalip: &str) -> String {
    let whole = pattern(kalip).to_string();
    let mut parts = whole.split("&lt;");
    let mut marked = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.split_once("&gt;") {
            Some((name, rest))
                if name == "*"
                    || name.len() > 1
                        && name
                            .chars()
                            .all(|c| c.is_uppercase() || "0123456789_-".contains(c)) =>
            {
                marked.push_str("<i>&lt;");
                marked.push_str(name);
                marked.push_str("&gt;</i>");
                marked.push_str(rest);
            }
            _ => {
                marked.push_str("&lt;");
                marked.push_str(part);
            }
        }
    }
    marked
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
        format!("…/{}", dosya_adi(&file))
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
            assert_eq!(dosya_adi(path), name);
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
    fn placeholders_are_set_apart_from_the_message() {
        let _language = lang::scoped(Lang::En);
        for (pattern, html) in [
            ("User <NUM> <*>", "User <i>&lt;NUM&gt;</i> <i>&lt;*&gt;</i>"),
            ("<IP>:<NUM>", "<i>&lt;IP&gt;</i>:<i>&lt;NUM&gt;</i>"),
            // Markup and comparisons in a message are only text
            ("<b>x</b> <script>", "&lt;b&gt;x&lt;/b&gt; &lt;script&gt;"),
            ("a < 3 && b > <", "a &lt; 3 &amp;&amp; b &gt; &lt;"),
            ("<A <NUM>", "&lt;A <i>&lt;NUM&gt;</i>"),
            ("<> <P>", "&lt;&gt; &lt;P&gt;"),
        ] {
            assert_eq!(marked(pattern), html);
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
            karsilastir: crate::datetime::TimePoint::parse("15:00")
                .map(crate::karsilastirma::Nokta::An),
            ani_artis: Some(10),
            duzenli: true,
            kalite: true,
            ..RaporAyarlari::default()
        };
        // The first has exceptions and spikes, the second periodic errors
        for (log, periodic) in [(LOG, 0), (&crate::duzenli::deneme_logu(), 2)] {
            let summary = Ozet::metinden("a.log", log, &settings).unwrap();
            assert_eq!(summary.duzenliler.as_ref().unwrap().hatalar.len(), periodic);
            let mut whole = Vec::new();
            yaz(&mut whole, &summary).unwrap();
            for size in (0..whole.len()).step_by(97).chain([whole.len() - 1]) {
                let error = yaz(&mut Full(size), &summary).unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::StorageFull, "{size}");
            }
            yaz(&mut Full(whole.len()), &summary).unwrap();
        }
    }
}
