"""Collects the licences of the dependencies into THIRD-PARTY.txt. Usage: python licenses/generate.py"""
import json, os, re, subprocess
from pathlib import Path

root = Path(__file__).resolve().parent.parent
cargo = os.environ.get("CARGO", str(Path.home() / ".cargo/bin/cargo"))
m = json.loads(subprocess.run([cargo, "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"],
                              cwd=root, capture_output=True, check=True).stdout)
packages = {p["id"]: p for p in m["packages"]}
nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
seen, queue = set(), [m["resolve"]["root"]]
while queue:  # only what ends up in the executable
    i = queue.pop()
    if i not in seen:
        seen.add(i)
        queue += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
texts, names = {}, []
for p in sorted((packages[i] for i in seen if i != m["resolve"]["root"]), key=lambda p: p["name"]):
    who = f'{p["name"]} {p["version"]}'
    names.append(f'{who} — {p["license"] or "see text"} — {p["repository"] or ""}')
    for f in sorted(Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name):
            texts.setdefault(f.read_text("utf8", "replace").strip(), []).append(f"{who} ({f.name})")
sep = "\n\n" + "=" * 78 + "\n"
out = "Third-party components included in control-xiaomi.exe\n\n" + "\n".join(names)
out += "".join(f"{sep}{chr(10).join(q)}\n{'-' * 78}\n{t}" for t, q in texts.items())
(root / "licenses/THIRD-PARTY.txt").write_text(out + "\n", "utf8", newline="\n")
print(len(names), "components,", len(texts), "texts")
