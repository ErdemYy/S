# S — Graphify Kullanımı

Graphify, S deposunun mimari bilgi grafiğidir ([ADR-0009](adr/0009-graphify-development-knowledge-graph.md)). Ürüne gömülmez; geliştirme sürecinde Claude CLI ve geliştiricinin mimariyi sorgulaması içindir.

## 1. Kurulum (doğrulanmış)

| Öğe | Değer |
|---|---|
| Paket | `graphifyy` (PyPI; çift "y" resmi paket adıdır, CLI adı `graphify`) |
| Sürüm | 0.9.123 |
| Kurulum yöntemi | `uv tool` (yalıtılmış ortam) → `graphify`, `graphify-mcp` |
| Yorumlayıcı | `%APPDATA%\uv\tools\graphifyy\Scripts\python.exe` |
| Claude skill | `~/.claude/skills/graphify/SKILL.md` (`/graphify`) |
| MCP | Claude Code oturumunda `graphify` MCP araçları mevcut (`query_graph`, `get_node`, `get_neighbors`, `shortest_path`, `god_nodes`, `import_cycles`, `affected` …) |
| Proje entegrasyonu | `graphify claude install` → `CLAUDE.md` içine `## graphify` bölümü + hook'lar (PreToolUse: Bash/Grep/Read/Glob öncesi grafik hatırlatması; SessionStart: compact). Hook komutları makineye özel mutlak yol içerdiği için Phase 00A'da `.claude/settings.json` → **`.claude/settings.local.json`** (gitignore'lu) taşındı. |

## 2. Kapsam ve hariç tutmalar

Tarama kökü: depo kökü (`C:\Proje\S`). Hariç tutmalar iki katmanlıdır:
1. `.gitignore` (Graphify varsayılan olarak okur).
2. `.graphifyignore` — gizli bilgiler (`.env*`, `*.pem`, `*.key`, `*.pfx`, `secrets/`, `credentials*.json`, `.claude/`), bağımlılıklar ve derleme çıktıları (`node_modules/`, `target/`, `dist/`, `src-tauri/gen/`), ikili/büyük dosyalar, lock dosyaları, `design/references/**`, `graphify-out/`.

Graphify ayrıca kendi hassas dosya dedektörüne sahiptir (`skipped_sensitive`). Hariç tutmanın gerçekten çalıştığı Phase 00'da canary dosyalarla doğrulanmıştır (PHASE_00_REPORT §7).

## 3. Komutlar

| Amaç | Komut | Maliyet |
|---|---|---|
| Kod değişikliği sonrası güncelleme | `graphify update .` | AST, LLM yok |
| Belge değişikliği sonrası güncelleme | Claude içinde `/graphify . --update` | Semantik çıkarım (token) |
| Tam yeniden oluşturma | `/graphify .` (silme sonrası küçülme için `--force`) | Semantik çıkarım |
| Soru | `graphify query "IPC güvenlik sınırı nasıl?"` | Ücretsiz |
| Düğüm açıklama | `graphify explain "s-security"` | Ücretsiz |
| İlişki yolu | `graphify path "Storage Engine" "Recycle Bin"` | Ücretsiz |
| Markdown bölümü | `graphify section "Risk kategorileri"` | Ücretsiz |
| Merkez düğümler | `graphify god-nodes --top 15` | Ücretsiz |
| Import döngüleri | `graphify cycles` | Ücretsiz |
| Etki analizi | `graphify affected "s-core"` | Ücretsiz |
| Görselleştirme | `graphify export html` → `graphify-out/graph.html` | Ücretsiz |

## 4. Zorunlu geliştirme kuralları ve maliyet politikası (Phase 01A)

**Gözlem (Phase 01A incelemesi):**
- Hook'lar (`hook-guard search/read/compact`) yalnızca yerel hatırlatma metni ekler; LLM çağırmaz, analiz yapmaz ve maliyetsizdir. Kod tabanı `graphify/__main__.py` ve `cli.py` üzerinden incelendi.
- Git post-commit hook'u **kurulu değil**.
- Phase 00 ve 00A'da harcanan **424.990 token'ın tamamı** belge semantik çıkarımından geldi. Bu çıkarım alt ajanlarla yapıldı ve önceki "belge değişince `/graphify --update`" kuralı tarafından tetiklendi.

**Kurallar:**
1. Mimari/ilişki sorularında önce grafik sorgulanır (`graphify query/explain/path`, ücretsiz).
2. **Kod değişikliği** → `graphify update .` (deterministik AST, LLM yok, ücretsiz). Kod ekleyen her fazda çalıştırılır.
3. **Belge değişikliği** → semantik çıkarım **otomatik yapılmaz**. Yalnızca şu durumda ve tek bir incremental çalıştırmayla yapılır: faz kapanışında, **mimari belgeler** (ARCHITECTURE, MODULE_CATALOG, IPC_CONTRACTS, DATA_MODEL, SECURITY_MODEL, ADR'ler) değiştiyse ve kullanıcı onayladıysa. Tahmini maliyet: yaklaşık 70–90 bin token / 5–7 belge.
4. **Hariç tutulan içerik** (`.graphifyignore`): rutin faz raporları (`docs/reports/`), türetilmiş belgeler (`contrast-report.md`, `tokens.css`), tasarım aracı ve inceleme çıktıları (`design/studio`, `design/brand`, `design/fonts`), görseller, SVG ve fontlar.
5. Mevcut grafik gereksiz yere yeniden oluşturulmaz. Tam yeniden oluşturma (`--force`) yalnızca dosya silme veya yeniden adlandırma sonrası yapılır.
6. Faz raporu Graphify bölümünde gerçekte ne çalıştırıldığını ve token maliyetini (0 ise 0) belirtir. Bekleyen semantik güncellemeler "beklemede" olarak listelenir.
7. Post-commit hook'u (`graphify hook install`, AST-only) gerçek ürün kodu yazılmaya başladığında (Phase 02) kullanıcı onayıyla değerlendirilir.
8. Yeni bir gizli dosya türü projeye girerse önce `.graphifyignore` dosyasına eklenir.

## 5. Çıktılar ve git

`graphify-out/` klasörünün **tamamı Git dışındadır** (kullanıcı kararı, Phase 01A). Grafik her makinede yerel olarak yeniden üretilir. Depoda yalnızca taşınabilir yapılandırma bulunur: `.graphifyignore`, bu belge ve `CLAUDE.md`'deki kurallar. Makineye özel hook komutları gitignore'lu `.claude/settings.local.json` içindedir.
