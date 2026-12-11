"""Builds docs/reviews/COMPREHENSIVE_OPEN_ITEMS_TRACKER.md (Phase 20A).

Text (phase, module, description) comes from docs/QA_OPEN_ITEMS.md; the assessment comes from
docs/reviews/open-items.tsv (id, status, security, ux, work needed, test needed, real environment, evidence, related).
Every id that was open when Phase 20A started stays in the tracker, whatever its status becomes.
"""
import collections, pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
STATUS = ["OPEN", "IN PROGRESS", "FIXED / VERIFIED", "IMPLEMENTED / MANUAL REQUIRED", "BLOCKED BY HARDWARE",
          "BLOCKED BY EXTERNAL PROVIDER", "BLOCKED BY PERMISSION", "UNSUPPORTED WITH EVIDENCE", "USER REVIEW REQUIRED"]
text, sec = {}, "Phase 01B.1"
for line in (root / "docs/QA_OPEN_ITEMS.md").read_text(encoding="utf-8").splitlines():
    if line.startswith("## "):
        sec = line[3:].split(" (")[0].split(" — ")[0].strip()
    m = re.match(r"^\| ([A-Z0-9]+-[0-9]+[a-z]?) \| (.*?) \| (.*?) \| (.*?) \|", line)
    if m:
        text[m[1]] = (sec, m[3].strip(), m[2].strip())
rows, errors = [], []
for n, line in enumerate((root / "docs/reviews/open-items.tsv").read_text(encoding="utf-8").splitlines(), 1):
    if not line.strip() or line.startswith("#"):
        continue
    f = [x.strip() for x in line.split("\t")]
    if len(f) != 9:
        errors.append(f"line {n}: {len(f)} fields"); continue
    if f[0] not in text: errors.append(f"{f[0]}: not in QA_OPEN_ITEMS.md")
    if f[1] not in STATUS: errors.append(f"{f[0]}: status {f[1]!r}")
    if f[1] == "FIXED / VERIFIED" and f[7] in ("", "-"): errors.append(f"{f[0]}: closed without evidence")
    rows.append(f)
ids = [r[0] for r in rows]
errors += [f"duplicate {i}" for i, c in collections.Counter(ids).items() if c > 1]
if errors:
    sys.exit("\n".join(errors))
count = collections.Counter(r[1] for r in rows)
new = [r for r in rows if r[0].startswith("20A-")]
later = [r for r in rows if r[0].startswith("BKP-")]  # Phase 21+: counted apart, the Phase 20A numbers stay comparable
p22 = [r for r in rows if r[0].startswith(("TRM-", "DEV-"))]
p23 = [r for r in rows if r[0].startswith("VIS23-")]
p24 = [r for r in rows if r[0].startswith("BRW-")]
p25 = [r for r in rows if r[0].startswith("WI-")]
p26 = [r for r in rows if r[0].startswith("SES-")]
base = [r for r in rows if r not in later and r not in p22 + p23 + p24 + p25 + p26]
closed = lambda v: sum(r[1] == "FIXED / VERIFIED" for r in v)
out = ["# Kapsamlı Açık Madde İzleyicisi (Phase 20A)", "",
       "Üretilmiştir: `python scripts/open-items-tracker.py`. Elle düzenlenmez. Değerlendirme kaynağı `docs/reviews/open-items.tsv`, madde metni `docs/QA_OPEN_ITEMS.md`.", "",
       f"Başlangıç: **{len(base) - len(new)}** · 20A'da yeni bulunan: **{len(new)}** · kapatılan: **{closed(base)}** · kalan: **{len(base) - closed(base)}**", "",
       f"Phase 21'de eklenen: **{len(later)}** · kapatılan: **{closed(later)}** · Phase 22'de eklenen: **{len(p22)}** · kapatılan: **{closed(p22)}** · Phase 23'te eklenen: **{len(p23)}** · kapatılan: **{closed(p23)}** · Phase 24'te eklenen: **{len(p24)}** · kapatılan: **{closed(p24)}** · Phase 25'te eklenen: **{len(p25)}** · kapatılan: **{closed(p25)}** · Phase 26'da eklenen: **{len(p26)}** · kapatılan: **{closed(p26)}** (aşağıdaki durum tablosu hepsini içerir)", "",
       "| Durum | Sayı |", "|---|---|"] + [f"| {s} | {count[s]} |" for s in STATUS] + ["",
       "Güvenlik / UX: Y = yüksek, O = orta, D = düşük, - = yok.", "",
       "| ID | Faz | Modül | Açıklama | Durum | Güv. | UX | Gerekli geliştirme | Gerekli test | Gerçek ortam | Kapanış kanıtı | İlişkili |",
       "|---|---|---|---|---|---|---|---|---|---|---|---|"]
for r in rows:
    p, mod, d = text[r[0]]
    out.append(f"| {r[0]} | {p} | {mod} | {d} | {' | '.join(r[1:])} |")
(root / "docs/reviews/COMPREHENSIVE_OPEN_ITEMS_TRACKER.md").write_bytes(("\n".join(out) + "\n").encode("utf-8"))
print(len(rows), dict(count))
