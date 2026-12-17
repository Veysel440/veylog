//! State of the interface: which rows are visible, which one is selected, which panel is open.
//!
//! Nothing here touches the terminal or the file. Rows are never copied: `visible` and
//! `selected` hold indices into `Ozet::analiz.satirlar`, so a key press only rearranges numbers.

use crate::lang;
use crate::rapor::{KalipSatiri, Ozet, Siralama, gorunur};

/// A key, already translated from the terminal's key event (`super::key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Esc,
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

pub struct App<'o> {
    pub summary: &'o Ozet,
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
    pub detail_scroll: Scroll,
    pub help_scroll: Scroll,
    /// Is the unmasked sample message shown? Never at the start, never after the row changes.
    pub sample_shown: bool,
}

impl<'o> App<'o> {
    pub fn new(summary: &'o Ozet) -> App<'o> {
        let mut app = App {
            summary,
            mode: Mode::List,
            sort: summary.ayarlar.siralama,
            query: String::new(),
            before_search: (String::new(), None),
            ordered: Vec::new(),
            visible: Vec::new(),
            selected: None,
            list_top: 0,
            list_height: 0,
            detail_scroll: Scroll::default(),
            help_scroll: Scroll::default(),
            sample_shown: false,
        };
        app.reorder();
        app
    }

    pub fn rows(&self) -> &'o [KalipSatiri] {
        &self.summary.analiz.satirlar
    }

    pub fn selected_row(&self) -> Option<&'o KalipSatiri> {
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
        self.ordered = self.summary.analiz.sirala(self.sort);
        self.ordered
            .truncate(self.summary.ayarlar.ilk.unwrap_or(usize::MAX));
        self.search();
    }

    /// Applies the query. The same row stays selected if it still matches; otherwise the first
    /// match is selected.
    fn search(&mut self) {
        let query = fold(&self.query);
        let rows = self.rows();
        self.visible = self
            .ordered
            .iter()
            .copied()
            .filter(|&row| query.is_empty() || matches(&rows[row], &query))
            .collect();
        if self.position().is_none() {
            self.select(self.visible.first().copied());
        }
    }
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
        contains(&fingerprint.sinif())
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
