#!/usr/bin/env python3
"""Runs one cloud test and publishes its results (docs/CLOUD-TEST-MIMARISI.md).

    python3 kos.py RUN_ID PROFIL TEST_SHA TABAN_SHA
    python3 kos.py --istek      # the same four, from the message of the checked out commit

Runs only on a remote Linux machine. Builds both commits with the same toolchain, measures them
in turn on the same synthetic input, and pushes only measurements to the `bulut-sonuclari`
branch: first results.json, environment.json and summary.md, then status.json, which holds the
hashes of the others. Without a status.json saying COMPLETED there is no result.
"""
import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time

import benzerler
import gercek
import kararlilik
import magaza

BURASI = os.path.dirname(os.path.abspath(__file__))
DAL = "bulut-sonuclari"
DEPO = "Veysel440/veylog"
TOHUM = 20261227
MB = 1_000_000
CALISMA = "/tmp/veylog-bulut"
EGRI = 4000


class SureDoldu(Exception):
    pass


def simdi():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def git(*args, girdi=None, ortam=None):
    return subprocess.run(
        ["git", *args], input=girdi, check=True, capture_output=True, text=True,
        env={**os.environ, **(ortam or {})}).stdout.strip()


def yayinla(run_id, dosyalar, mesaj):
    """Adds the files under RUN_ID on the results branch, without touching the working tree."""
    for deneme in range(6):
        try:
            try:
                git("fetch", "-q", "origin", f"+refs/heads/{DAL}:refs/remotes/origin/{DAL}")
                ust = git("rev-parse", f"refs/remotes/origin/{DAL}")
            except subprocess.CalledProcessError:
                ust = None
            dizin = {"GIT_INDEX_FILE": os.path.join(CALISMA, "sonuc-dizini")}
            if os.path.exists(dizin["GIT_INDEX_FILE"]):
                os.remove(dizin["GIT_INDEX_FILE"])
            git("read-tree", *([ust] if ust else ["--empty"]), ortam=dizin)
            for ad, metin in dosyalar.items():
                nesne = git("hash-object", "-w", "--stdin", girdi=metin)
                git("update-index", "--add", "--cacheinfo", f"100644,{nesne},{run_id}/{ad}",
                    ortam=dizin)
            agac = git("write-tree", ortam=dizin)
            commit = git("commit-tree", agac, *(["-p", ust] if ust else []), "-m", mesaj)
            git("push", "-q", "origin", f"{commit}:refs/heads/{DAL}")
            return
        except subprocess.CalledProcessError as hata:
            print(f"yayin denemesi {deneme + 1}: {hata.stderr.strip()[-300:]}", flush=True)
            if deneme == 5:
                raise
            time.sleep(2 ** deneme * 2)


def json_metni(veri):
    return json.dumps(veri, ensure_ascii=False, indent=1, sort_keys=True) + "\n"


def callgrind_oku(satirlar, kok):
    """Instructions of a callgrind file by source line, file and function, callees left out. Code
    that was inlined counts for the file and line it was written in. With the cache and branch
    simulation on, also the total of each event and the functions behind the first level cache
    misses and the mispredicted branches."""
    adlar, dosya, islev, satir, cagri = {}, "?", "?", 0, False
    olaylar, beklenen, olay_toplami = [], None, []
    toplam = {"satirlar": {}, "dosyalar": {}, "islevler": {}, "onbellek": {}, "dallar": {}}
    iskalar = {"onbellek": ("I1mr", "D1mr", "D1mw"), "dallar": ("Bcm", "Bim")}

    def ad(tur, metin):
        no, _, yazi = metin.partition(" ")
        if not no.startswith("("):
            return metin
        if yazi:
            adlar[tur, no] = yazi
        return adlar.get((tur, no), "?")

    def kisalt(yol):
        if yol.startswith(kok + "/"):
            return yol[len(kok) + 1:]
        for kalip in (r"/registry/src/[^/]+/(.*)", r"/(library/.*)"):
            if eslesme := re.search(kalip, yol):
                return eslesme[1]
        return os.path.basename(yol)

    for ham in satirlar:
        ham = ham.rstrip("\n")
        if eslesme := re.match(r"(fl|fi|fe|fn|cfn|cfi|cfl|ob|cob)=(.*)", ham):
            tur, metin = eslesme.groups()
            yazi = ad({"n": "fn", "b": "ob"}.get(tur[-1], "fl"), metin)
            if tur in ("fl", "fi", "fe"):
                dosya = kisalt(yazi)
            elif tur == "fn":
                islev = yazi
        elif ham.startswith("calls="):
            cagri = True
        elif ham.startswith("totals:"):
            beklenen = [int(n) for n in ham.split()[1:]]
        elif ham.startswith("events:"):
            olaylar = ham.split()[1:]
            olay_toplami = [0] * len(olaylar)
        elif eslesme := re.match(r"([+-]?\d+|\*)((?: \d+)*)$", ham):
            # Zeros at the end of a line are left out
            yer, sayilar = eslesme[1], [int(n) for n in eslesme[2].split()]
            sayi = sayilar[0] if sayilar else 0
            satir = satir if yer == "*" else satir + int(yer) if yer[0] in "+-" else int(yer)
            if not cagri:
                for tur, anahtar in (("satirlar", f"{dosya}:{satir}"), ("dosyalar", dosya),
                                     ("islevler", islev)):
                    toplam[tur][anahtar] = toplam[tur].get(anahtar, 0) + sayi
                for i, n in enumerate(sayilar):
                    olay_toplami[i] += n
                for tur, adlari in iskalar.items():
                    if iska := sum(n for olay, n in zip(olaylar, sayilar) if olay in adlari):
                        toplam[tur][islev] = toplam[tur].get(islev, 0) + iska
            cagri = False
    # The file has its own total: a line read wrongly would show here
    if not olaylar or olay_toplami != beklenen + [0] * (len(olaylar) - len(beklenen)):
        raise RuntimeError("callgrind dosyasının toplamı tutmuyor")
    return {"olaylar": [list(cift) for cift in zip(olaylar, olay_toplami)],
            **{tur: [[ad[-160:], sayi] for ad, sayi in
                     sorted(hepsi.items(), key=lambda x: -x[1])[:90]]
               for tur, hepsi in toplam.items()}}


class Olcum:
    """A veylog process: time, CPU, peak memory and how the memory grew."""

    def __init__(self, program, secenekler, girdi, cikti):
        self.egri = []
        self.hwm_kb = 0
        self.bas = time.monotonic()
        self.surec = subprocess.Popen(
            [program, *secenekler], stdin=girdi, stdout=cikti, stderr=subprocess.DEVNULL)
        self.bitti = threading.Event()
        self.izleyen = threading.Thread(target=self._izle, daemon=True)
        self.izleyen.start()

    def _izle(self):
        # The peak is the kernel's own (VmHWM), so a jump between two readings is not lost;
        # only what happens in the last 20 ms can be
        yol = f"/proc/{self.surec.pid}/status"
        sayac, adim = 0, 1
        while not self.bitti.wait(0.02):
            try:
                with open(yol) as dosya:
                    metin = dosya.read()
            except OSError:
                return
            hwm = re.search(r"VmHWM:\s+(\d+)", metin)
            rss = re.search(r"VmRSS:\s+(\d+)", metin)
            if hwm and rss:
                self.hwm_kb = max(self.hwm_kb, int(hwm[1]))
                if sayac % adim == 0:
                    self.egri.append((time.monotonic() - self.bas, int(rss[1])))
                    if len(self.egri) > EGRI:
                        # Half as many points, half as often from now on: evenly spaced
                        self.egri, adim, sayac = self.egri[::2], adim * 2, 0
                sayac += 1

    def bekle(self, sinir_sn):
        """The figures once the process ends; `SureDoldu` if it takes longer than this."""
        while True:
            pid, durum, kaynak = os.wait4(self.surec.pid, os.WNOHANG)
            if pid:
                break
            if time.monotonic() - self.bas > sinir_sn:
                self.surec.kill()
                os.wait4(self.surec.pid, 0)
                self.surec.returncode = -9
                self.bitti.set()
                raise SureDoldu()
            time.sleep(0.01)
        sure = time.monotonic() - self.bas
        self.surec.returncode = os.waitstatus_to_exitcode(durum)
        self.bitti.set()
        self.izleyen.join()
        if self.surec.returncode != 0:
            raise RuntimeError(f"{self.surec.args[0]}: {self.surec.returncode} koduyla bitti")
        adim = max(1, len(self.egri) // 40)
        return {
            "sure_sn": round(sure, 4),
            "cpu_sn": round(kaynak.ru_utime + kaynak.ru_stime, 4),
            "tepe_rss_mb": round(self.hwm_kb * 1024 / MB, 2),
            "bellek_egrisi": [[round(t, 2), round(kb * 1024 / MB, 1)]
                              for t, kb in self.egri[::adim]],
        }


class Kosu:
    def __init__(self, run_id, profil, test, taban, betik):
        self.run_id, self.profil = run_id, profil
        self.surumler = {"taban": taban, "test": test}
        with open(os.path.join(BURASI, "profiller.json")) as dosya:
            self.plan = json.load(dosya)[profil]
        self.betik_sha = betik
        # The results commits carry the project's own author, not the machine's default identity
        ad, posta = git("log", "-1", "--format=%an%n%ae", self.betik_sha).split("\n")
        for rol in ("AUTHOR", "COMMITTER"):
            os.environ[f"GIT_{rol}_NAME"], os.environ[f"GIT_{rol}_EMAIL"] = ad, posta
        self.basladi = simdi()
        self.son = time.monotonic() + self.plan["sure_dk"] * 60
        self.programlar = {}
        self.sonuc = {"hacim": [], "talimat": [], "iz": [], "dogruluk": [], "diger": [],
                      "kararlilik": [], "yerlesim": [], "ornekleme": [], "benzer": [],
                      "laravel": [], "testler": []}
        self.derleme = {}

    def kalan(self):
        kalan = self.son - time.monotonic()
        if kalan <= 0:
            raise SureDoldu()
        return kalan

    def durum(self, durum, **ek):
        return {
            "sema": 1, "run_id": self.run_id, "depo": DEPO, "profil": self.profil,
            "test_sha": self.surumler["test"], "taban_sha": self.surumler["taban"],
            "betik_sha": self.betik_sha, "basladi": self.basladi, "durum": durum,
            "kosu": os.environ.get("GITHUB_RUN_ID"), **ek}

    def derle(self):
        subprocess.run(["rustc", "-O", "--edition", "2024", f"{BURASI}/uretec.rs", "-o",
                        f"{CALISMA}/uretec"], check=True)
        for ad, sha in self.surumler.items():
            git("fetch", "-q", "origin", sha)
            kaynak = f"{CALISMA}/{ad}"
            git("worktree", "add", "-f", "--detach", kaynak, sha)
            bas = time.monotonic()
            # Names and lines for `iz`; the code itself is the same
            ek = {"CARGO_PROFILE_RELEASE_STRIP": "none",
                  "CARGO_PROFILE_RELEASE_DEBUG": "line-tables-only"} if self.plan.get("iz") else {}
            subprocess.run(["cargo", "build", "--release", "--locked", "--quiet"], cwd=kaynak,
                           check=True, timeout=self.kalan(), env={**os.environ, **ek})
            self.derleme[ad] = round(time.monotonic() - bas, 1)
            self.programlar[ad] = f"{CALISMA}/veylog-{ad}"
            shutil.copy(f"{kaynak}/target/release/veylog", self.programlar[ad])

    def uretec(self, *args, cikti):
        return subprocess.Popen([f"{CALISMA}/uretec", *map(str, args)], stdout=cikti,
                                stderr=subprocess.PIPE, text=True)

    def hacim(self):
        for is_ in self.plan["hacim"]:
            args = ("hacim", is_["tur"], is_["mb"] * MB, TOHUM)
            # What the generator costs on its own
            bas = time.monotonic()
            gercek = json.loads(self.uretec(*args, cikti=subprocess.DEVNULL).communicate()[1])
            uretim = round(time.monotonic() - bas, 4)
            for kaynak in is_["kaynak"]:
                yol = f"{CALISMA}/hacim.log"
                if kaynak == "disk":
                    if shutil.disk_usage(CALISMA).free < 3 * is_["mb"] * MB:
                        raise RuntimeError("diskte yeterli yer yok")
                    with open(yol, "wb") as dosya:
                        self.uretec(*args, cikti=dosya).communicate()
                for tekrar in range(is_["tekrar"]):
                    # In turns, and the other one first each time: drift hits both alike
                    sira = ["taban", "test"][:: 1 if tekrar % 2 == 0 else -1]
                    for surum in sira:
                        self.sonuc["hacim"].append({
                            "surum": surum, "tur": is_["tur"], "mb": is_["mb"],
                            "kaynak": kaynak, "tekrar": tekrar + 1, "uretim_sn": uretim,
                            **self.bir_hacim(surum, args, kaynak, yol, gercek)})
                        print(json.dumps({k: v for k, v in self.sonuc["hacim"][-1].items()
                                          if k != "bellek_egrisi"}), flush=True)
                if kaynak == "disk":
                    os.remove(yol)

    def iz(self):
        """Where the instructions, the cache misses and the mispredicted branches go. The misses
        come from callgrind's model of the machine's caches, not from its counters."""
        yol, cikti = f"{CALISMA}/iz.log", f"{CALISMA}/iz.callgrind"
        for is_ in self.plan.get("iz", []):
            with open(yol, "wb") as dosya:
                self.uretec("hacim", is_["tur"], is_["mb"] * MB, TOHUM, cikti=dosya).communicate()
            for surum, program in self.programlar.items():
                subprocess.run(
                    ["valgrind", "--tool=callgrind", "--cache-sim=yes", "--branch-sim=yes",
                     f"--callgrind-out-file={cikti}", program, "--format", "json", "--all", yol],
                    check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                    timeout=self.kalan())
                with open(cikti, encoding="utf-8", errors="replace") as dosya:
                    self.sonuc["iz"].append(
                        {"surum": surum, **is_, **callgrind_oku(dosya, f"{CALISMA}/{surum}")})
                os.remove(cikti)
            os.remove(yol)

    def ornekleme(self):
        """In which function the time goes: `perf` looks at the running program a thousand times a
        second. By the clock, because the machine's own counters are closed to a virtual one."""
        isler = self.plan.get("ornekleme", [])
        if not isler:
            return
        surum_adi = os.uname().release
        for komut in (["apt-get", "update", "-qq"],
                      ["apt-get", "install", "-y", "-qq", f"linux-tools-{surum_adi}"],
                      ["sysctl", "-q", "kernel.perf_event_paranoid=-1"]):
            subprocess.run(["sudo", *komut], check=True, stdout=subprocess.DEVNULL,
                           timeout=self.kalan())
        yol, veri = f"{CALISMA}/ornek.log", f"{CALISMA}/ornek.perf"
        for is_ in isler:
            with open(yol, "wb") as dosya:
                self.uretec("hacim", is_["tur"], is_["mb"] * MB, TOHUM, cikti=dosya).communicate()
            sayilar = {surum: {} for surum in self.programlar}
            for tekrar in range(is_["tekrar"]):
                sira = list(self.programlar.items())
                for surum, program in sira if tekrar % 2 == 0 else reversed(sira):
                    subprocess.run(
                        ["perf", "record", "-q", "-e", "cpu-clock", "-F", "1000", "-o", veri, "--",
                         program, "--format", "json", "--all", yol], check=True,
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=self.kalan())
                    satirlar = subprocess.run(
                        ["perf", "script", "-i", veri, "-F", "ip,sym", "--no-inline"], check=True,
                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                        errors="replace", timeout=self.kalan()).stdout.splitlines()
                    for satir in satirlar:
                        if parcalar := satir.split(None, 1):
                            ad = parcalar[1].strip()[-160:] if len(parcalar) > 1 else "?"
                            sayilar[surum][ad] = sayilar[surum].get(ad, 0) + 1
                    os.remove(veri)
            for surum, hepsi in sayilar.items():
                self.sonuc["ornekleme"].append({
                    "surum": surum, **is_, "ornek": sum(hepsi.values()),
                    "islevler": [list(cift) for cift in
                                 sorted(hepsi.items(), key=lambda x: -x[1])[:90]]})
            os.remove(yol)

    def talimat(self):
        """Instructions executed, counted by valgrind: unlike time, the same on every run. Tells a
        slower program from one that only landed on other addresses."""
        isler = self.plan.get("talimat", [])
        if isler and not shutil.which("valgrind"):
            for komut in (["update", "-qq"], ["install", "-y", "-qq", "valgrind"]):
                subprocess.run(["sudo", "apt-get", *komut], check=True,
                               stdout=subprocess.DEVNULL, timeout=self.kalan())
        yol = f"{CALISMA}/talimat.log"
        for is_ in isler:
            with open(yol, "wb") as dosya:
                self.uretec("hacim", is_["tur"], is_["mb"] * MB, TOHUM, cikti=dosya).communicate()
            for surum, program in self.programlar.items():
                cikti = subprocess.run(
                    ["valgrind", "--tool=callgrind", "--callgrind-out-file=/dev/null", program,
                     "--format", "json", "--all", yol], check=True, stdout=subprocess.DEVNULL,
                    stderr=subprocess.PIPE, text=True, timeout=self.kalan()).stderr
                sayi = int(re.search(r"Collected\s*:\s*(\d+)", cikti)[1])
                self.sonuc["talimat"].append({"surum": surum, **is_, "sayi": sayi})
                print(json.dumps(self.sonuc["talimat"][-1]), flush=True)
            os.remove(yol)

    def bir_hacim(self, surum, args, kaynak, yol, gercek):
        rapor = f"{CALISMA}/rapor.json"
        with open(rapor, "wb") as cikti:
            if kaynak == "akis":
                uretec = self.uretec(*args, cikti=subprocess.PIPE)
                olcum = Olcum(self.programlar[surum], ["--format", "json", "--all", "-"],
                              uretec.stdout, cikti)
                uretec.stdout.close()
                try:
                    olculen = olcum.bekle(self.kalan())
                finally:
                    uretec.kill()
                    uretec.communicate()
            else:
                olculen = Olcum(self.programlar[surum], ["--format", "json", "--all", yol],
                                subprocess.DEVNULL, cikti).bekle(self.kalan())
        kalip = self.rapor_oku(rapor, gercek["records"])
        return {
            **olculen, "bayt": gercek["bytes"], "kayit": gercek["records"],
            "mb_sn": round(gercek["bytes"] / MB / olculen["sure_sn"], 2),
            "kayit_sn": round(gercek["records"] / olculen["sure_sn"]), **kalip}

    @staticmethod
    def rapor_oku(yol, beklenen_kayit):
        with open(yol, encoding="utf-8") as dosya:
            rapor = json.load(dosya)
        satirlar = rapor["patterns"]["rows"]
        if rapor["records"] != beklenen_kayit:
            raise RuntimeError(f"kayıt sayısı tutmuyor: {rapor['records']} / {beklenen_kayit}")
        if sum(satir["count"] for satir in satirlar) != beklenen_kayit:
            raise RuntimeError("satırların toplamı kayıt sayısını tutmuyor")
        sinir = rapor["patterns"].get("memory_limit")
        joker = [s for s in satirlar if re.fullmatch(r"(<\*>\s*)+", s["pattern"])]
        return {
            "satir": len(satirlar), "drain_kalibi": rapor["patterns"]["drain_patterns"],
            "joker_satiri": len(joker), "joker_kaydi": sum(s["count"] for s in joker),
            "sinira_ulasti": sinir is not None,
            "diger_kaydi": sinir["other"] if sinir else 0,
            "degersiz_kayit": sinir["values_not_listed"] if sinir else 0}

    def dogruluk(self):
        for is_ in self.plan["dogruluk"]:
            for senaryo in is_["senaryo"]:
                for nadir in is_["nadir"]:
                    for bicim in is_["bicim"]:
                        self.bir_dogruluk(senaryo, is_["sel"], nadir, bicim)

    def bir_dogruluk(self, senaryo, sel, nadir, bicim):
        yol, rapor = f"{CALISMA}/dogruluk.log", f"{CALISMA}/rapor.json"
        with open(yol, "wb") as dosya:
            gercek = json.loads(self.uretec(
                "dogruluk", senaryo, sel, nadir, bicim, TOHUM, cikti=dosya).communicate()[1])
        for surum, program in self.programlar.items():
            with open(rapor, "wb") as cikti:
                olculen = Olcum(program, ["--format", "json", "--all", yol],
                                subprocess.DEVNULL, cikti).bekle(self.kalan())
            olculen.pop("bellek_egrisi")
            kalip = self.rapor_oku(rapor, gercek["records"])
            with open(rapor, encoding="utf-8") as dosya:
                satirlar = json.load(dosya)["patterns"]["rows"]
            # A rare pattern is kept if exactly one row carries its name and counts its records
            adlar = {}
            for satir in satirlar:
                ad = satir["pattern"].split(" ", 1)[0]
                if ad.startswith("nadir"):
                    adlar.setdefault(ad, []).append(satir["count"])
            tutulan = sum(1 for sayilar in adlar.values() if sayilar == [gercek["rare_count"]])
            nadir_satiri = sum(map(len, adlar.values()))
            fazla = sum(max(0, sum(s) - gercek["rare_count"]) for s in adlar.values())
            kesinlik = tutulan / nadir_satiri if nadir_satiri else None
            duyarlilik = tutulan / nadir
            f1 = 2 * tutulan / (nadir_satiri + nadir)
            self.sonuc["dogruluk"].append({
                "surum": surum, "senaryo": senaryo, "sel_kaydi": gercek["flood"],
                "kayit": gercek["records"], "bozuk_satir": gercek["broken"], "nadir": nadir,
                "bicim": bicim, "korunan": tutulan, "kaybolan": nadir - tutulan,
                "precision": None if kesinlik is None else round(kesinlik, 5),
                "recall": round(duyarlilik, 5), "f1": round(f1, 5),
                "yanlis_pozitif_orani": round(fazla / gercek["flood"], 7),
                "yanlis_negatif_orani": round(1 - duyarlilik, 5), **olculen, **kalip})
            print(json.dumps(self.sonuc["dogruluk"][-1]), flush=True)
        os.remove(yol)

    def diger(self):
        """Which of the known errors does the `<OTHER>` row show, and are their counts right?"""
        yol, rapor = f"{CALISMA}/diger.log", f"{CALISMA}/rapor.json"
        for is_ in self.plan.get("diger", []):
            for tekrar in range(is_["tekrar"]):
                with open(yol, "wb") as dosya:
                    gercek = json.loads(self.uretec(
                        "diger", is_["sel"], TOHUM + tekrar, cikti=dosya).communicate()[1])
                for surum in ["taban", "test"][:: 1 if tekrar % 2 == 0 else -1]:
                    with open(rapor, "wb") as cikti:
                        olculen = Olcum(self.programlar[surum], ["--format", "json", "--all", yol],
                                        subprocess.DEVNULL, cikti).bekle(self.kalan())
                    olculen.pop("bellek_egrisi")
                    kalip = self.rapor_oku(rapor, gercek["records"])
                    with open(rapor, encoding="utf-8") as dosya:
                        satirlar = json.load(dosya)["patterns"]["rows"]
                    turler = [tur for satir in satirlar if satir["pattern"] == "<OTHER>"
                              for tur in satir.get("includes", [])]
                    # The known errors that have a row of their own are not in the `<OTHER>` row
                    disarida = sum(satir["count"] for satir in satirlar
                                   if satir["pattern"].split(" ", 1)[0] in gercek["kinds"])
                    gorunen, hatali = [], 0
                    for ad, sayi in gercek["kinds"].items():
                        kendi = [t for t in turler if t["pattern"].split(" ", 1)[0] == ad]
                        gorunen.append([ad, max((t["count"] for t in kendi), default=0)])
                        hatali += sum(1 for t in kendi if t["count"] > sayi
                                      or t["count_exact"] and t["count"] != sayi)
                    self.sonuc["diger"].append({
                        "surum": surum, "sel": is_["sel"], "tekrar": tekrar + 1,
                        "kayit": gercek["records"], "tur_sayisi": len(turler),
                        "gercek": [[ad, sayi] for ad, sayi in gercek["kinds"].items()],
                        "gorunen": gorunen, "hatali_sayi": hatali, "disarida": disarida,
                        **olculen, **kalip})
                    print(json.dumps(self.sonuc["diger"][-1]), flush=True)
                os.remove(yol)

    def yerlesim(self):
        """How much of the time comes from where the functions land in the program? The same source
        is linked several times, its functions in another order each time."""
        yol = f"{CALISMA}/yerlesim.log"
        for is_ in self.plan.get("yerlesim", []):
            programlar = {}
            for surum in self.surumler:
                kaynak, ozetler = f"{CALISMA}/{surum}", set()
                for dizilis in range(1, is_["dizilis"] + 1):
                    subprocess.run(
                        ["cargo", "rustc", "--release", "--locked", "--quiet", "--bin", "veylog", "--",
                         "-C", f"link-arg=-Wl,--shuffle-sections=.text*={dizilis}"], cwd=kaynak,
                        check=True, timeout=self.kalan())
                    program = f"{CALISMA}/veylog-{surum}-{dizilis}"
                    shutil.copy(f"{kaynak}/target/release/veylog", program)
                    programlar[surum, dizilis] = program
                    with open(program, "rb") as dosya:
                        ozetler.add(hashlib.sha256(dosya.read()).hexdigest())
                if len(ozetler) != is_["dizilis"]:
                    raise RuntimeError("dizilişler aynı programı verdi")
            with open(yol, "wb") as dosya:
                self.uretec("hacim", is_["tur"], is_["mb"] * MB, TOHUM, cikti=dosya).communicate()
            for tekrar in range(is_["tekrar"]):
                sira = list(programlar)
                for surum, dizilis in sira if tekrar % 2 == 0 else reversed(sira):
                    olculen = Olcum(programlar[surum, dizilis], ["--format", "json", "--all", yol],
                                    subprocess.DEVNULL, subprocess.DEVNULL).bekle(self.kalan())
                    self.sonuc["yerlesim"].append({
                        "surum": surum, "tur": is_["tur"], "mb": is_["mb"], "dizilis": dizilis,
                        "tekrar": tekrar + 1, "sure_sn": olculen["sure_sn"],
                        "cpu_sn": olculen["cpu_sn"]})
            os.remove(yol)

    def benzer(self):
        """Other tools beside both versions, in turns; the log is on disk and in the page cache."""
        isler = self.plan.get("benzer", [])
        if not isler:
            return
        klasor, yol, cikti = (f"{CALISMA}/benzer", f"{CALISMA}/benzer.log", f"{CALISMA}/benzer.txt")
        programlar = benzerler.kur(klasor, {a.split("-")[0] for i in isler for a in i["araclar"]})
        programlar |= {f"veylog-{ad}": program for ad, program in self.programlar.items()}
        for is_ in isler:
            args = (("erisim",) if is_["tur"] == "erisim" else ("hacim", is_["tur"]))
            with open(yol, "wb") as dosya:
                gercek_sayi = json.loads(
                    self.uretec(*args, is_["mb"] * MB, TOHUM, cikti=dosya).communicate()[1])
            subprocess.run(["wc", "-l", yol], check=True, stdout=subprocess.DEVNULL)
            for tekrar in range(is_["tekrar"]):
                for arac in is_["araclar"][:: 1 if tekrar % 2 == 0 else -1]:
                    program, secenekler = benzerler.komut(arac, programlar, klasor, yol)
                    with open(yol, "rb") as girdi, open(cikti, "wb") as hedef:
                        olculen = Olcum(program, secenekler,
                                        girdi if arac == "agrind" else subprocess.DEVNULL,
                                        hedef).bekle(self.kalan())
                    # `wc` counts lines, the others records
                    kayit = benzerler.okunan(arac, klasor, cikti)
                    if arac != "wc" and kayit != gercek_sayi["records"]:
                        raise RuntimeError(f"{arac}: {kayit} / {gercek_sayi['records']} kayıt okudu")
                    self.sonuc["benzer"].append({
                        "arac": arac, "tur": is_["tur"], "mb": is_["mb"], "tekrar": tekrar + 1,
                        "bayt": gercek_sayi["bytes"], "kayit": gercek_sayi["records"],
                        **{a: olculen[a] for a in ("sure_sn", "cpu_sn", "tepe_rss_mb")}})
                    print(json.dumps(self.sonuc["benzer"][-1]), flush=True)
            os.remove(yol)

    def kararlilik(self):
        for is_ in self.plan.get("kararlilik", []):
            self.sonuc["kararlilik"] += kararlilik.calistir(
                self.programlar, CALISMA, is_["dakika"], is_["hiz"], self.kalan)
            for k in self.sonuc["kararlilik"][-2:]:
                print(json.dumps({a: v for a, v in k.items() if a != "bellek_egrisi"}), flush=True)

    def laravel(self):
        """How a real Laravel's logs are read; every record's true group is known (magaza.py)."""
        if turler := self.plan.get("laravel"):
            dukkan = magaza.Magaza(f"{CALISMA}/test/scripts/bulut/laravel", self.kalan)
            self.sonuc["laravel"] = dukkan.olc(self.programlar["test"], f"{CALISMA}/test", turler)
            print(json.dumps(self.sonuc["laravel"], ensure_ascii=False), flush=True)

    def testler(self):
        komutlar = {
            "birim": ["--bin", "veylog", "--test", "accuracy", "--test", "cli", "--test", "html",
                      "--test", "safe", "--test", "secrets_file", "--test", "learned_secrets"],
            "laboratuvar": ["--release", "--test", "accuracy_lab"],
            "tam-dogruluk": ["--release", "--test", "accuracy_lab", "full_profile", "--",
                             "--ignored", "--exact", "--nocapture"],
        }
        for ad in self.plan["testler"]:
            bas = time.monotonic()
            if ad == "gercek-programlar":
                sonuclar = list(gercek.Denetim(self.programlar["test"], f"{CALISMA}/gercek").hepsi())
                kalan = [f"{a}: {re.sub(r'[^ -~\u00a0-\uffff]', ' ', n)}"[:200]
                         for a, n in sonuclar if n is not None]
                self.sonuc["testler"].append({
                    "ad": ad, "gecti": not kalan, "gecen": len(sonuclar) - len(kalan),
                    "kalan": len(kalan), "sure_sn": round(time.monotonic() - bas, 1),
                    "kalan_adlar": kalan})
                print(json.dumps(self.sonuc["testler"][-1], ensure_ascii=False), flush=True)
                continue
            sonuc = subprocess.run(
                ["cargo", "test", "--locked", *komutlar[ad]], cwd=f"{CALISMA}/test",
                capture_output=True, text=True, timeout=self.kalan())
            sayilar = re.findall(r"test result: \w+\. (\d+) passed; (\d+) failed", sonuc.stdout)
            self.sonuc["testler"].append({
                "ad": ad, "gecti": sonuc.returncode == 0 and any(int(g) for g, _ in sayilar),
                "gecen": sum(int(g) for g, _ in sayilar), "kalan": sum(int(k) for _, k in sayilar),
                "sure_sn": round(time.monotonic() - bas, 1),
                "kalan_adlar": re.findall(r"^test (\S+) \.\.\. FAILED$", sonuc.stdout, re.M)[:20]})
            print(json.dumps(self.sonuc["testler"][-1]), flush=True)

    def ortam(self):
        def oku(yol, kalip):
            with open(yol) as dosya:
                eslesme = re.search(kalip, dosya.read(), re.M)
            return eslesme[1].strip() if eslesme else "bilinmiyor"
        return {
            "yer": ("github-actions" if os.environ.get("GITHUB_ACTIONS") == "true" else
                    "claude-cloud" if os.environ.get("CLAUDE_CODE_REMOTE") == "true" else
                    "bilinmiyor"),
            "sistem": f"{platform.system()} {platform.machine()}",
            "dagitim": oku("/etc/os-release", r'^PRETTY_NAME="?([^"\n]*)'),
            "islemci": oku("/proc/cpuinfo", r"^model name\s*:\s*(.*)$"),
            "cekirdek": os.cpu_count(),
            "ram_mb": round(int(oku("/proc/meminfo", r"^MemTotal:\s*(\d+)")) * 1024 / MB),
            "rustc": subprocess.run(["rustc", "--version"], capture_output=True,
                                    text=True).stdout.strip(),
            "derleme_sn": self.derleme, "tohum": TOHUM, "mantiksal_butce_mb": 536.87}

    def ozet(self):
        satirlar = [f"# {self.run_id}", "", f"Profil: {self.profil}", ""]
        gruplar = {}
        for h in self.sonuc["hacim"]:
            gruplar.setdefault((h["tur"], h["mb"], h["kaynak"], h["surum"]), []).append(h)
        if gruplar:
            satirlar += ["| Log | MB | Kaynak | Sürüm | Süre (sn, medyan) | MB/sn | Tepe RSS (MB) |",
                         "|---|---:|---|---|---:|---:|---:|"]
        for (tur, mb, kaynak, surum), hepsi in gruplar.items():
            orta = [statistics.median(h[a] for h in hepsi)
                    for a in ("sure_sn", "mb_sn", "tepe_rss_mb")]
            satirlar.append(f"| {tur} | {mb} | {kaynak} | {surum} | {orta[0]:.2f} | "
                            f"{orta[1]:.1f} | {orta[2]:.1f} |")
        for t in self.sonuc["talimat"]:
            satirlar += ["", f"- {t['tur']} {t['mb']} MB, {t['surum']}: {t['sayi']} talimat"]
        if self.sonuc["dogruluk"]:
            satirlar += ["", "| Senaryo | Nadir | Biçim | Sürüm | Korunan |",
                         "|---|---:|---|---|---:|"]
        for d in self.sonuc["dogruluk"]:
            satirlar.append(f"| {d['senaryo']} | {d['nadir']} | {d['bicim']} | {d['surum']} | "
                            f"{d['korunan']} |")
        for d in self.sonuc["diger"]:
            satirlar += ["", f"- DIGER {d['tekrar']}, {d['surum']}: {d['gorunen']}"]
        for k in self.sonuc["kararlilik"]:
            satirlar += ["", f"- Kararlılık {k['dakika']} dk, {k['surum']}: {k['sayilan']}/{k['yazilan']} "
                         f"kayıt, {k['artis_mb_saat']} MB/saat"]
        if self.sonuc["laravel"]:
            adlar = ["kayit", "ga", "fga", "pa", "kesinlik", "duyarlilik", "f1", "yanlis_birlesme",
                     "yanlis_ayrilma", "sizan", "duzenli_hata", "duzenli_bulunan", "duzenli_yanlis",
                     "artis_hata", "artis_bulunan", "artis_yanlis", "gecis_dogru", "surum_hata", "surum_bulunan", "surum_yanlis"]
            satirlar += ["", "| Laravel logu | " + " | ".join(adlar) + " |",
                         "|---|" + "---:|" * len(adlar)]
        for l in self.sonuc["laravel"]:
            olculer = dict(l["olculer"])
            satirlar.append(f"| {l['ad']} {l['bicim']} | " +
                            " | ".join(f"{olculer[ad]:g}" if ad in olculer else "–" for ad in adlar) +
                            " |")
        for t in self.sonuc["testler"]:
            satirlar += ["", f"- {t['ad']}: {t['gecen']} geçti, {t['kalan']} kaldı"]
        return "\n".join(satirlar) + "\n"

    def kos(self):
        yayinla(self.run_id, {"status.json": json_metni(self.durum("RUNNING"))},
                f"Start {self.run_id}")
        durum, hata = "COMPLETED", None
        try:
            self.derle()
            self.talimat()
            self.iz()
            self.ornekleme()
            self.hacim()
            self.yerlesim()
            self.benzer()
            self.dogruluk()
            self.diger()
            self.kararlilik()
            self.laravel()
            self.testler()
        except (SureDoldu, subprocess.TimeoutExpired):
            durum, hata = "TIMED_OUT", "süre sınırı doldu"
        except Exception as istisna:  # her hata sonuç dosyasına yazılmalı
            durum, hata = "FAILED", f"{type(istisna).__name__}: {istisna}"[:300]
        dosyalar = {
            "results.json": json_metni({"sema": 1, "run_id": self.run_id, **self.sonuc}),
            "environment.json": json_metni({"sema": 1, "run_id": self.run_id, **self.ortam()}),
            "summary.md": self.ozet()}
        yayinla(self.run_id, dosyalar, f"Add the results of {self.run_id}")
        ozetler = {ad: hashlib.sha256(metin.encode()).hexdigest()
                   for ad, metin in dosyalar.items()}
        yayinla(self.run_id, {"status.json": json_metni(self.durum(
            durum, bitti=simdi(), hata=hata, dosyalar=ozetler))}, f"Finish {self.run_id}")
        print(f"BITTI {self.run_id} {durum} {hata or ''}", flush=True)
        return durum == "COMPLETED"


def main():
    betik = git("rev-parse", "HEAD")
    if sys.argv[1:] == ["--istek"]:
        # The request is an empty commit on top of the commit that holds these scripts
        degerler = git("log", "-1", "--format=%b").split()
        if git("rev-parse", "HEAD^{tree}") != git("rev-parse", "HEAD^^{tree}"):
            sys.exit("istek commit'i dosya değiştirmemeli")
        betik = git("rev-parse", "HEAD^")
    else:
        degerler = sys.argv[1:]
    if len(degerler) != 4:
        sys.exit(__doc__)
    run_id, profil, test, taban = degerler
    if platform.system() != "Linux":
        sys.exit("Bu betik yalnızca uzak Linux makinesinde çalışır.")
    if not re.fullmatch(r"[a-z0-9-]{8,60}", run_id):
        sys.exit("RUN_ID geçersiz")
    if not all(re.fullmatch(r"[0-9a-f]{40}", sha) for sha in (test, taban)):
        sys.exit("SHA'lar 40 haneli olmalı")
    if not re.search(r"[/:]Veysel440/veylog(\.git)?/?$", git("remote", "get-url", "origin"), re.I):
        sys.exit("Bu depo Veylog değil")
    shutil.rmtree(CALISMA, ignore_errors=True)
    os.makedirs(CALISMA)
    git("worktree", "prune")
    try:
        basarili = Kosu(run_id, profil, test, taban, betik).kos()
    finally:
        shutil.rmtree(CALISMA, ignore_errors=True)
        git("worktree", "prune")
    sys.exit(0 if basarili else 1)


if __name__ == "__main__":
    main()
