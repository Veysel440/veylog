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
| 02B | Structured Context Masking | **Sürüyor** |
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

## Paket 02B — Structured Context Masking (taslak)

- **Hedef vakalar:** cl-032, cl-033, cl-021, ml-032.
- **JSON anlamsal alanları:** `event`, `action`, `rule`, `type`, `status`, `error_code`.
  - P04 koşulu: değişken JSON payload aynı olayı bölmemeli.
  - D044 için olay alanına göre bölme bir v2 adayı; v1 etiketleri değişmez.
- **Access log alanları:** yöntem ve durum kodu.
- **Ayrıştırıcı güvenlik sınırları:** derinlik, uzunluk ve anahtar sayısı.
- **O2 (bozuk JSON satırı):** yalnızca gerekiyorsa ve kapsamı açıkça sınırlanarak düzeltilir.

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
