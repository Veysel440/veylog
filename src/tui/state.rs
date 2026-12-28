//! State of the interface: which rows are visible, which one is selected, which panel is open.
//!
//! Nothing here touches the terminal or the file. Rows are never copied: `visible` and
//! `selected` hold indices into `Ozet::analiz.satirlar`, so a key press only rearranges numbers.
//! An index is valid only in its own report: when a watched log brings a new one, the selected
//! row is found again by what it is (`find`).

use std::rc::Rc;
use std::time::Duration;

use crate::izle::Goruntu;
use crate::lang;
use crate::rapor::{KalipSatiri, Ozet, Siralama, gorunur};

/// A key, already translated from the terminal's key event (`super::key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Esc,
    /// To the other panel; also Shift+Tab.
    Tab,
    Backspace,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    /// Ctrl+C: quits in every mode.
    Interrupt,
}

/// What the event loop does after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Redraw,
    /// The key changed nothing: the screen is not drawn again.
    Nothing,
    Quit,
}

/// What the keys act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    List,
    /// The search is being typed: letters are text, not shortcuts.
    Search,
    Detail,
    /// Keyboard help, opened from the list or (`from_detail`) from the details.
    Help {
        from_detail: bool,
    },
}

/// The scroll position of a text longer than its panel. The panel's height and the text's length
/// are known only while drawing (`fit`); until then the position may be past the end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Scroll {
    pub top: usize,
    last: usize,
    page: usize,
}

impl Scroll {
    /// Called while drawing: the text has `lines` lines, `height` of them fit.
    pub fn fit(&mut self, lines: usize, height: usize) {
        self.last = lines.saturating_sub(height);
        self.page = height;
        self.top = self.top.min(self.last);
    }

    /// Is there more text above or below?
    pub fn overflows(&self) -> bool {
        self.last > 0
    }

    fn key(&mut self, key: Key) -> Action {
        let page = self.page.max(1);
        let top = match key {
            Key::Up | Key::Char('k') => self.top.saturating_sub(1),
            Key::Down | Key::Char('j') => self.top + 1,
            Key::PageUp => self.top.saturating_sub(page),
            Key::PageDown => self.top + page,
            Key::Home => 0,
            Key::End => self.last,
            _ => return Action::Nothing,
        }
        .min(self.last);
        if top == self.top {
            return Action::Nothing;
        }
        self.top = top;
        Action::Redraw
    }
}

/// The state of `--watch`.
pub struct Live {
    pub interval: Duration,
    /// Space: the screen does not change, reading goes on.
    pub paused: bool,
    /// The newest report that came while paused; older ones are dropped.
    pending: Option<Goruntu>,
    pub rotated: bool,
    /// The last warning that came after the interface was opened; the earlier ones stand on the
    /// normal screen.
    pub warning: Option<String>,
    /// How many warnings were printed before the interface was opened.
    printed: usize,
}

pub struct App {
    pub summary: Rc<Ozet>,
    /// None if the report never changes.
    pub live: Option<Live>,
    pub mode: Mode,
    pub sort: Siralama,
    /// The applied search; while typing, the text typed so far.
    pub query: String,
    /// The query and the selection when the search was opened: Esc goes back to them.
    before_search: (String, Option<usize>),
    /// Rows in the current order, limited by `--top`; the search looks only at these.
    ordered: Vec<usize>,
    /// Rows matching the search, in the current order.
    pub visible: Vec<usize>,
    /// The selected row (an index into `satirlar`); None only if nothing is visible.
    pub selected: Option<usize>,
    /// The first row on the screen (a position in `visible`).
    pub list_top: usize,
    /// Rows that fit on the screen, from the last drawing: the length of a page.
    list_height: usize,
    /// Are the list and the details on the screen together, from the last drawing? Only then is
    /// there another panel for Tab to go to.
    pub docked: bool,
    pub detail_scroll: Scroll,
    pub help_scroll: Scroll,
    /// Is the unmasked sample message shown? Never at the start, never after the row changes.
    pub sample_shown: bool,
}

impl App {
    pub fn new(summary: &Rc<Ozet>) -> App {
        let mut app = App {
            summary: Rc::clone(summary),
            live: None,
            mode: Mode::List,
            sort: summary.ayarlar.siralama,
            query: String::new(),
            before_search: (String::new(), None),
            ordered: Vec::new(),
            visible: Vec::new(),
            selected: None,
            list_top: 0,
            list_height: 0,
            docked: false,
            detail_scroll: Scroll::default(),
            help_scroll: Scroll::default(),
            sample_shown: false,
        };
        app.reorder();
        app
    }

    /// The first report of a watched log. Its warnings are already printed.
    pub fn watching(first: Goruntu, interval: Duration) -> App {
        let mut app = App::new(&Rc::new(first.ozet));
        app.live = Some(Live {
            interval,
            paused: false,
            pending: None,
            rotated: first.donduruldu,
            warning: None,
            printed: first.uyarilar.len(),
        });
        app
    }

    /// A new report of the watched log. While paused it only waits.
    pub fn update(&mut self, update: Goruntu) -> Action {
        match &mut self.live {
            Some(live) if live.paused => live.pending = Some(update),
            _ => self.replace(update),
        }
        Action::Redraw
    }

    /// Records read since the screen was paused.
    pub fn waiting(&self) -> usize {
        let pending = self.live.as_ref().and_then(|live| live.pending.as_ref());
        pending.map_or(0, |update| {
            let count = update.ozet.kayit_sayisi;
            count.saturating_sub(self.summary.kayit_sayisi)
        })
    }

    fn pause(&mut self) -> Action {
        let Some(live) = &mut self.live else {
            return Action::Nothing;
        };
        live.paused = !live.paused;
        if !live.paused
            && let Some(update) = live.pending.take()
        {
            self.replace(update);
        }
        Action::Redraw
    }

    /// Shows another report. Order, search, open panel and scrolling stay; so does the selected
    /// row, wherever it is now. If it is gone (it left the time window, or its pattern became
    /// more general), the row that took its place is selected and the panel with the sample is
    /// closed: the details of another error must not replace those being read.
    fn replace(&mut self, update: Goruntu) {
        let position = self.position();
        let old = std::mem::replace(&mut self.summary, Rc::new(update.ozet));
        if let Some(live) = &mut self.live {
            live.rotated = update.donduruldu;
            if update.uyarilar.len() > live.printed {
                live.warning = update.uyarilar.last().cloned();
            }
        }
        let rows = &self.summary.analiz.satirlar;
        let again = |row: Option<usize>| row.and_then(|row| find(rows, &old.analiz.satirlar[row]));
        // The same row with another number: nothing of it is reset
        (self.selected, self.before_search.1) = (again(self.selected), again(self.before_search.1));
        self.arrange();
        if self.position().is_none() {
            let last = self.visible.len().saturating_sub(1);
            let next = position.unwrap_or(0).min(last);
            self.selected = self.visible.get(next).copied();
            self.sample_shown = false;
            self.detail_scroll = Scroll::default();
            match &mut self.mode {
                Mode::Detail => self.mode = Mode::List,
                Mode::Help { from_detail } => *from_detail = false,
                Mode::List | Mode::Search => {}
            }
        }
    }

    pub fn rows(&self) -> &[KalipSatiri] {
        &self.summary.analiz.satirlar
    }

    pub fn selected_row(&self) -> Option<&KalipSatiri> {
        self.selected.map(|row| &self.rows()[row])
    }

    /// The position of the selected row in `visible`.
    pub fn position(&self) -> Option<usize> {
        self.visible
            .iter()
            .position(|&row| Some(row) == self.selected)
    }

    /// Called while drawing: `height` rows fit. Scrolls just enough to keep the selected row on
    /// the screen, also after the window shrinks.
    pub fn fit_list(&mut self, height: usize) {
        self.list_height = height;
        let last = self.visible.len().saturating_sub(height);
        self.list_top = self.list_top.min(last);
        if let Some(position) = self.position()
            && height > 0
        {
            self.list_top = self
                .list_top
                .min(position)
                .max((position + 1).saturating_sub(height));
        }
    }

    pub fn key(&mut self, key: Key) -> Action {
        if key == Key::Interrupt {
            return Action::Quit;
        }
        if key == Key::Char(' ') && self.mode != Mode::Search {
            return self.pause();
        }
        match self.mode {
            Mode::List => self.list_key(key),
            Mode::Search => self.search_key(key),
            Mode::Detail => self.detail_key(key),
            Mode::Help { from_detail } => match key {
                Key::Char('q') => Action::Quit,
                Key::Esc | Key::Enter | Key::Char('?') => {
                    self.mode = if from_detail {
                        Mode::Detail
                    } else {
                        Mode::List
                    };
                    Action::Redraw
                }
                key => self.help_scroll.key(key),
            },
        }
    }

    fn list_key(&mut self, key: Key) -> Action {
        match key {
            Key::Char('q') => return Action::Quit,
            Key::Char('/') => {
                self.before_search = (self.query.clone(), self.selected);
                self.mode = Mode::Search;
            }
            Key::Char('s') => {
                self.sort = self.sort.sonraki();
                self.reorder();
            }
            Key::Char('?') => self.open_help(false),
            Key::Enter if self.selected.is_some() => self.mode = Mode::Detail,
            Key::Tab if self.docked && self.selected.is_some() => self.mode = Mode::Detail,
            Key::Esc if !self.query.is_empty() => {
                self.query.clear();
                self.search();
            }
            Key::Char('k') => return self.move_selection(Key::Up),
            Key::Char('j') => return self.move_selection(Key::Down),
            key => return self.move_selection(key),
        }
        Action::Redraw
    }

    fn search_key(&mut self, key: Key) -> Action {
        match key {
            Key::Char(letter) => {
                self.query.push(letter);
                self.search();
            }
            Key::Backspace => {
                if self.query.pop().is_none() {
                    return Action::Nothing;
                }
                self.search();
            }
            Key::Enter => self.mode = Mode::List,
            Key::Esc => {
                let (query, selected) = std::mem::take(&mut self.before_search);
                self.query = query;
                self.select(selected);
                self.search();
                self.mode = Mode::List;
            }
            key => return self.move_selection(key),
        }
        Action::Redraw
    }

    fn detail_key(&mut self, key: Key) -> Action {
        match key {
            Key::Char('q') => return Action::Quit,
            Key::Char('?') => self.open_help(true),
            Key::Char('o') => self.sample_shown = !self.sample_shown,
            Key::Esc | Key::Enter => {
                self.mode = Mode::List;
                self.sample_shown = false;
                self.detail_scroll = Scroll::default();
            }
            // The text stays where it was read; the sample is never left open behind the list
            Key::Tab if self.docked => {
                self.mode = Mode::List;
                self.sample_shown = false;
            }
            key => return self.detail_scroll.key(key),
        }
        Action::Redraw
    }

    fn open_help(&mut self, from_detail: bool) {
        self.help_scroll = Scroll::default();
        self.mode = Mode::Help { from_detail };
    }

    fn move_selection(&mut self, key: Key) -> Action {
        let Some(position) = self.position() else {
            return Action::Nothing;
        };
        let last = self.visible.len() - 1;
        let page = self.list_height.max(1);
        let target = match key {
            Key::Up => position.saturating_sub(1),
            Key::Down => (position + 1).min(last),
            Key::PageUp => position.saturating_sub(page),
            Key::PageDown => (position + page).min(last),
            Key::Home => 0,
            Key::End => last,
            _ => return Action::Nothing,
        };
        if target == position {
            return Action::Nothing;
        }
        self.select(Some(self.visible[target]));
        Action::Redraw
    }

    /// Selects a row. The sample of the previous row does not stay open for the new one.
    fn select(&mut self, row: Option<usize>) {
        if row != self.selected {
            self.selected = row;
            self.sample_shown = false;
            self.detail_scroll = Scroll::default();
        }
    }

    /// Puts the rows in the order of `sort`. With `--top N` these are the first N rows of that
    /// order, the rows the report would show with the same `--sort`.
    fn reorder(&mut self) {
        self.arrange();
        self.select_visible();
    }

    /// Applies the query.
    fn search(&mut self) {
        self.filter();
        self.select_visible();
    }

    /// `ordered` and `visible` for the current report, order and query.
    fn arrange(&mut self) {
        self.ordered = self.summary.analiz.sirala(self.sort);
        self.ordered
            .truncate(self.summary.ayarlar.ilk.unwrap_or(usize::MAX));
        self.filter();
    }

    fn filter(&mut self) {
        let query = fold(&self.query);
        let rows = self.rows();
        self.visible = self
            .ordered
            .iter()
            .copied()
            .filter(|&row| query.is_empty() || matches(&rows[row], &query))
            .collect();
    }

    /// The same row stays selected if it is still visible; otherwise the first one is selected.
    fn select_visible(&mut self) {
        if self.position().is_none() {
            self.select(self.visible.first().copied());
        }
    }
}

/// The same group in another report: the pattern and the fingerprint are those the report groups
/// by, so `--location` decides whether a moved line is still the same place. Two groups can look
/// alike (two clusters whose patterns became equal): the one first seen at the same time is it.
fn find(rows: &[KalipSatiri], old: &KalipSatiri) -> Option<usize> {
    let same = |row: &KalipSatiri| row.kalip == old.kalip && row.parmak_izi == old.parmak_izi;
    rows.iter()
        .position(|row| same(row) && row.ilk == old.ilk)
        .or_else(|| rows.iter().position(same))
}

/// Does the row contain the query? Only what the interface shows without asking is searched, in
/// the form it is shown: the pattern, the exception class, the file with its line and the
/// function. The unmasked sample and the values of the variables are not: a match there would
/// reveal what is hidden.
fn matches(row: &KalipSatiri, query: &str) -> bool {
    let contains = |text: &str| fold(&gorunur(text)).contains(query);
    if contains(&lang::placeholders(&row.kalip)) {
        return true;
    }
    row.parmak_izi.as_ref().is_some_and(|fingerprint| {
        contains(&fingerprint.tam_sinif_metni())
            || fingerprint
                .konum_metni()
                .is_some_and(|text| contains(&text))
            || fingerprint.metot().is_some_and(contains)
    })
}

/// Text for comparison without case. Turkish has two pairs, `I`/`ı` and `İ`/`i`, and the case of
/// a word does not tell its language: all four are the same letter here, so `SİPARİŞ` finds
/// `sipariş` and `INVALID` finds `invalid`. Other letters stay apart: `s` is not `ş`.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(|letter| match letter {
            'İ' | 'ı' => 'i'.to_lowercase(),
            other => other.to_lowercase(),
        })
        .collect()
}
