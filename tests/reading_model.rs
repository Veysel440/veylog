//! `src/paralel.rs`deki iş parçacıklarının modeli: önden okuyan, işçiler ve ana iş parçacığı.
//!
//! Testler gerçek programı birkaç zamanlamayla dener. Burada küçük bir logda **bütün** zamanlamalar
//! gezilir: her adımda hangi iş parçacığının ilerlediği, parçanın nereden bölündüğü, okumanın ve
//! işçilerin hata verip vermediği. Denetlenen, programın kendisi değil elle yazılmış modelidir; adlar
//! programdakilerle aynıdır. `paralel.rs`deki kanallar değişirse model de değişmelidir. Modelin bilerek
//! bozulmuş halleri (`Kusur`) de denenir: denetim onları yakalamalıdır.
//!
//! Geri verilen tamponlar modelde yoktur: beklemeden alınıp verilirler. Yalnızca kendi iş
//! parçacığını ilgilendiren işler (okumak, ayrıştırmak) ardından gelen kanal işlemiyle tek adımdır.

use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kusur {
    Yok,
    /// Sonuçlar geldikleri sırayla katılır.
    SirasizKatma,
    /// Yoldaki parçalar sınırlanmaz.
    SinirsizYol,
    /// Çöken işçi bunu bildirmez.
    SessizCokus,
    /// Okuyan girdinin sonunu bildirmez.
    BildirilmeyenSon,
    /// Ana iş parçacığı biterken iş kanalını kapatmaz.
    AcikIsKanali,
    /// Ana iş parçacığı yarıda bırakırken okunan blokların kanalını kapatmaz.
    AcikBlokKanali,
}

#[derive(Clone, Copy)]
struct Olcek {
    isci: usize,
    /// Girdinin, ana iş parçacığının baştan kendi okuduğu parçadan sonraki blokları.
    blok: u8,
    /// Önden okunan en çok kaç blok bekler?
    kanal: usize,
    kusur: Kusur,
}

/// Bir parça: yola kaçıncı verildiği ve logdaki sırası.
type Parca = (u8, u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Blok {
    Veri,
    Hata,
    Son,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Okuyan {
    Okur(u8),
    SonuBildirir,
    Bitti,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Isci {
    KilitBekler,
    /// Kilit bundadır; kanal boşken kilidi bırakmadan bekler.
    IsBekler,
    Isler(Parca),
    Bitti,
}

/// Ana iş parçacığının sıradaki işi. `bas`: eldeki metnin başı biliniyor, bir işçiye verilebilir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Ana {
    Boler {
        bas: bool,
        bitti: bool,
    },
    /// Yoldakiler katılınca parçayı kendisi okur; `uzun`: satırın sonunu da kendisi arar.
    KendisiOkur {
        uzun: bool,
        sonraki: bool,
        bitti: bool,
    },
    SatirSonuArar,
    YoluSinirlar {
        bas: bool,
    },
    BlokAlir {
        bas: bool,
    },
    KalaniKatar,
    /// Yerel değişkenler ters sırayla düşer: sonuçlar, bloklar, işler.
    Kapatir {
        adim: u8,
        hata: bool,
    },
    Bekler {
        hata: bool,
    },
    Bitti,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Durum {
    okuyan: Okuyan,
    bloklar: VecDeque<Blok>,
    blok_kanali: bool,
    girdi_bitti: bool,
    isler: VecDeque<Parca>,
    is_kanali: bool,
    /// Sıralı: işçilerin hangisinin hangi durumda olduğu fark etmez.
    isciler: Vec<Isci>,
    /// `None`: işçi çöktü.
    sonuclar: VecDeque<Option<Parca>>,
    sonuc_kanali: bool,
    hazir: Vec<Parca>,
    ana: Ana,
    verilen: u8,
    katilan: u8,
    /// Metnin kaç parçası ayrıldı ve depoya katıldı?
    ayrilan: u8,
    depodaki: u8,
}

type Adimlar = Result<Vec<Durum>, &'static str>;

impl Durum {
    fn ilk(olcek: &Olcek) -> Durum {
        Durum {
            okuyan: Okuyan::Okur(olcek.blok),
            bloklar: VecDeque::new(),
            blok_kanali: true,
            girdi_bitti: false,
            isler: VecDeque::new(),
            is_kanali: true,
            isciler: vec![Isci::KilitBekler; olcek.isci],
            sonuclar: VecDeque::new(),
            sonuc_kanali: true,
            hazir: Vec::new(),
            ana: Ana::Boler {
                bas: false,
                bitti: false,
            },
            verilen: 0,
            katilan: 0,
            ayrilan: 0,
            depodaki: 0,
        }
    }

    fn ile(&self, degistir: impl FnOnce(&mut Durum)) -> Durum {
        let mut yeni = self.clone();
        degistir(&mut yeni);
        yeni
    }

    /// Bir iş parçacığının bir adımıyla varılan bütün durumlar.
    fn sonrakiler(&self, olcek: &Olcek) -> Adimlar {
        let mut hepsi = self.ana_adimi(olcek)?;
        self.okuyan_adimi(olcek, &mut hepsi);
        for no in 0..self.isciler.len() {
            self.isci_adimi(olcek, no, &mut hepsi);
        }
        for durum in &mut hepsi {
            durum.isciler.sort_unstable();
            durum.hazir.sort_unstable();
            if usize::from(durum.verilen - durum.katilan) > 2 * olcek.isci {
                return Err("yolda çok parça var");
            }
        }
        Ok(hepsi)
    }

    /// `OnOkuyan::doldur`
    fn okuyan_adimi(&self, olcek: &Olcek, hepsi: &mut Vec<Durum>) {
        if self.okuyan == Okuyan::Bitti {
            return;
        }
        if !self.blok_kanali {
            hepsi.push(self.ile(|d| d.okuyan = Okuyan::Bitti));
        } else if self.bloklar.len() < olcek.kanal {
            let mut gonder = |blok, sonra| {
                hepsi.push(self.ile(|d| {
                    d.bloklar.push_back(blok);
                    d.okuyan = sonra;
                }));
            };
            match self.okuyan {
                Okuyan::Okur(kalan) if kalan > 0 => {
                    gonder(Blok::Veri, Okuyan::Okur(kalan - 1));
                    gonder(Blok::Hata, Okuyan::SonuBildirir);
                }
                _ if olcek.kusur == Kusur::BildirilmeyenSon => {
                    hepsi.push(self.ile(|d| d.okuyan = Okuyan::Bitti));
                }
                _ => gonder(Blok::Son, Okuyan::Bitti),
            }
        }
    }

    /// `Isci::calis`
    fn isci_adimi(&self, olcek: &Olcek, no: usize, hepsi: &mut Vec<Durum>) {
        match self.isciler[no] {
            Isci::KilitBekler if !self.isciler.contains(&Isci::IsBekler) => {
                hepsi.push(self.ile(|d| d.isciler[no] = Isci::IsBekler));
            }
            Isci::IsBekler => {
                if let Some(&parca) = self.isler.front() {
                    hepsi.push(self.ile(|d| {
                        d.isler.pop_front();
                        d.isciler[no] = Isci::Isler(parca);
                    }));
                } else if !self.is_kanali {
                    hepsi.push(self.ile(|d| d.isciler[no] = Isci::Bitti));
                }
            }
            Isci::Isler(_) if !self.sonuc_kanali => {
                hepsi.push(self.ile(|d| d.isciler[no] = Isci::Bitti));
            }
            Isci::Isler(parca) => {
                hepsi.push(self.ile(|d| {
                    d.sonuclar.push_back(Some(parca));
                    d.isciler[no] = Isci::KilitBekler;
                }));
                hepsi.push(self.ile(|d| {
                    if olcek.kusur != Kusur::SessizCokus {
                        d.sonuclar.push_back(None);
                    }
                    d.isciler[no] = Isci::Bitti;
                }));
            }
            Isci::KilitBekler | Isci::Bitti => {}
        }
    }

    /// `Yolda::sonraki` ve `Katan::kat`: sıradaki sonuç hazırsa katılır, değilse bir sonuç beklenir.
    fn siradakini_kat(&self, olcek: &Olcek) -> Adimlar {
        let sirasiz = olcek.kusur == Kusur::SirasizKatma;
        let yer = (self.hazir.iter()).position(|&(no, _)| sirasiz || no == self.katilan + 1);
        if let Some(yer) = yer {
            let mut yeni = self.clone();
            let (_, sira) = yeni.hazir.remove(yer);
            yeni.katilan += 1;
            yeni.katildi(sira)?;
            return Ok(vec![yeni]);
        }
        match self.sonuclar.front() {
            Some(&sonuc) => Ok(vec![self.ile(|d| {
                d.sonuclar.pop_front();
                match sonuc {
                    Some(parca) => d.hazir.push(parca),
                    None => {
                        d.ana = Ana::Kapatir {
                            adim: 0,
                            hata: true,
                        }
                    }
                }
            })]),
            None if self.isciler.iter().all(|isci| *isci == Isci::Bitti) => {
                Err("bütün işçiler bitti, sonuç gelmedi")
            }
            None => Ok(Vec::new()),
        }
    }

    fn katildi(&mut self, sira: u8) -> Result<(), &'static str> {
        self.depodaki += 1;
        (sira == self.depodaki)
            .then_some(())
            .ok_or("kayıtlar logdaki sırayla katılmadı")
    }

    /// `OnOkuyan::fill_buf`: sıradaki blok; `None` ise beklenir.
    fn blok_al(&self) -> Result<Option<(Blok, Durum)>, &'static str> {
        if self.girdi_bitti {
            return Ok(Some((Blok::Son, self.clone())));
        }
        let Some(&blok) = self.bloklar.front() else {
            return match self.okuyan {
                Okuyan::Bitti => Err("okuyan bitti, girdinin sonunu bildirmedi"),
                _ => Ok(None),
            };
        };
        let yeni = self.ile(|d| {
            d.bloklar.pop_front();
            d.girdi_bitti = blok == Blok::Son;
        });
        Ok(Some((blok, yeni)))
    }

    /// `oku_ile`nin döngüsü
    fn ana_adimi(&self, olcek: &Olcek) -> Adimlar {
        let gec = |ana| self.ile(|d| d.ana = ana);
        let yol_bos = self.katilan == self.verilen;
        Ok(match self.ana {
            Ana::Boler { bas, bitti } => {
                let mut hepsi = Vec::new();
                for sonraki in if bitti {
                    vec![false]
                } else {
                    vec![false, true]
                } {
                    hepsi.push(if bas {
                        self.ile(|d| {
                            d.verilen += 1;
                            d.ayrilan += 1;
                            d.isler.push_back((d.verilen, d.ayrilan));
                            d.ana = if bitti {
                                Ana::KalaniKatar
                            } else {
                                Ana::YoluSinirlar { bas: sonraki }
                            };
                        })
                    } else {
                        gec(Ana::KendisiOkur {
                            uzun: false,
                            sonraki,
                            bitti,
                        })
                    });
                }
                if !bitti {
                    // Metinde tam bir satır yok
                    hepsi.push(gec(Ana::KendisiOkur {
                        uzun: true,
                        sonraki: false,
                        bitti,
                    }));
                }
                hepsi
            }
            Ana::KendisiOkur { .. } if !yol_bos => self.siradakini_kat(olcek)?,
            Ana::KendisiOkur { uzun: true, .. } => vec![gec(Ana::SatirSonuArar)],
            Ana::KendisiOkur { sonraki, bitti, .. } => {
                let mut yeni = gec(if bitti {
                    Ana::KalaniKatar
                } else {
                    Ana::YoluSinirlar { bas: sonraki }
                });
                yeni.ayrilan += 1;
                yeni.katildi(yeni.ayrilan)?;
                vec![yeni]
            }
            Ana::SatirSonuArar => {
                let Some((blok, mut yeni)) = self.blok_al()? else {
                    return Ok(Vec::new());
                };
                if blok == Blok::Hata {
                    yeni.ana = Ana::Kapatir {
                        adim: 0,
                        hata: true,
                    };
                    return Ok(vec![yeni]);
                }
                let mut bulundu = yeni.clone();
                bulundu.ayrilan += 1;
                bulundu.katildi(bulundu.ayrilan)?;
                bulundu.ana = Ana::YoluSinirlar { bas: false };
                match blok {
                    // Satır bu blokta da bitmeyebilir
                    Blok::Veri => vec![yeni, bulundu],
                    _ => vec![bulundu],
                }
            }
            Ana::YoluSinirlar { bas } => {
                let dolu = usize::from(self.verilen - self.katilan) >= 2 * olcek.isci;
                if dolu && olcek.kusur != Kusur::SinirsizYol {
                    self.siradakini_kat(olcek)?
                } else {
                    vec![gec(Ana::BlokAlir { bas })]
                }
            }
            Ana::BlokAlir { bas } => match self.blok_al()? {
                None => Vec::new(),
                Some((blok, mut yeni)) => {
                    yeni.ana = match blok {
                        Blok::Hata => Ana::Kapatir {
                            adim: 0,
                            hata: true,
                        },
                        _ => Ana::Boler {
                            bas,
                            bitti: blok == Blok::Son,
                        },
                    };
                    vec![yeni]
                }
            },
            Ana::KalaniKatar if !yol_bos => self.siradakini_kat(olcek)?,
            Ana::KalaniKatar => vec![gec(Ana::Kapatir {
                adim: 0,
                hata: false,
            })],
            Ana::Kapatir { adim, hata } => vec![self.ile(|d| {
                match adim {
                    0 => {
                        d.sonuc_kanali = false;
                        d.sonuclar.clear();
                    }
                    1 if olcek.kusur != Kusur::AcikBlokKanali => {
                        d.blok_kanali = false;
                        d.bloklar.clear();
                    }
                    2 if olcek.kusur != Kusur::AcikIsKanali => d.is_kanali = false,
                    _ => {}
                }
                d.ana = if adim < 2 {
                    Ana::Kapatir {
                        adim: adim + 1,
                        hata,
                    }
                } else {
                    Ana::Bekler { hata }
                };
            })],
            // `thread::scope` bütün iş parçacıklarını bekler
            Ana::Bekler { hata } => {
                let bitti = self.okuyan == Okuyan::Bitti
                    && self.isciler.iter().all(|isci| *isci == Isci::Bitti);
                if !bitti {
                    return Ok(Vec::new());
                }
                if !hata && !(self.girdi_bitti && self.depodaki == self.ayrilan) {
                    return Err("log eksik okundu");
                }
                vec![gec(Ana::Bitti)]
            }
            Ana::Bitti => Vec::new(),
        })
    }
}

/// Bütün durumları gezer; kaç tane oldukları ya da bulunan ilk kusur.
fn denetle(olcek: Olcek) -> Result<usize, &'static str> {
    // Değer: durum hâlâ gezilen yolun üstünde mi? Yolun üstündekine dönmek sonsuz bir döngüdür.
    let mut gorulen: HashMap<Durum, bool> = HashMap::new();
    let ilk = Durum::ilk(&olcek);
    let mut yol = vec![(ilk.clone(), ilk.sonrakiler(&olcek)?)];
    gorulen.insert(ilk, true);
    while let Some((_, kalan)) = yol.last_mut() {
        let Some(yeni) = kalan.pop() else {
            let (durum, _) = yol.pop().expect("yol boş değil");
            gorulen.insert(durum, false);
            continue;
        };
        match gorulen.get(&yeni) {
            Some(true) => return Err("iş bitmeden aynı duruma dönüldü"),
            Some(false) => {}
            None => {
                let sonra = yeni.sonrakiler(&olcek)?;
                if sonra.is_empty() && yeni.ana != Ana::Bitti {
                    return Err("kilitlenme: hiçbir iş parçacığı ilerleyemiyor");
                }
                gorulen.insert(yeni.clone(), true);
                yol.push((yeni, sonra));
            }
        }
    }
    Ok(gorulen.len())
}

/// Her zamanlamada: program biter, kayıtlar logdaki sırayla ve birer kez katılır, yolda işçi sayısının iki
/// katından çok parça olmaz; okuma hatası ve çöken işçi de programı bekletmez.
#[test]
fn her_zamanlamada_biter_ve_sirayi_korur() {
    for (isci, blok, kanal) in [(2, 6, 1), (2, 4, 2), (3, 4, 1)] {
        let olcek = Olcek {
            isci,
            blok,
            kanal,
            kusur: Kusur::Yok,
        };
        let durum =
            denetle(olcek).unwrap_or_else(|hata| panic!("{isci} işçi, {blok} blok: {hata}"));
        println!("{isci} işçi, {blok} blok, kanal {kanal}: {durum} durum");
    }
}

#[test]
fn bozulmus_modeller_yakalanir() {
    for (kusur, beklenen) in [
        (Kusur::SirasizKatma, "sırayla katılmadı"),
        (Kusur::SinirsizYol, "yolda çok parça"),
        (Kusur::SessizCokus, "kilitlenme"),
        (Kusur::BildirilmeyenSon, "sonunu bildirmedi"),
        (Kusur::AcikIsKanali, "kilitlenme"),
        (Kusur::AcikBlokKanali, "kilitlenme"),
    ] {
        let hata = denetle(Olcek {
            isci: 2,
            blok: 6,
            kanal: 1,
            kusur,
        });
        assert!(
            hata.is_err_and(|hata| hata.contains(beklenen)),
            "{kusur:?}: {hata:?}"
        );
    }
}
