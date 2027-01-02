"""The fictional shop of `laravel/`, run on a real Laravel: its logs, and how veylog reads them.

Composer installs the framework on this machine only. Every customer, order and secret in the logs is
made up there; the logs stay on the machine and only the measures leave it.
"""
import glob
import json
import os
import shutil
import subprocess
import time

KOK = "/srv/magaza"
SETLER = ("ayar", "son", "kapali", "duzen", "surum")
ORTAM = {
    "APP_ENV": "production", "APP_DEBUG": "false", "CACHE_STORE": "array", "SESSION_DRIVER": "array",
    "QUEUE_CONNECTION": "database", "APP_KEY": "base64:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=",
}


class Magaza:
    def __init__(self, kaynak, kalan):
        """`kaynak`: the directory of the application, `kalan`: seconds left for the whole run."""
        self.kaynak, self.kalan = kaynak, kalan

    def calistir(self, *komut, **ek):
        try:
            return subprocess.run([str(k) for k in komut], check=True, capture_output=True,
                                  text=True, timeout=self.kalan(), **ek).stdout
        except subprocess.CalledProcessError as hata:
            print(hata.stdout[-3000:], hata.stderr[-3000:], flush=True)
            raise

    def kur(self, turler):
        """Two releases side by side, as deployment tools leave them. The second has the same code a
        few lines further down."""
        moduller = set(self.calistir("php", "-m").lower().split("\n"))
        if eksik := {"redis", "curl", "mbstring", "pdo_sqlite", "pdo_mysql", "pdo_pgsql"} - moduller:
            raise RuntimeError(f"PHP eklentileri eksik: {', '.join(sorted(eksik))}")
        shutil.rmtree(KOK, ignore_errors=True)
        self.calistir("sudo", "install", "-d", "-o", str(os.getuid()), KOK)
        ilk, ikinci = f"{KOK}/releases/41", f"{KOK}/releases/42"
        shutil.copytree(self.kaynak, ilk)
        for klasor in ("bootstrap/cache", "storage/framework/views", "storage/framework/cache/data",
                       "storage/framework/sessions", "storage/logs", "resources/views", "public"):
            os.makedirs(f"{ilk}/{klasor}", exist_ok=True)
        self.calistir("composer", "update", "--no-dev", "--no-interaction", "--no-progress",
                      "--prefer-dist", "--quiet", cwd=ilk)
        shutil.copytree(ilk, ikinci, symlinks=True)
        for yol in glob.glob(f"{ikinci}/app/**/*.php", recursive=True):
            with open(yol, encoding="utf-8") as dosya:
                metin = dosya.read()
            with open(yol, "w", encoding="utf-8") as dosya:
                dosya.write(metin.replace("<?php\n", "<?php\n\n// Sürüm 42\n//\n", 1))
        if "mysql" in turler:
            self.calistir("sudo", "systemctl", "start", "mysql")
            for set_ in SETLER:
                self.calistir("mysql", "-uroot", "-proot", "-h127.0.0.1", "-e",
                              f"create database if not exists magaza_{set_}")
        if "pgsql" in turler:
            self.calistir("sudo", "systemctl", "start", "postgresql")
            for sql in ("alter user postgres password 'postgres'",
                        *(f"create database magaza_{set_}" for set_ in SETLER)):
                self.calistir("sudo", "-u", "postgres", "psql", "-c", sql, cwd="/")

    def surumler(self):
        """The versions the logs come from, as numbers: 13049 is 13.49."""
        kod = ("$l=json_decode(file_get_contents('composer.lock'),true);foreach($l['packages'] as $p)"
               "if(in_array($p['name'],['laravel/framework','monolog/monolog']))"
               "echo $p['name'],' ',$p['version'],\"\\n\";echo 'php ',PHP_VERSION,\"\\n\";")
        satirlar = self.calistir("php", "-r", kod, cwd=f"{KOK}/releases/41").split("\n")
        ciftler = [satir.split() for satir in satirlar if satir]
        return [[ad.split("/")[-1], int(ana) * 1000 + int(alt)]
                for ad, surum in ciftler for ana, alt in [surum.lstrip("v").split(".")[:2]]]

    def uret(self, tur):
        """The logs of both sets on one kind of database: name -> directory, and what went wrong."""
        klasorler, surecler, hatalar = {}, [], []
        for set_ in SETLER:
            cikti = f"{KOK}/gunluk/{set_}-{tur}"
            os.makedirs(f"{cikti}/depo")
            for bos in ("magaza.sqlite", "depo/arsiv-dosyasi", "gizli.txt"):
                open(f"{cikti}/{bos}", "w").close()
            ortam = {**os.environ, **ORTAM, "LAB_CIKTI": cikti, "LAB_VT": tur, "LAB_YALNIZ": "",
                     "LAB_VT_AD": f"magaza_{set_}"}
            komut = (f"cd {KOK}/releases/41 && php laboratuvar/kos.php {set_} once && "
                     f"cd {KOK}/releases/42 && php laboratuvar/kos.php {set_} sonra")
            surecler.append((set_, subprocess.Popen(
                ["sh", "-c", komut], env=ortam, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
                text=True)))
            klasorler[f"{set_}-{tur}"] = cikti
        for set_, surec in surecler:
            hata = surec.communicate(timeout=self.kalan())[1]
            if surec.returncode:
                print(hata[-6000:], flush=True)
                hatalar.append(f"{set_} {tur}: {' '.join(hata.split())[:200]}")
        return klasorler, hatalar

    @staticmethod
    def sizinti(program, klasor):
        """How many of the made-up secrets a shareable report of any format shows."""
        with open(f"{klasor}/gizli.txt", encoding="utf-8") as dosya:
            gizliler = sorted(set(dosya.read().split("\n")) - {""})
        gorunen = set()
        for log in ("laravel.log", "laravel-json.log"):
            for bicim in ("text", "json", "markdown", "html"):
                rapor = subprocess.run(
                    [program, "--safe", "--format", bicim, "--all", f"{klasor}/{log}"], check=True,
                    capture_output=True, timeout=120).stdout.decode()
                gorunen |= {deger for deger in gizliler if deger in rapor}
        return len(gizliler), len(gorunen)

    def olc(self, program, kaynak_kod, turler):
        """One result per set, database and log format."""
        self.kur(turler)
        surumler = self.surumler()
        sunucu = subprocess.Popen(["php", "laboratuvar/sahte-sunucu.php"], cwd=f"{KOK}/releases/41",
                                  stdout=subprocess.PIPE, text=True)
        try:
            if sunucu.stdout.readline() != "hazır\n":
                raise RuntimeError("sahte sunucu açılmadı")
            klasorler, hatalar = {}, []
            for tur in turler:
                bas = time.monotonic()
                yeni, yanlis = self.uret(tur)
                klasorler |= yeni
                hatalar += yanlis
                print(f"{tur}: {time.monotonic() - bas:.0f} sn", flush=True)
        finally:
            sunucu.kill()
        if hatalar:
            raise RuntimeError("; ".join(hatalar))
        cikti = self.calistir(
            "cargo", "test", "--locked", "--quiet", "--bin", "veylog", "laravel_gercek", "--",
            "--ignored", "--nocapture", cwd=kaynak_kod,
            env={**os.environ, "VEYLOG_LARAVEL_DIR": f"{KOK}/gunluk"})
        # Artificial records of the shop above: shown in the job's own log, not in the results
        print(cikti, flush=True)
        sonuclar = []
        for satir in cikti.split("\n"):
            if satir.startswith("OLCU "):
                olcum = json.loads(satir[5:])
                gizli, gorunen = self.sizinti(program, klasorler[olcum["ad"]])
                olculer = {**olcum["olculer"], "gizli": gizli, "sizan": gorunen}
                sonuclar.append({"ad": olcum["ad"], "bicim": olcum["bicim"], "olculer": [
                    *([ad, round(deger, 6)] for ad, deger in olculer.items()), *surumler]})
        shutil.rmtree(KOK, ignore_errors=True)
        return sonuclar
