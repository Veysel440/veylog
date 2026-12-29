"""Other log tools on the same machine and the same log as veylog (`benzer` in profiller.json).

The tools do different jobs, so each gets about the lightest one it can do on the whole log, and
says in its report how many lines it read; a tool that did not read them all fails the run.
Everything is installed on the disposable test machine only: fixed versions, checked by hash.
"""
import hashlib
import json
import os
import subprocess
import sys
import urllib.request

LNAV = ("https://github.com/tstack/lnav/releases/download/v0.14.1/lnav-0.14.1-linux-musl-x86_64.zip",
        "ec1750f0a6962eed6bb85ad4249457894f190e961277c56d69c47eecce9e705e")
GOACCESS = ("https://deb.goaccess.io/pool/main/g/goaccess/goaccess_1.13.1-noble_amd64.deb",
            "987bee9dfe04903f8a13bc24a351dcb42da07a17f064fdd28179940b5b24b00d")
AGRIND = ("https://github.com/rcoh/angle-grinder/releases/download/v0.19.6/"
          "agrind-x86_64-unknown-linux-musl.tar.gz",
          "3fef656554c23980fcbe8e140d97e563b7b53b941b748d366b1ac28a0db1e22b")

# drain3 mines templates from the message; the time and the level are cut off first, as it asks
DRAIN3 = """
import json, sys
from drain3 import TemplateMiner
from drain3.template_miner_config import TemplateMinerConfig
from drain3.masking import MaskingInstruction
ayar = TemplateMinerConfig()
ayar.profiling_enabled = False
ayar.masking_instructions = [MaskingInstruction(r"\\b\\d+\\b", "NUM")]
miner = TemplateMiner(config=ayar)
n = 0
with open(sys.argv[1], encoding="utf-8", errors="replace") as log:
    for satir in log:
        if satir.startswith("[20"):  # not `[stacktrace]`
            miner.add_log_message(satir.split(": ", 1)[-1].rstrip("\\n"))
            n += 1
print(json.dumps({"kayit": n, "kalip": len(miner.drain.clusters)}))
"""


def indir(adres, ozet, yol):
    with urllib.request.urlopen(adres, timeout=120) as yanit:
        veri = yanit.read()
    if hashlib.sha256(veri).hexdigest() != ozet:
        raise RuntimeError(f"özeti tutmuyor: {os.path.basename(adres)}")
    with open(yol, "wb") as dosya:
        dosya.write(veri)
    return yol


def kur(klasor, araclar):
    """Installs the tools the profile asks for; gives their programs."""
    os.makedirs(klasor)

    def calistir(*komut):
        subprocess.run(komut, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    programlar = {"wc": "wc"}
    if "goaccess" in araclar:
        calistir("sudo", "apt-get", "update")
        calistir("sudo", "apt-get", "install", "-y", indir(*GOACCESS, f"{klasor}/goaccess.deb"))
        programlar["goaccess"] = "goaccess"
    if "lnav" in araclar:
        calistir("unzip", "-j", indir(*LNAV, f"{klasor}/lnav.zip"), "*/lnav", "-d", klasor)
        programlar["lnav"] = f"{klasor}/lnav"
    if "agrind" in araclar:
        calistir("tar", "-xzf", indir(*AGRIND, f"{klasor}/agrind.tgz"), "-C", klasor, "agrind")
        programlar["agrind"] = f"{klasor}/agrind"
    if "drain3" in araclar:
        calistir(sys.executable, "-m", "venv", f"{klasor}/venv")
        calistir(f"{klasor}/venv/bin/pip", "install", "-q", "drain3==0.9.11")
        with open(f"{klasor}/madenci.py", "w", encoding="utf-8") as dosya:
            dosya.write(DRAIN3)
        programlar["drain3"] = f"{klasor}/venv/bin/python"
    return programlar


def komut(arac, programlar, klasor, yol):
    """The program and its arguments; the log on standard input for `agrind`."""
    program = programlar[arac.split("-")[0] if arac.startswith("goaccess") else arac]
    if arac.startswith("veylog"):
        return program, ["--format", "json", "--all", yol]
    if arac.startswith("goaccess"):
        is_parcacigi = arac.split("-")[1]
        return program, [yol, "--log-format=COMBINED", "--no-progress", "--no-global-config",
                         f"--jobs={is_parcacigi}", "-o", f"{klasor}/goaccess.json"]
    if arac == "lnav":
        return program, ["-n", "-q", "-c",
                         ";SELECT sc_status, count(*) AS hits FROM access_log GROUP BY sc_status",
                         "-c", ":write-json-to -", yol]
    if arac == "agrind":
        return program, ["--output", "json", "* | apache | count by status"]
    if arac == "drain3":
        return program, [f"{klasor}/madenci.py", yol]
    return program, ["-l", yol]


def okunan(arac, klasor, cikti):
    """How many records the tool says it read."""
    if arac.startswith("goaccess"):
        cikti = f"{klasor}/goaccess.json"
    with open(cikti, encoding="utf-8", errors="replace") as dosya:
        metin = dosya.read()
    if arac == "wc":
        return int(metin.split()[0])
    rapor = json.loads(metin)
    if arac.startswith("veylog"):
        return rapor["records"]
    if arac.startswith("goaccess"):
        return rapor["general"]["valid_requests"]
    if arac == "lnav":
        return sum(satir["hits"] for satir in rapor)
    if arac == "agrind":
        return sum(satir["_count"] for satir in rapor)
    return rapor["kayit"]
