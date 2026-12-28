"""The stability test: both versions watch a growing log for a long time (docs/CLOUD-TEST-MIMARISI.md).

A writer adds the same records to two files, one for each version, at a fixed rate. On the way
the files are rotated and truncated, lines are written in halves, times go backwards, bytes are
not valid UTF-8, and once a minute an error comes that was never seen before. Measured: memory
over time, CPU for each quarter, how long a new error takes to appear, and whether every record
written is counted.
"""
import os
import random
import re
import subprocess
import threading
import time

MB = 1_000_000
ARALIK = 1  # `--interval`, seconds
SAYFA = os.sysconf("SC_PAGE_SIZE") if hasattr(os, "sysconf") else 4096
TIK = os.sysconf("SC_CLK_TCK") if hasattr(os, "sysconf") else 100
SESLI, SESSIZ = "aeiou", "bcdfgklmnprstvyz"


def kelime(n):
    """A word of letters only, another one for each number below 512,000."""
    harfler = []
    for _ in range(3):
        n, hece = divmod(n, 80)
        harfler += [SESSIZ[hece // 5], SESLI[hece % 5]]
    return "".join(harfler)


def zaman(saniye):
    return time.strftime("%Y-%m-%d %H:%M:%S", time.gmtime(1_767_225_600 + saniye))


class Izlenen:
    """One version watching its own file."""

    def __init__(self, surum, program, yol):
        self.surum, self.yol = surum, yol
        self.dosya = open(yol, "ab", buffering=0)
        self.surec = subprocess.Popen(
            [program, "--watch", "--interval", f"{ARALIK}s", "--all", yol],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.gorulen, self.kayit, self.cizim = {}, 0, 0
        self.egri, self.cpu = [], []
        self.okuyan = threading.Thread(target=self._oku, daemon=True)
        self.okuyan.start()

    def _oku(self):
        # Every drawing is read as it comes: which new errors are in it, how many records
        for satir in self.surec.stdout:
            if b" CRITICAL " in satir:
                yeni = re.search(rb"Yeni(\w+) servisi", satir)
                if yeni:
                    self.gorulen.setdefault(yeni[1].decode(), time.monotonic())
            elif satir.startswith(b"  Records "):
                self.kayit = int(satir.split(b":")[1])
                self.cizim += 1

    def olc(self, gecen):
        with open(f"/proc/{self.surec.pid}/statm") as dosya:
            rss = int(dosya.read().split()[1]) * SAYFA / MB
        with open(f"/proc/{self.surec.pid}/stat") as dosya:
            alan = dosya.read().rsplit(")", 1)[1].split()
        self.egri.append([round(gecen, 1), round(rss, 2)])
        self.cpu.append((gecen, (int(alan[11]) + int(alan[12])) / TIK))

    def yaz(self, veri):
        self.dosya.write(veri)

    def dondur(self):
        self.dosya.close()
        os.replace(self.yol, self.yol + ".1")
        self.dosya = open(self.yol, "ab", buffering=0)

    def kisalt(self):
        os.truncate(self.yol, 0)

    def bitir(self):
        if self.surec.poll() is None:
            self.surec.kill()
        self.surec.wait()
        self.okuyan.join(timeout=10)
        self.dosya.close()


def saniyelik(r, sayi, saniye):
    """One second of records."""
    satirlar = []
    for _ in range(sayi):
        # One in fifty is up to 90 seconds late
        an = saniye - (r.randrange(90) if r.randrange(50) == 0 else 0)
        kalip = min(r.randrange(60), r.randrange(60))
        seviye = ("INFO", "INFO", "DEBUG", "WARNING", "ERROR")[kalip % 5]
        mesaj = (f"[{zaman(an)}] local.{seviye}: {kelime(kalip * 7 + 1)} {kelime(kalip * 7 + 2)} "
                 f"{kelime(kalip * 7 + 3)} kayit {r.randrange(1_000_000)}")
        if seviye == "ERROR":
            mesaj += (f' {{"exception":"[object] (RuntimeException(code: 0): x at /var/www/shop/app/'
                      f'S{kalip}.php:{10 + kalip})\n[stacktrace]\n#0 {{main}}\n"}}')
        satirlar.append(mesaj.encode())
        if r.randrange(1000) == 0:
            satirlar.append(b"\xff\xfe yarim kalan bir devam satiri")
    return b"\n".join(satirlar) + b"\n"


def calistir(programlar, klasor, dakika, hiz, kalan):
    """The figures of both versions; `kalan()` raises when the time of the whole run is over."""
    sure, r = dakika * 60, random.Random(20261228)
    izlenenler = [Izlenen(surum, program, f"{klasor}/izle-{surum}.log")
                  for surum, program in programlar.items()]
    beklenen, yazilan, olaylar = {}, 0, 0
    # Eight rotations and truncations in turn, evenly over the time
    olay_ani = [sure * (i + 1) // 9 for i in range(8)]
    try:
        bas = time.monotonic()
        for saniye in range(sure):
            kalan()
            veri = saniyelik(r, hiz, saniye)
            yazilan += hiz
            if saniye % 60 == 30:
                # Nothing in common with the others, so that each has a row of its own
                n = saniye // 60
                ad = kelime(100_000 + n)
                kuyruk = " ".join(kelime(200_000 + n * 10 + i) for i in range(2 + n % 5))
                veri += f"[{zaman(saniye)}] local.CRITICAL: Yeni{ad} servisi {kuyruk}\n".encode()
                yazilan += 1
                beklenen[ad] = time.monotonic()
            if saniye % 20 == 10:
                # Two writes, the first one ends in the middle of a line
                orta = len(veri) - 25
                for izlenen in izlenenler:
                    izlenen.yaz(veri[:orta])
                time.sleep(0.2)
                veri = veri[orta:]
            for izlenen in izlenenler:
                izlenen.yaz(veri)
            if olay_ani and saniye >= olay_ani[0]:
                # What is written just before a truncation is lost to every reader; the test is
                # about what happens after it
                olay_ani.pop(0)
                time.sleep(4 * ARALIK)
                for izlenen in izlenenler:
                    izlenen.dondur() if olaylar % 2 == 0 else izlenen.kisalt()
                time.sleep(4 * ARALIK)
                olaylar += 1
            if saniye % 10 == 0:
                for izlenen in izlenenler:
                    if izlenen.surec.poll() is not None:
                        raise RuntimeError(f"{izlenen.surum} {izlenen.surec.returncode} koduyla bitti")
                    izlenen.olc(time.monotonic() - bas)
            time.sleep(max(0.0, bas + saniye + 1 + 8 * ARALIK * olaylar - time.monotonic()))
        # Quiet: the last record is complete too
        time.sleep(6 * ARALIK)
        for izlenen in izlenenler:
            izlenen.olc(time.monotonic() - bas)
    finally:
        for izlenen in izlenenler:
            izlenen.bitir()
    return [ozetle(izlenen, dakika, hiz, yazilan, beklenen, olaylar) for izlenen in izlenenler]


def ozetle(izlenen, dakika, hiz, yazilan, beklenen, olaylar):
    son = izlenen.cpu[-1][0]
    ceyrekler, onceki = [], 0.0
    for i in range(1, 5):
        cpu = next(c for t, c in izlenen.cpu if t >= son * i / 4)
        ceyrekler.append([f"ceyrek{i}", round(cpu - onceki, 2)])
        onceki = cpu
    gecikmeler = sorted(max(0.0, izlenen.gorulen[ad] - an) for ad, an in beklenen.items()
                        if ad in izlenen.gorulen)
    # Growth after the first quarter: the start fills caches and tables once
    sonra = [(t, mb) for t, mb in izlenen.egri if t >= son / 4]
    ort_t = sum(t for t, _ in sonra) / len(sonra)
    ort_mb = sum(mb for _, mb in sonra) / len(sonra)
    egim = (sum((t - ort_t) * (mb - ort_mb) for t, mb in sonra)
            / sum((t - ort_t) ** 2 for t, _ in sonra))
    adim = max(1, len(izlenen.egri) // 60)
    return {
        "surum": izlenen.surum, "dakika": dakika, "hiz": hiz, "yazilan": yazilan,
        "sayilan": izlenen.kayit, "cizim": izlenen.cizim, "olay": olaylar,
        "yeni_hata": len(beklenen), "gorulen_hata": len(gecikmeler),
        "gecikme_ortanca_sn": round(gecikmeler[len(gecikmeler) // 2], 2) if gecikmeler else 0,
        "gecikme_en_cok_sn": round(gecikmeler[-1], 2) if gecikmeler else 0,
        "cpu_ceyrek": ceyrekler, "tepe_rss_mb": max(mb for _, mb in izlenen.egri),
        "son_rss_mb": izlenen.egri[-1][1],
        "artis_mb_saat": round(max(0.0, egim * 3600), 3),
        "bellek_egrisi": izlenen.egri[::adim][:99],
    }
