"""Logs written by real programs: the ones GitHub's Ubuntu image already has. Nothing is installed
or downloaded. Each check runs a program so that it logs a known number of known records, and
compares veylog's report with them. A program the image lacks is a failed check, not a silent skip.

Only the names of the checks leave the machine; the logs of the machine itself are never printed.
"""
import glob
import gzip
import json
import os
import re
import shutil
import subprocess
import time
import traceback
import zipfile

JAVA = r"""
import java.util.logging.*;
public class Magaza {
    static final Logger LOG = Logger.getLogger("magaza.odeme");
    static void al(int no) { throw new IllegalStateException("odeme " + no + " alinamadi"); }
    public static void main(String[] a) throws Exception {
        LOG.setUseParentHandlers(false);
        LOG.setLevel(Level.ALL);
        FileHandler dosya = new FileHandler(a[0]);
        dosya.setFormatter(new SimpleFormatter());
        dosya.setLevel(Level.ALL);
        LOG.addHandler(dosya);
        LOG.info("basladi");
        for (int no = 0; no < 5; no++) {
            try { al(no); } catch (IllegalStateException hata) {
                LOG.log(Level.SEVERE, "siparis " + no + " kaydedilemedi", hata);
            }
        }
        LOG.warning("stok az");
        LOG.fine("bitti");
    }
}
"""
PYTHON = r"""
import logging, sys
logging.basicConfig(filename=sys.argv[1], level=logging.DEBUG, format=sys.argv[2])
log = logging.getLogger("magaza.odeme")
def al(no):
    raise ValueError(f"tutar {no} gecersiz")
log.info("basladi")
for no in range(5):
    try:
        al(no)
    except ValueError:
        log.exception("siparis %d kaydedilemedi", no)
log.warning("stok az")
log.debug("bitti")
"""
PHP = r"""<?php
class Odeme { function al(int $no) { throw new RuntimeException("odeme alinamadi"); } }
echo $tanimsiz;
trigger_error("eski kullanim", E_USER_DEPRECATED);
error_log("uygulamanin yazdigi");
(new Odeme)->al(5);
"""
KAPSAYICI = r"""
package main
import ("io"; "os")
func main() {
    dosya, _ := os.Open(os.Args[1])
    io.Copy(os.Stdout, dosya)
}
"""
GO = r"""
package main
import ("errors"; "log/slog"; "os")
func main() {
    dosya, _ := os.Create(os.Args[1])
    var isleyici slog.Handler = slog.NewTextHandler(dosya, nil)
    if os.Args[2] == "json" { isleyici = slog.NewJSONHandler(dosya, nil) }
    log := slog.New(isleyici)
    log.Info("basladi")
    for no := range 5 { log.Error("siparis kaydedilemedi", "no", no, "err", errors.New("baglanti koptu")) }
    log.Warn("stok az")
}
"""
RUBY = r"""
require "logger"
log = Logger.new(ARGV[0])
log.info("basladi")
5.times { |no| log.error("magaza") { "siparis #{no} kaydedilemedi" } }
log.warn("stok az")
log.debug("bitti")
"""
RUBY_HATA = r"""
require "logger"
module Magaza
  class OdemeHatasi < StandardError; end
  def self.al(no) = [no].each { |n| raise OdemeHatasi, "siparis #{n} kaydedilemedi" }
end
log = Logger.new(ARGV[0])
log.info("basladi")
5.times { |no| begin; Magaza.al(no); rescue => hata; log.error("magaza") { hata }; end }
log.warn("stok az")
log.debug("bitti")
"""
GO_PANIK = r"""
package main
import ("log"; "net/http"; "net/http/httptest"; "os")
type Odeme struct{}
func (o *Odeme) Al(no string) { panic("siparis kaydedilemedi") }
func main() {
    dosya, _ := os.Create(os.Args[1])
    log.SetOutput(dosya)
    log.Print("basladi")
    sunucu := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
        (&Odeme{}).Al(r.URL.Path)
    }))
    for range 5 { http.Get(sunucu.URL + "/odeme") }
    sunucu.Close()
}
"""
NODE = r"""
const fs = require('fs');
const util = require('util');
const [, , dosya, tur] = process.argv;
class OdemeHatasi extends Error { constructor(m) { super(m); this.name = 'OdemeHatasi'; this.kod = 7; } }
function al(no) { throw new OdemeHatasi('tutar ' + no); }
const satirlar = [];
const yaz = (seviye, mesaj, hata) => {
  const zaman = new Date().toISOString();
  if (tur === 'metin') {
    satirlar.push(`${zaman} ${seviye.toUpperCase()} ${util.format(mesaj, ...(hata ? [hata] : []))}`);
  } else if (tur === 'err') {
    const err = hata && { type: hata.name, message: hata.message, stack: hata.stack };
    satirlar.push(JSON.stringify({ level: seviye, time: Date.now(), err, msg: mesaj }));
  } else {
    satirlar.push(JSON.stringify({ level: seviye, message: mesaj, stack: hata?.stack, timestamp: zaman }));
  }
};
yaz('info', 'basladi');
for (let no = 0; no < 5; no++) {
  try { [no].map(al); } catch (hata) { yaz('error', 'siparis ' + no + ' kaydedilemedi', hata); }
}
yaz('warn', 'stok az');
yaz('debug', 'bitti');
fs.writeFileSync(dosya, satirlar.join('\n') + '\n');
"""
CSPROJ = """<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net{surum}</TargetFramework>
    <ImplicitUsings>enable</ImplicitUsings><UseAppHost>false</UseAppHost></PropertyGroup>
  <ItemGroup><FrameworkReference Include="Microsoft.AspNetCore.App" /></ItemGroup>
</Project>
"""
CSHARP = r"""
using Microsoft.Extensions.Logging;
using var fabrika = LoggerFactory.Create(k => {
    k.SetMinimumLevel(LogLevel.Debug);
    if (args[0] == "json") k.AddJsonConsole(s => s.TimestampFormat = "yyyy-MM-ddTHH:mm:ss.fffZ");
    else k.AddSimpleConsole(s => {
        s.TimestampFormat = args[0] == "saat" ? "HH:mm:ss " : "yyyy-MM-dd HH:mm:ss ";
        s.SingleLine = args[0] == "tek";
    });
});
var log = fabrika.CreateLogger("Magaza.Odeme");
log.LogInformation("basladi");
for (var no = 0; no < 5; no++) {
    try { Odeme.Al(no); }
    catch (InvalidOperationException hata) { log.LogError(hata, "siparis {No} kaydedilemedi", no); }
}
log.LogWarning("stok az");
log.LogDebug("bitti");
static class Odeme { public static void Al(int no) => throw new InvalidOperationException($"odeme {no}"); }
"""
NGINX = """
worker_processes 1; pid {k}/nginx.pid; error_log {k}/nginx-hata.log info; daemon on;
events {{ worker_connections 64; }}
http {{
  access_log {k}/nginx-erisim.log combined;
  client_body_temp_path {k}/t1; proxy_temp_path {k}/t2; fastcgi_temp_path {k}/t3;
  uwsgi_temp_path {k}/t4; scgi_temp_path {k}/t5;
  server {{ listen 127.0.0.1:18080; root {k}/www;
    location /arka {{ proxy_pass http://127.0.0.1:9; }} }}
}}
"""
APACHE = """
ServerRoot "/etc/apache2"
Include mods-available/mpm_event.load
LoadModule authz_core_module /usr/lib/apache2/modules/mod_authz_core.so
LoadModule alias_module /usr/lib/apache2/modules/mod_alias.so
LoadModule cgid_module /usr/lib/apache2/modules/mod_cgid.so
ServerName localhost
Listen 127.0.0.1:18081
PidFile {k}/apache.pid
ScriptSock {k}/cgisock
DocumentRoot {k}/www
LogLevel info
LogFormat "%h %l %u %t \\"%r\\" %>s %O \\"%{{Referer}}i\\" \\"%{{User-Agent}}i\\"" combined
ErrorLog {k}/apache-hata.log
CustomLog {k}/apache-erisim.log combined
ScriptAlias /cgi {k}/cgi
<Directory {k}/www>
Require all granted
</Directory>
<Directory {k}/cgi>
Require all granted
</Directory>
"""


class Kaldi(Exception):
    pass


def iste(kosul, neden):
    if not kosul:
        raise Kaldi(neden)


class Denetim:
    def __init__(self, program, klasor):
        self.program, self.k = program, klasor
        os.makedirs(f"{klasor}/www", exist_ok=True)

    def yol(self, ad):
        return f"{self.k}/{ad}"

    def yaz(self, ad, metin):
        os.makedirs(os.path.dirname(self.yol(ad)), exist_ok=True)
        with open(self.yol(ad), "w") as dosya:
            dosya.write(metin)
        return self.yol(ad)

    @staticmethod
    def calistir(*komut, dogrula=True, **ek):
        return subprocess.run([str(k) for k in komut], check=dogrula, capture_output=True,
                              text=True, timeout=180, **ek)

    def rapor(self, *yollar, notsuz=True, girdi=None):
        """The report as JSON; a warning on standard error is a failure too."""
        with open(girdi or os.devnull, "rb") as akis:
            sonuc = subprocess.run([self.program, "--format", "json", "--all", *yollar],
                                   capture_output=True, stdin=akis, timeout=180)
        hata = sonuc.stderr.decode(errors="replace").strip()
        iste(sonuc.returncode == 0, f"çıkış kodu {sonuc.returncode}: {hata[:80]}")
        iste(not notsuz or not hata, f"uyarı: {hata[:80]}")
        return json.loads(sonuc.stdout)

    @staticmethod
    def arsivdeki(rapor, alan):
        """A field of the report, with each pattern's files named as they are inside the archive."""
        if alan != "patterns":
            return rapor[alan]
        satirlar = [dict(satir, files=[dict(d, file=os.path.basename(d["file"]).removesuffix(".gz"))
                                       for d in satir.get("files") or []])
                    for satir in rapor[alan]["rows"]]
        return dict(rapor[alan], rows=satirlar)

    def magaza(self, yol, onek="", sinif=None, dosya=None, info=1, debug=1, notsuz=True):
        """What every little shop program logs: five numbered errors, a warning, a start."""
        rapor = self.rapor(yol, notsuz=notsuz)
        seviyeler = {"ERROR": 5, "WARNING": 1, "INFO": info, "DEBUG": debug}
        iste(rapor["levels"] == {ad: n for ad, n in seviyeler.items() if n},
             f"seviyeler {rapor['levels']}")
        satirlar = rapor["patterns"]["rows"]
        iste(satirlar[0]["count"] == 5, f"hatalar {satirlar[0]['count']} kayıtlık")
        iste(satirlar[0]["pattern"].startswith(onek + "siparis"), "hatanın mesajı")
        istisna = satirlar[0]["exception"] or {}
        iste(istisna.get("class") == sinif, f"sınıf {istisna.get('class')}")
        iste(dosya is None or istisna.get("file", "").endswith(dosya), f"yer {istisna.get('file')}")
        iste(rapor["orphan_lines"] <= 1, f"{rapor['orphan_lines']} sahipsiz satır")

    # --- Programming languages ---

    def java_util_logging(self):
        java = self.yaz("java/Magaza.java", JAVA)
        for dil in ("en", "tr"):
            log = self.yol(f"java-{dil}.log")
            self.calistir("java", f"-Duser.language={dil}", f"-Duser.region={dil.upper()}", java, log)
            self.magaza(log, "Magaza.main: ",
                        "java.lang.IllegalStateException", "Magaza.java")

    def python_logging(self):
        betik = self.yaz("python/magaza.py", PYTHON)
        for no, bicim in enumerate((
                "%(asctime)s %(levelname)s %(name)s: %(message)s",
                "%(asctime)s - %(name)s - %(levelname)s - %(message)s",
                "%(asctime)s [%(process)d] [%(levelname)s] %(name)s: %(message)s",
                "%(levelname)s %(asctime)s %(name)s: %(message)s")):
            log = self.yol(f"python-{no}.log")
            self.calistir("python3", betik, log, bicim)
            self.magaza(log, "magaza.odeme: ", "ValueError", "magaza.py")

    def php_hata_logu(self):
        log = self.yol("php.log")
        betik = self.yaz("php/magaza.php", PHP)
        self.calistir("php", "-d", "log_errors=1", "-d", "display_errors=0", "-d", "error_reporting=-1",
                      "-d", f"error_log={log}", betik, dogrula=False)
        rapor = self.rapor(log)
        iste(rapor["levels"] == {"CRITICAL": 1, "WARNING": 1, "NOTICE": 1, "INFO": 1},
             f"seviyeler {rapor['levels']}")
        istisna = rapor["patterns"]["rows"][0]["exception"] or {}
        iste(istisna.get("class") == "RuntimeException", f"sınıf {istisna.get('class')}")

    def go_slog(self):
        kaynak = self.yaz("go/main.go", GO)
        for tur in ("metin", "json"):
            log = self.yol(f"go-{tur}.log")
            self.calistir("go", "run", kaynak, log, tur)
            self.magaza(log, debug=0)

    def ruby_logger(self):
        log = self.yol("ruby.log")
        self.calistir("ruby", self.yaz("ruby/magaza.rb", RUBY), log)
        self.magaza(log, "magaza: ")

    def ruby_istisnasi(self):
        log = self.yol("ruby-hata.log")
        self.calistir("ruby", self.yaz("ruby/hata.rb", RUBY_HATA), log)
        self.magaza(log, "magaza: ", "Magaza::OdemeHatasi", "hata.rb")

    def go_panik(self):
        kaynak = self.yaz("panik/main.go", GO_PANIK)
        for no, secenek in enumerate(([], ["-trimpath"])):
            log = self.yol(f"go-panik-{no}.log")
            self.calistir("go", "run", *secenek, kaynak, log)
            rapor = self.rapor(log)
            iste(rapor["levels"] == {"CRITICAL": 5, "INFO": 1}, f"seviyeler {rapor['levels']}")
            satir = rapor["patterns"]["rows"][0]
            istisna = satir["exception"] or {}
            iste(satir["count"] == 5, f"hatalar {satir['count']} kayıtlık")
            iste(istisna.get("class") == "panic", f"sınıf {istisna.get('class')}")
            iste(istisna.get("file", "").endswith("main.go"), f"yer {istisna.get('file')}")

    def node_hatalari(self):
        betik = self.yaz("node/magaza.js", NODE)
        for tur in ("metin", "err", "winston"):
            log = self.yol(f"node-{tur}.log")
            self.calistir("node", betik, log, tur)
            self.magaza(log, "", "OdemeHatasi", "magaza.js")

    def dotnet_konsolu(self):
        surum = ".".join(self.calistir("dotnet", "--version").stdout.split(".")[:2])
        self.yaz("dotnet/magaza.csproj", CSPROJ.format(surum=surum))
        self.yaz("dotnet/Program.cs", CSHARP)
        ortam = {**os.environ, "DOTNET_CLI_TELEMETRY_OPTOUT": "1", "DOTNET_NOLOGO": "1"}
        self.calistir("dotnet", "build", "-o", self.yol("dotnet/cikti"), cwd=self.yol("dotnet"),
                      env=ortam)
        for tur in ("tam", "json", "saat", "tek"):
            log = self.yaz(f"dotnet-{tur}.log", self.calistir(
                "dotnet", self.yol("dotnet/cikti/magaza.dll"), tur).stdout)
            # On one line the exception is part of the text
            sinif = None if tur == "tek" else "System.InvalidOperationException"
            self.magaza(log, "" if tur == "json" else "Magaza.Odeme: ", sinif, notsuz=tur != "saat")

    # --- Servers ---

    def istekler(self, kapi):
        self.yaz("www/index.html", "merhaba")
        for yol, kez in (("/", 7), ("/yok", 3), ("/arka/1", 2)):
            for _ in range(kez):
                self.calistir("curl", "-s", "-o", "/dev/null", f"http://127.0.0.1:{kapi}{yol}?a=1")

    def erisim_logu(self, ad, bozuk):
        rapor = self.rapor(self.yol(ad))
        gruplar = {(s["pattern"], s["level"]): s["count"] for s in rapor["patterns"]["rows"]}
        beklenen = {("GET /", "INFO"): 7, ("GET /yok", "WARNING"): 3, bozuk: 2}
        iste(gruplar == beklenen, f"gruplar {gruplar}")

    def nginx(self):
        ayar = self.yaz("nginx.conf", NGINX.format(k=self.k))
        self.calistir("nginx", "-c", ayar)
        try:
            self.istekler(18080)
        finally:
            self.calistir("nginx", "-c", ayar, "-s", "quit")
            time.sleep(1)
        self.erisim_logu("nginx-erisim.log", ("GET /arka/<NUM>", "ERROR"))
        rapor = self.rapor(self.yol("nginx-hata.log"))
        hatalar = {s["level"]: s["count"] for s in rapor["patterns"]["rows"] if s["level"] == "ERROR"}
        iste(rapor["levels"].get("ERROR") == 5, f"seviyeler {rapor['levels']} {hatalar}")
        iste(rapor["orphan_lines"] == 0, "sahipsiz satır")

    def apache(self):
        cgi = self.yaz("cgi/arka", "#!/bin/sh\necho bozuk\n")
        os.chmod(cgi, 0o755)
        ayar = self.yaz("apache.conf", APACHE.format(k=self.k))
        self.calistir("apache2", "-f", ayar, "-k", "start")
        time.sleep(1)
        try:
            self.yaz("www/index.html", "merhaba")
            for yol, kez in (("/index.html", 7), ("/yok", 3), ("/cgi/arka", 2)):
                for _ in range(kez):
                    self.calistir("curl", "-s", "-o", "/dev/null", f"http://127.0.0.1:18081{yol}")
        finally:
            self.calistir("apache2", "-f", ayar, "-k", "stop")
            time.sleep(1)
        rapor = self.rapor(self.yol("apache-erisim.log"))
        gruplar = {(s["pattern"], s["level"]): s["count"] for s in rapor["patterns"]["rows"]}
        iste(gruplar == {("GET /index.html", "INFO"): 7, ("GET /yok", "WARNING"): 3,
                         ("GET /cgi/arka", "ERROR"): 2}, f"gruplar {gruplar}")
        rapor = self.rapor(self.yol("apache-hata.log"))
        iste(rapor["levels"].get("ERROR", 0) >= 2, f"seviyeler {rapor['levels']}")
        iste(rapor["orphan_lines"] == 0, "sahipsiz satır")

    def postgresql(self):
        """The session before the level (`log_line_prefix`): the default, Debian and Ubuntu, the
        example of the manual, pgBadger, Google Cloud, Zalando's image for Kubernetes, Amazon RDS;
        the JSON log; and syslog, read from systemd's journal as lines and as JSON."""
        dizin = sorted(glob.glob("/usr/lib/postgresql/*/bin"))[-1]
        veri = self.yol("pg")
        self.calistir(f"{dizin}/initdb", "-D", veri, "-A", "trust", "-U", "magaza")
        onekler = ["%m [%p] ", "%m [%p] %q%u@%d ", "%m [%p] %q%u@%d/%a ",
                   "%t [%p]: user=%u,db=%d,app=%a,client=%h ", "%m [%p]: [%l-1] db=%d,user=%u ",
                   "%t [%p]: [%l-1] %c %x %d %u %a %h ", "%t:%r:%u@%d:[%p]:"]
        ayarlar = [f"log_line_prefix = '{onek}'" for onek in onekler]
        ayarlar.append(f"log_destination = 'jsonlog'\nlogging_collector = on\n"
                       f"log_directory = '{self.k}'\nlog_filename = 'pg-nesne.log'")
        ayarlar.append("log_destination = 'syslog'\nlogging_collector = off\nlog_line_prefix = ''")
        baslangic = int(time.time())
        for no, ayar in enumerate(ayarlar):
            log = self.yol(f"pg-{no}.log")
            with open(f"{veri}/postgresql.conf", "a") as dosya:
                dosya.write(f"{ayar}\n")
            self.calistir("sh", "-c", f"{dizin}/pg_ctl -D {veri} -l {log} -w "
                          f"-o '-p 15432 -k {self.k}' start >/dev/null 2>&1")
            try:
                self.hatali_sorgular("psql", "-h", self.k, "-p", 15432, "-U", "magaza")
            finally:
                self.calistir(f"{dizin}/pg_ctl", "-D", veri, "-m", "fast", "-w", "stop")
            if "syslog" not in ayar:
                self.postgresql_logu(self.yol("pg-nesne.json") if "jsonlog" in ayar else log, ayar)
        time.sleep(1)
        for bicim in ("short", "json"):
            self.postgresql_logu(self.yaz(f"pg-syslog-{bicim}.log", self.calistir(
                "sudo", "journalctl", "-t", "postgres", f"--since=@{baslangic}", "-o", bicim,
                "--no-pager", "-q").stdout), f"syslog, {bicim}")

    def debian_postgresql(self):
        """The cluster of Debian's package, with its own settings."""
        oku = lambda: self.calistir("sudo", "sh", "-c",
                                    "cat /var/log/postgresql/postgresql-*-main.log", dogrula=False).stdout
        onceki = len(oku())
        self.calistir("sudo", "systemctl", "start", "postgresql")
        self.hatali_sorgular("sudo", "-u", "postgres", "psql")
        self.calistir("sudo", "systemctl", "stop", "postgresql")
        metin = oku()[onceki:]
        iste("@postgres ERROR:  " in metin, "Debian'ın öneki")
        self.postgresql_logu(self.yaz("pg-debian.log", metin), "Debian")

    def hatali_sorgular(self, *psql):
        for no in range(5):
            self.calistir(*psql, "-c", f"select tutar{no} from siparis", "postgres", dogrula=False)
        self.calistir(*psql, "-c", "select 1", "olmayan", dogrula=False)

    def postgresql_logu(self, yol, ayar):
        """Every line with a level is a record: five errors in one group and a failed connection."""
        seviyeli = re.compile(r'\{"timestamp"|\d{4}-.*?[ :](DEBUG|LOG|INFO|NOTICE|WARNING|ERROR|FATAL|PANIC):  '
                              r'|.*?( postgres\[\d+\]: |"MESSAGE":")\[\d+-1\] ')
        with open(yol) as dosya:
            kayit = sum(1 for satir in dosya if seviyeli.match(satir))
        rapor = self.rapor(yol)
        iste(rapor["records"] == kayit, f"{ayar}: {rapor['records']} / {kayit} kayıt")
        iste(rapor["levels"].get("ERROR") == 5 and rapor["levels"].get("CRITICAL") == 1,
             f"{ayar}: seviyeler {rapor['levels']}")
        hatalar = [s["count"] for s in rapor["patterns"]["rows"] if s["level"] == "ERROR"]
        iste(hatalar == [5], f"{ayar}: hataların grupları {hatalar}")
        iste(rapor["orphan_lines"] == 0, f"{ayar}: sahipsiz satır")

    def mysql(self):
        self.calistir("sudo", "systemctl", "start", "mysql")
        self.calistir("sudo", "systemctl", "stop", "mysql")
        log = self.yol("mysql.log")
        self.calistir("sudo", "sh", "-c", f"cat /var/log/mysql/error.log > {log}")
        with open(log) as dosya:
            satir = [s for s in dosya if re.match(r"\d{4}-", s)]
        rapor = self.rapor(log)
        iste(satir and rapor["records"] == len(satir), f"{rapor['records']} / {len(satir)} kayıt")

    # --- The system ---

    def syslog(self):
        """The machine's own log, in the forms journalctl and rsyslog write."""
        for no in range(5):
            self.calistir("logger", "-t", "magaza", "-p", "user.err", f"siparis {no} kaydedilemedi")
        time.sleep(1)
        for bicim in ("short", "short-iso", "short-iso-precise"):
            log = self.yaz(f"journal-{bicim}.log", self.calistir(
                "sudo", "journalctl", "-t", "magaza", "-t", "systemd", "-o", bicim, "-n", "400",
                "--no-pager", "-q").stdout)
            rapor = self.rapor(log)
            bulunan = [s["count"] for s in rapor["patterns"]["rows"]
                       if s["pattern"] == "magaza: siparis <NUM> kaydedilemedi"]
            iste(bulunan == [5], f"{bicim}: {bulunan}")
            iste(rapor["orphan_lines"] == 0, f"{bicim}: sahipsiz satır")
        log = self.yol("syslog")
        self.calistir("sudo", "sh", "-c", f"cat /var/log/syslog > {log}")
        rapor = self.rapor(log)
        with open(log, errors="replace") as dosya:
            satir = sum(1 for _ in dosya)
        iste(rapor["orphan_lines"] == 0 and rapor["records"] > satir * 0.9,
             f"{rapor['records']} / {satir} kayıt, {rapor['orphan_lines']} sahipsiz")

    def journal_json(self):
        """systemd's journal as JSON: every message is a record. Its level is the priority, unless the
        message writes a level of its own, as Docker's do: those are checked against that one."""
        satirlar = {}
        for secim in ([], ["-t", "dockerd", "-t", "containerd"]):
            ham = self.calistir("sudo", "journalctl", *secim, "--no-pager", "-q", "-n", "2000", "-o", "json")
            satirlar |= {s["__CURSOR"]: s for s in map(json.loads, ham.stdout.splitlines())}
        satirlar = [s for s in satirlar.values() if isinstance(s.get("MESSAGE"), str) and s["MESSAGE"]]
        log = self.yaz("journal.json", "".join(json.dumps(s) + "\n" for s in satirlar))
        rapor = self.rapor(log)
        # PostgreSQL sends a record in parts; the later ones belong to the first
        parca = re.compile(r"\[\d+-(?!1\])\d+\] ")
        kayit = sum(1 for s in satirlar
                    if s.get("SYSLOG_IDENTIFIER") != "postgres" or not parca.match(s["MESSAGE"]))
        iste(len(satirlar) > 100 and rapor["records"] == kayit,
             f"{rapor['records']} / {kayit} kayıt, {len(satirlar)} satır")
        adlar = ["EMERGENCY", "ALERT", "CRITICAL", "ERROR", "WARNING", "NOTICE", "INFO", "DEBUG"]
        # A word, and not one that may be a level or the start of a time or a field
        duz = re.compile(r"(?!(?i:emerg|alert|crit|err|warn|notice|info|debug|trace|fatal|panic|fail|severe))"
                         r"(?![IWEF]\d{4} )[A-Za-z][\w.-]*[ :]")
        logfmt = re.compile(r'time="[^"]+" level=(\w+) ')
        turler = {"oncelik": ([], lambda s: adlar[int(s.get("PRIORITY", 6))]),
                  "logfmt": ([], lambda s: logfmt.match(s["MESSAGE"])[1].upper())}
        for satir in satirlar:
            if logfmt.match(satir["MESSAGE"]):
                turler["logfmt"][0].append(satir)
            elif duz.match(satir["MESSAGE"]):
                turler["oncelik"][0].append(satir)
        for ad, (secilen, seviye) in turler.items():
            iste(len(secilen) > 3, f"{ad}: {len(secilen)} kayıt")
            beklenen = {}
            for satir in secilen:
                beklenen[seviye(satir)] = beklenen.get(seviye(satir), 0) + 1
            rapor = self.rapor(self.yaz(f"journal-{ad}.json",
                                        "".join(json.dumps(s) + "\n" for s in secilen)))
            iste(rapor["levels"] == beklenen, f"{ad}: seviyeler {rapor['levels']}, beklenen {beklenen}")

    def kubectl_klog(self):
        """klog, the library of the components of Kubernetes."""
        hata = self.calistir("kubectl", "--server=http://127.0.0.1:9", "-v=9", "get", "pods",
                             dogrula=False).stderr
        satirlar = [s for s in hata.splitlines() if re.match(r"[IWEF]\d{4} \d\d:", s)]
        rapor = self.rapor(self.yaz("klog.log", hata))
        iste(len(satirlar) > 3 and rapor["records"] == len(satirlar),
             f"{rapor['records']} / {len(satirlar)} kayıt")
        sayi = sum(s[0] == "E" for s in satirlar)
        iste(rapor["levels"].get("ERROR", 0) == sayi, f"hatalar {rapor['levels']} / {sayi}")
        iste(rapor["time_range"]["newest"][:4] == time.strftime("%Y"), "yıl")

    def gelistirme_sunuculari(self):
        """The servers that come with PHP and Python."""
        self.yaz("gel/index.php", "<?php echo 'a';")
        self.yaz("gel/hata.php", "<?php throw new RuntimeException('patladi');")
        for ad, komut, yollar in (
                ("php", ["php", "-d", "display_errors=0", "-d", "log_errors=1", "-S", "127.0.0.1:8191"],
                 {"/index.php": 200, "/hata.php": 500}),
                ("python", ["python3", "-m", "http.server", "8192", "--bind", "127.0.0.1"],
                 {"/index.php": 200, "/yok": 404})):
            kapi = 8191 if ad == "php" else 8192
            with open(self.yol(f"{ad}-sunucu.log"), "w") as log:
                sunucu = subprocess.Popen(komut, cwd=self.yol("gel"), stdout=log, stderr=log)
                time.sleep(2)
                for yol in yollar:
                    for _ in range(4):
                        self.calistir("curl", "-s", "-o", "/dev/null", f"http://127.0.0.1:{kapi}{yol}?a=1")
                sunucu.terminate()
                sunucu.wait(20)
            satirlar = self.rapor(self.yol(f"{ad}-sunucu.log"))["patterns"]["rows"]
            gruplar = {s["pattern"]: (s["level"], s["count"]) for s in satirlar}
            if ad == "php":
                siniflar = [s["count"] for s in satirlar
                            if (s["exception"] or {}).get("class") == "RuntimeException"]
                iste(siniflar == [4], f"php istisnası {siniflar}")
            for yol, durum in yollar.items():
                seviye = {200: "INFO", 404: "WARNING", 500: "ERROR"}[durum]
                iste(gruplar.get(f"GET {yol}") == (seviye, 4), f"{ad} {yol}: {gruplar.get(f'GET {yol}')}")

    def docker_gunlugu(self):
        log = self.yaz("docker.log", self.calistir(
            "sudo", "journalctl", "-u", "docker", "-o", "cat", "--no-pager", "-q").stdout)
        with open(log) as dosya:
            satir = sum(1 for s in dosya if s.startswith("time="))
        rapor = self.rapor(log)
        iste(satir > 3 and rapor["records"] == satir, f"{rapor['records']} / {satir} kayıt")

    def kapsayicilar(self):
        """A log is the same log after a container has written it. The image is built here from one
        static program that prints a file; nothing is pulled."""
        klasor = self.yol("kap")
        self.yaz("kap/yaz.go", KAPSAYICI)
        satirlar = []
        for no in range(400):
            uzun = "s" * 60_000 if no % 100 == 7 else "kısa"
            satirlar.append(f'[2026-12-29 10:{no // 60:02}:{no % 60:02}] production.ERROR: Sipariş {no} "a\\b" {uzun}')
            satirlar += ["[stacktrace]", "#0 /srv/app/Odeme.php(42): al()", ""]
        laravel = self.yaz("kap/laravel.log", "\n".join(satirlar) + "\n")
        betik = self.yaz("kap/varsayilan.py", PYTHON.replace("filename=sys.argv[1], ", "").replace(
            ", format=sys.argv[2]", ""))
        # Docker splits long lines by bytes: a letter of two bytes on the border is lost, and only it
        harfli = self.yaz("kap/harfli.log", "[2026-12-29 10:00:00] production.ERROR: " + "ş" * 30_000 + "\n")
        python = self.yaz("kap/python.log", self.calistir("python3", betik).stderr)
        self.calistir("go", "build", "-o", "yaz", "yaz.go", cwd=klasor,
                      env={**os.environ, "CGO_ENABLED": "0", "GOFLAGS": "-mod=mod"})
        self.yaz("kap/Dockerfile", "FROM scratch\nCOPY yaz laravel.log python.log harfli.log /\n")
        self.yaz("kap/compose.yaml", "services:\n" + "".join(
            f'  {ad}:\n    image: veylog-deneme\n    command: ["/yaz", "/{ad}.log"]\n'
            for ad in ("laravel", "python")))
        for arac in ("docker", "podman"):
            self.calistir(arac, "build", "-t", "veylog-deneme", klasor)

        beklenen = self.rapor(laravel)
        iste(beklenen["records"] == 400, f"{beklenen['records']} kayıt")

        def ayni(yol, alanlar=("records", "levels", "time_range", "patterns", "orphan_lines")):
            for sonuc in (self.rapor(yol), self.rapor("-", girdi=yol)):
                for alan in alanlar:
                    iste(sonuc[alan] == beklenen[alan], f"{os.path.basename(yol)}: {alan}")

        for ad in ("laravel", "python"):
            self.calistir("docker", "run", "--name", f"veylog-{ad}", "veylog-deneme", "/yaz", f"/{ad}.log")
            yer = self.calistir("docker", "inspect", "-f", "{{.LogPath}}", f"veylog-{ad}").stdout.strip()
            json_log, cri_log = self.yol(f"docker-{ad}.log"), self.yol(f"podman-{ad}.log")
            self.calistir("sudo", "sh", "-c", f"cat {yer} > {json_log}")
            self.calistir("podman", "run", "--log-driver", "k8s-file", "--log-opt", f"path={cri_log}",
                          "veylog-deneme", "/yaz", f"/{ad}.log")
            if ad == "laravel":
                ayni(json_log)
                ayni(cri_log)
            else:
                # Python's default layout has no time; the container's log has
                for log in (json_log, cri_log):
                    self.magaza(log, "magaza.odeme: ", "ValueError", "varsayilan.py")
        self.calistir("docker", "run", "--name", "veylog-harfli", "veylog-deneme", "/yaz", "/harfli.log")
        yer = self.calistir("docker", "inspect", "-f", "{{.LogPath}}", "veylog-harfli").stdout.strip()
        ham = self.calistir("sudo", "cat", yer).stdout
        metin = "".join(json.loads(s)["log"] for s in ham.splitlines())
        with open(harfli, encoding="utf-8") as dosya:
            asil = dosya.read()
        bozuk = metin.count("\ufffd")
        iste(metin.count("ş") + bozuk // 2 == asil.count("ş"), f"{bozuk} bozuk harf")
        sonuc, tam = self.rapor(self.yaz("docker-harfli.log", ham)), self.rapor(harfli)
        iste(sonuc["records"] == 1 and sonuc["orphan_lines"] == 0, "harfli: kayıtlar")
        iste((sonuc["patterns"] == tam["patterns"]) == (bozuk == 0), f"harfli: {bozuk} bozuk harf")
        cri_log = self.yol("podman-harfli.log")
        self.calistir("podman", "run", "--log-driver", "k8s-file", "--log-opt", f"path={cri_log}",
                      "veylog-deneme", "/yaz", "/harfli.log")
        iste(self.rapor(cri_log)["patterns"] == tam["patterns"], "harfli: podman")
        print(f"  docker: 60 KB'lık satırda {bozuk} bozuk harf")
        # Docker writes the time again in the middle of a line it has split
        ayni(self.yaz("docker-zamanli.log",
                      self.calistir("docker", "logs", "-t", "veylog-laravel").stdout),
             ("records", "levels", "time_range", "orphan_lines"))
        compose = lambda *komut: self.calistir("docker", "compose", *komut, cwd=klasor).stdout
        compose("up", "-d")
        self.calistir("docker", "wait", "kap-laravel-1", "kap-python-1")
        metin = compose("logs", "laravel")
        iste(metin.startswith("laravel-1  | "), "docker compose'un öneki")
        ayni(self.yaz("compose.log", metin))
        utf16 = self.yol("utf16.log")
        self.calistir("pwsh", "-NoProfile", "-Command",
                      f"Get-Content {self.yol('compose.log')} | Out-File -Encoding unicode {utf16}")
        with open(utf16, "rb") as dosya:
            iste(dosya.read(2) == b"\xff\xfe", "UTF-16 değil")
        ayni(utf16)
        compose("down")

    def cloud_init(self):
        log = self.yol("cloud-init.log")
        self.calistir("sudo", "sh", "-c", f"cat /var/log/cloud-init.log > {log}")
        with open(log, errors="replace") as dosya:
            satir = sum(1 for s in dosya if re.match(r"\d{4}-\d\d-\d\d .*\[[A-Z]+\]: ", s))
        rapor = self.rapor(log)
        iste(satir > 100 and rapor["records"] == satir, f"{rapor['records']} / {satir} kayıt")

    # --- Compressed files ---

    def sikistirma(self):
        """The report of a compressed log is that of the log."""
        duz = self.yol("siki/a.log")
        with open(self.yaz("siki/a.log", ""), "w") as dosya:
            for no in range(120_000):
                seviye = "ERROR" if no % 97 == 0 else "INFO"
                dosya.write(f"[2026-12-{1 + no // 5000:02} {no // 250 % 20:02}:{no // 5 % 50 + 10}:"
                            f"{no % 60:02}] production.{seviye}: siparis {no * 7919 % 100003} "
                            f"durumu {no % 13}\n")
        beklenen = self.rapor(duz)
        beklenen.pop("file")
        eksik = []
        for ad, komut in {
                "gz": "gzip -c", "gz9": "gzip -9c", "pigz.gz": "pigz -c", "xz": "xz -c",
                "xz9": "xz -9ec", "xzt": "xz -T4 --block-size=1MiB -c", "bz2": "bzip2 -c",
                "pbz2": "pbzip2 -c", "zst": "zstd -qc", "zst19": "zstd -q -19 --long=27 -c",
                "zstf": "zstd -q --fast=3 -c", "pzst": "pzstd -qc", "lz4": "lz4 -qc",
                "bagli.lz4": "lz4 -q9 -BD -BX -B4 --content-size -c",
                "saglamasiz.lz4": "lz4 -q --no-frame-crc -B5 -c"}.items():
            if shutil.which(komut.split()[0]) is None:
                eksik.append(komut.split()[0])
                continue
            yol = f"{duz}.{ad}"
            self.calistir("sh", "-c", f"{komut} {duz} > {yol}")
            for rapor in (self.rapor(yol), self.boru(yol)):
                rapor.pop("file")
                iste(rapor == beklenen, f"{ad}: rapor başka")
        iste(set(eksik) <= {"pigz", "pbzip2", "pzstd"}, f"araçlar yok: {eksik}")

    def boru(self, yol):
        sonuc = subprocess.run(["sh", "-c", f"cat {yol} | {self.program} --format json --all -"],
                               capture_output=True, timeout=180)
        iste(sonuc.returncode == 0 and not sonuc.stderr, "boru")
        return json.loads(sonuc.stdout)

    def zip_dosyalari(self):
        gunler = []
        for gun in (1, 2, 3):
            gunler.append(self.yaz(f"zip/laravel-{gun}.log", "".join(
                f"[2026-12-0{gun} 10:{no // 60:02}:{no % 60:02}] a.ERROR: siparis {no} gun\n"
                for no in range(3000))))
        beklenen = self.rapor(*gunler)
        with gzip.open(self.yol("zip/laravel-3.log.gz"), "wt") as dosya:
            dosya.write(open(gunler[2]).read())
        adlar = [os.path.basename(g) for g in gunler]
        self.calistir("zip", "-q", "-r", "info-zip.zip", *reversed(adlar), cwd=self.yol("zip"))
        self.calistir("zip", "-q", "karisik.zip", *adlar[:2], "laravel-3.log.gz", cwd=self.yol("zip"))
        for ad, yontem in (("deflate", zipfile.ZIP_DEFLATED), ("bzip2", zipfile.ZIP_BZIP2),
                           ("ham", zipfile.ZIP_STORED)):
            with zipfile.ZipFile(self.yol(f"zip/py-{ad}.zip"), "w", yontem) as paket:
                for yol in gunler:
                    paket.write(yol, os.path.basename(yol))
        if shutil.which("7z"):
            for yontem in ("Deflate", "BZip2"):
                self.calistir("7z", "a", "-tzip", f"-mm={yontem}", f"yedi-{yontem}.zip", *adlar,
                              cwd=self.yol("zip"))
        paketler = sorted(glob.glob(self.yol("zip/*.zip")))
        for yol in paketler:
            rapor = self.rapor(yol)
            iste([d["records"] for d in rapor["files"]] == [3000] * 3, f"{yol}: dosyalar")
            for alan in ("records", "levels", "time_range", "patterns"):
                iste(self.arsivdeki(rapor, alan) == self.arsivdeki(beklenen, alan),
                     f"{os.path.basename(yol)}: {alan}")
        iste(len(paketler) >= 5, f"{len(paketler)} zip")

    def tar_dosyalari(self):
        """Each log in a tar is a log of its own, whatever its name, order and compression."""
        uzun = "cok/" + "uzun-bir-klasor-adi/" * 8
        gunler = []
        for gun in (1, 2, 3):
            gunler.append(self.yaz(f"tar/{uzun}laravel-{gun}.log", "".join(
                f"[2026-12-0{gun} 10:{no // 60:02}:{no % 60:02}] a.ERROR: siparis {no} gun\n"
                for no in range(3000))))
        beklenen = self.rapor(*gunler)
        adlar = [os.path.relpath(g, self.yol("tar")) for g in gunler]
        with gzip.open(gunler[2] + ".gz", "wt") as dosya:
            dosya.write(open(gunler[2]).read())
        ters, karisik = adlar[::-1], [*adlar[:2], adlar[2] + ".gz"]
        paketler = 0
        for bicim in ("gnu", "pax", "oldgnu"):
            for uzanti, sikistiran in (("tar", []), ("tgz", ["-z"]), ("txz", ["-J"]), ("tbz", ["-j"]),
                                       ("tzst", ["--zstd"]), ("tar.lz4", ["-I", "lz4"])):
                for sira, icindeki in (("ters", ters), ("karisik", karisik), ("klasor", None)):
                    if icindeki is None:
                        icindeki = ["--exclude=*.gz", "cok"]
                    yol = self.yol(f"{bicim}-{sira}.{uzanti}")
                    self.calistir("tar", f"--format={bicim}", *sikistiran, "-cf", yol, *icindeki,
                                  cwd=self.yol("tar"))
                    rapor = self.rapor(yol)
                    ad = os.path.basename(yol)
                    iste([d["records"] for d in rapor["files"]] == [3000] * 3, f"{ad}: dosyalar")
                    for alan in ("records", "levels", "time_range", "patterns"):
                        iste(self.arsivdeki(rapor, alan) == self.arsivdeki(beklenen, alan),
                             f"{ad}: {alan}")
                    if sira != "karisik":
                        boru = self.boru(yol)
                        iste(boru["records"] == 9000, f"{ad}: borudan {boru['records']}")
                    paketler += 1
        iste(paketler == 54, f"{paketler} arşiv")

    def hepsi(self):
        """(name, reason or None) of each check."""
        for ad in ("java_util_logging", "python_logging", "php_hata_logu", "go_slog", "go_panik",
                   "ruby_logger", "ruby_istisnasi", "node_hatalari", "dotnet_konsolu", "nginx", "apache", "postgresql",
                   "debian_postgresql", "mysql", "syslog",
                   "docker_gunlugu", "kapsayicilar", "cloud_init", "journal_json",
                   "kubectl_klog", "gelistirme_sunuculari", "sikistirma", "zip_dosyalari",
                   "tar_dosyalari"):
            try:
                getattr(self, ad)()
                yield ad, None
            except Kaldi as kaldi:
                yield ad, str(kaldi)
            except subprocess.CalledProcessError as hata:
                yield ad, f"{os.path.basename(hata.cmd[0])} {hata.returncode}: {hata.stderr[-150:]}"
            except Exception as hata:
                traceback.print_exc()
                yield ad, f"{type(hata).__name__}: {hata}"
