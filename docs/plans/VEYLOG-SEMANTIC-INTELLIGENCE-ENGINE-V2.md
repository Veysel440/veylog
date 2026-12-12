# VEYLOG — Semantic Intelligence Engine V2: plan

**Dal:** `feat/semantic-intelligence-engine` · **Başlangıç:** `main` = `20bb5df`
(PR #3 birleşmesi) · **Tarih:** 12 Aralık 2026

Bu planı yapay zeka hazırladı. Paketler sırayla ilerler ve her paketin kendi kabul kapısı
vardır. Bir paket kapısını geçmeden sonraki pakete geçilmez.

## Durum

| Paket | Konu | Durum |
|---|---|---|
| 00 | Faz 01 kapanışı, PR #3 | **Tamam.** v1 toplu inceleme ve baseline kabulü (Veysel Tülü, 2026-12-12), PR #3 birleşti (`20bb5df`), birleşme sonrası CI başarılı |
| 02A | Semantic Code Protection | **Deneysel özellik olarak kabul edildi** (2026-12-12). `semantic_codes` varsayılan `false`. 9/9 hedef vaka 8/8 sırada geçiyor. Rapor: `docs/semantic-intelligence-phase-02a-report.md` |
| 02B | Structured Context Masking | **Deneysel olarak tamamlandı; kullanıcının değerlendirmesini bekliyor.** `structured_context` varsayılan `false`. 4/4 hedef vaka 8/8 sırada geçiyor; 02A ile birlikte 13 vaka. Rapor: `docs/semantic-intelligence-phase-02b-report.md` |
| 03 | Semantic Weighted Drain | Başlamadı |

## Değişmez kurallar

- MSRV 1.88, yeni runtime bağımlılığı yok, CLI sözleşmesi ve çıkış kodları aynı.
- v1 etiketleri, tarihsel fixture ve kabul edilmiş baseline değişmez.
- Deneysel algoritma, başarısı kanıtlanıp kullanıcı açıkça kabul etmeden varsayılan olmaz.
- Baseline yalnızca kullanıcının açık kabulüyle değişir; CI kapısı gevşetilmez.
- Yapay zeka veya dış API kullanılmaz; gerçek production logu kullanılmaz.
- Release, tag ve crates.io yayını kullanıcı onayı olmadan yapılmaz.

## Deney kipi ve baseline geçişi

Her paket kendi ayarıyla `drain::Settings` içinde kapalı başlar. Laboratuvar aday motoru ayrı
bir `#[ignore]` deney testinde 16 koşunun hepsinde kabul edilmiş baseline ile karşılaştırır.
Önceden geçen bir vaka bozulursa ya da yeni yanlış bölünme çıkarsa deney başarısız olur.
Varsayılana geçiş ayrı bir adımdır ve şunları gerektirir:

1. Paketin kabulü.
2. Ayarı açık olan yeni bir baseline adayı.
3. Kullanıcının açık kabulü.

## Paket 02A — varsayılana geçiş engelleri

Hiçbiri bu fazda yapılmayacak; geçiş kararı ayrıca verilecek.

1. **Maskeleme ayarı uyumsuzluğu:** `src/okuyucu.rs:394`, `src/okuyucu.rs:699` ve
   `src/rapor.rs:2510` ayardan bağımsız `mask` kullanıyor; ayarı izlemeleri gerekiyor.
2. **Performans:** deney kipinin maliyeti %5 eşiğinin üstünde (realistic +%27, kodlu iş yükü
   +%51 komut). Algılamanın kapsamlı yeniden tasarımı Faz 03 sonrasına bırakıldı.
3. **Teknik borç:** bilinen yanlış pozitif `User 404 Not Found`
   (`known_false_positive_user_404_not_found`).
4. **Baseline:** ayarı açık yeni bir baseline adayı ve onun ayrı kabulü.

**02B'ye bırakılanlar:** JSON içindeki `status` ve `error_code` alanları, access log durum
kodları (cl-032, cl-033).

## Paket 02B — Structured Context Masking (sonuç)

- **Ayar:** `drain::Settings::structured_context`, varsayılan `false`, 02A'dan bağımsız.
- **Hedef vakalar:** cl-021, cl-032, cl-033, ml-032; dördü de 16 koşunun hepsinde geçiyor.
  Önceden geçen vaka bozulmuyor, yeni yanlış birleşme yok, yanlış bölünme azalıyor.
- **Yöntem:**
  - Access log durumu (`"GET /x HTTP/1.1" 200`) ve boşluklu JSON'un olay alanları (`"rule":
    "required"`, sayısal `"status": 409`) 02A'nın guard'ıyla korunuyor.
  - Boşluksuz JSON nesnesi tek değişken token sayılıyor (P04); D044 gereği içine
    bakılmıyor.
- **Ayrıştırıcı güvenlik sınırları:** 32 düzey, 8 KiB; özyinelemesiz yapı denetimi.
- **O2 (bozuk JSON satırı):** düzeltilmedi; ham ayrıştırıcı denetiminde sabitlendi.
- **Varsayılana geçiş engelleri:** 02A'nınkiler aynen geçerli (maskeleme ayarı uyumsuzluğu,
  performans, baseline); ayrıntı raporun §16 ve §18'inde.

## Paket 03 — Semantic Weighted Drain (taslak)

- **Ayrı deneysel strateji:** legacy motor referans olarak kalır.
- **Token rolleri:** İngilizce ve Türkçe eylem/sonuç karşıtlıkları. Ağırlıklı benzerlik, katı
  guard'dan ayrı tutulur.
- **Kimlik ve uzun mesajlar:** kuyruk ve istisna kimliği, uzun mesaj koruması.
- **Hedef vakalar (14):** cl-013, 022, 023, 025, 027, 028, 046, 047, 048, 049, 052, 054, 056,
  057.
- **Doğrulama:**
  - Aday çıktısına bakılmadan etiketlenmiş, bağımsız yeni bir sentetik set.
  - A–E ablasyon matrisi.
