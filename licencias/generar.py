"""Reúne las licencias de las dependencias en TERCEROS.txt. Uso: python licencias/generar.py"""
import json, os, re, subprocess
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
cargo = os.environ.get("CARGO", str(Path.home() / ".cargo/bin/cargo"))
m = json.loads(subprocess.run([cargo, "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"],
                              cwd=raiz, capture_output=True, check=True).stdout)
paquetes = {p["id"]: p for p in m["packages"]}
nodos = {n["id"]: n for n in m["resolve"]["nodes"]}
vistos, cola = set(), [m["resolve"]["root"]]
while cola:  # solo lo que acaba en el ejecutable
    i = cola.pop()
    if i not in vistos:
        vistos.add(i)
        cola += [d["pkg"] for d in nodos[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
textos, lista = {}, []
for p in sorted((paquetes[i] for i in vistos if i != m["resolve"]["root"]), key=lambda p: p["name"]):
    quien = f'{p["name"]} {p["version"]}'
    lista.append(f'{quien} — {p["license"] or "ver texto"} — {p["repository"] or ""}')
    for f in sorted(Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name):
            textos.setdefault(f.read_text("utf8", "replace").strip(), []).append(f"{quien} ({f.name})")
sep = "\n\n" + "=" * 78 + "\n"
salida = "Componentes de terceros incluidos en control-xiaomi.exe\n\n" + "\n".join(lista)
salida += "".join(f"{sep}{chr(10).join(q)}\n{'-' * 78}\n{t}" for t, q in textos.items())
(raiz / "licencias/TERCEROS.txt").write_text(salida + "\n", "utf8", newline="\n")
print(len(lista), "componentes,", len(textos), "textos")
