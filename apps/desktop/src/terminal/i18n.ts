// Phase 22 — strings of the terminal window (tr + en together). A separate, lightweight page: it does not load the main
// window's dictionaries. Keys that Rust returns for opening a terminal are shared with the Developer Hub.
import { DEV_ERR_TR, DEV_ERR_EN } from "../core/i18n-dev-data";

const TR: Record<string, string> = {
  "tw.tabs": "Terminal oturumları", "tw.new": "Yeni terminal", "tw.split": "Böl", "tw.unsplit": "Bölmeyi kaldır", "tw.find": "Bul", "tw.menu": "Komutlar", "tw.close": "Oturumu kapat", "tw.rename": "Yeniden adlandır",
  "tw.empty.t": "Açık terminal yok", "tw.empty.d": "Terminal sizin Windows haklarınızla çalışır. S, yazdıklarınızı ve ekrandaki çıktıyı kaydetmez.", "tw.project": "Klasör", "tw.noProject": "Kullanıcı klasörü", "tw.shell": "Kabuk", "tw.distro": "WSL sistemi", "tw.open": "Aç",
  "tw.running": "çalışıyor", "tw.exited": "bitti", "tw.exit": "Çıkış kodu {c}", "tw.exitUnknown": "Çıkış kodu bilinmiyor", "tw.closing": "kapanıyor", "tw.mem": "{m} MB", "tw.memTip": "Kabuğun ve içindeki programların belleği (S'den ayrı)",
  "tw.cut": "Daha eski çıktı artık tutulmuyor.", "tw.link": "Terminaldeki bağlantılar buradan açılmaz.",
  "tw.find.ph": "Terminalde ara", "tw.find.next": "Sonraki", "tw.find.prev": "Önceki", "tw.find.none": "Bulunamadı", "tw.find.close": "Kapat",
  "tw.paste.t": "Birden çok satır yapıştırılsın mı?", "tw.paste.d": "Her satır sonu, önündeki komutu çalıştırabilir.", "tw.paste.ok": "Yapıştır", "tw.paste.big": "Metin çok uzun (en çok 200.000 karakter).",
  "tw.busy.t": "Çalışan program var", "tw.busy.d": "Bu oturumda şunlar çalışıyor: {p}. Oturum kapanırsa programa kapanma sinyali gönderilir.", "tw.busy.ok": "Kapat",
  "tw.force.t": "Program kapanmadı", "tw.force.d": "Zorla sonlandırırsanız kaydedilmemiş işi kaybolabilir. Yalnız bu oturumun programları sonlandırılır.", "tw.force.ok": "Zorla sonlandır", "tw.force.no": "Açık bırak",
  "tw.win.t": "Terminal penceresi kapanıyor", "tw.win.d": "{n} oturum hâlâ çalışıyor. Arka planda sürerlerse Geliştirici Merkezi'nden yeniden açabilirsiniz.", "tw.win.keep": "Arka planda sürdür", "tw.win.end": "Oturumları kapat", "tw.win.left": "Bazı programlar kapanmadı. Bunları tek tek kapatın.",
  "tw.cancel": "Vazgeç", "tw.copy": "Kopyala", "tw.selectAll": "Tümünü seç", "tw.clear": "Ekranı temizle", "tw.share": "Seçimi Asistan taslağına ekle", "tw.share.none": "Önce metin seçin.", "tw.copied": "Kopyalandı",
  "tw.next": "Sonraki oturum", "tw.bigger": "Yazıyı büyüt", "tw.smaller": "Yazıyı küçült", "tw.scrollback": "Geri kaydırma satırı", "tw.colors": "Renkler", "tw.colors.auto": "S temasını izle", "tw.colors.dark": "Koyu", "tw.colors.light": "Açık",
  "tw.settings": "Terminal ayarları", "tw.font": "Yazı boyutu", "tw.ask": "S kapanırken çalışan terminaller için sor", "tw.ask.d": "Kapalıysa çalışan terminaller ve geliştirme işlemleri sormadan sonlandırılır.", "tw.save": "Kaydet", "tw.name": "Ad",
  "tw.palette.ph": "Komut veya oturum ara", "tw.hint": "Kopyala: Ctrl+Shift+C · Yapıştır: Ctrl+V · Komutlar: Ctrl+Shift+P",
  "tw.s.powerShell": "Windows PowerShell", "tw.s.pwsh": "PowerShell 7", "tw.s.cmd": "Komut İstemi", "tw.s.gitBash": "Git Bash", "tw.s.wsl": "WSL", "tw.s.claudeCli": "Claude Code", "tw.s.codexCli": "Codex", "tw.s.githubLogin": "GitHub girişi (gh)",
  "errors.internal": "İşlem tamamlanamadı.",
};
const EN: Record<string, string> = {
  "tw.tabs": "Terminal sessions", "tw.new": "New terminal", "tw.split": "Split", "tw.unsplit": "Remove split", "tw.find": "Find", "tw.menu": "Commands", "tw.close": "Close session", "tw.rename": "Rename",
  "tw.empty.t": "No open terminal", "tw.empty.d": "A terminal runs with your Windows rights. S does not record what you type or what it shows.", "tw.project": "Folder", "tw.noProject": "User folder", "tw.shell": "Shell", "tw.distro": "WSL system", "tw.open": "Open",
  "tw.running": "running", "tw.exited": "ended", "tw.exit": "Exit code {c}", "tw.exitUnknown": "Exit code unknown", "tw.closing": "closing", "tw.mem": "{m} MB", "tw.memTip": "Memory of the shell and its programs (separate from S)",
  "tw.cut": "Older output is no longer kept.", "tw.link": "Links in a terminal are not opened from here.",
  "tw.find.ph": "Search the terminal", "tw.find.next": "Next", "tw.find.prev": "Previous", "tw.find.none": "Not found", "tw.find.close": "Close",
  "tw.paste.t": "Paste several lines?", "tw.paste.d": "Each line break can run the command before it.", "tw.paste.ok": "Paste", "tw.paste.big": "The text is too long (200,000 characters at most).",
  "tw.busy.t": "A program is running", "tw.busy.d": "Running in this session: {p}. Closing the session sends the program a closing signal.", "tw.busy.ok": "Close",
  "tw.force.t": "The program did not close", "tw.force.d": "Ending it by force can lose unsaved work. Only the programs of this session are ended.", "tw.force.ok": "End by force", "tw.force.no": "Leave open",
  "tw.win.t": "Closing the terminal window", "tw.win.d": "{n} session(s) are still running. If they go on in the background, you can open them again from the Developer Hub.", "tw.win.keep": "Keep in background", "tw.win.end": "Close sessions", "tw.win.left": "Some programs did not close. Close them one by one.",
  "tw.cancel": "Cancel", "tw.copy": "Copy", "tw.selectAll": "Select all", "tw.clear": "Clear screen", "tw.share": "Add selection to an Assistant draft", "tw.share.none": "Select text first.", "tw.copied": "Copied",
  "tw.next": "Next session", "tw.bigger": "Larger text", "tw.smaller": "Smaller text", "tw.scrollback": "Scrollback lines", "tw.colors": "Colours", "tw.colors.auto": "Follow S's theme", "tw.colors.dark": "Dark", "tw.colors.light": "Light",
  "tw.settings": "Terminal settings", "tw.font": "Text size", "tw.ask": "Ask about running terminals when S quits", "tw.ask.d": "When off, running terminals and development runs are ended without asking.", "tw.save": "Save", "tw.name": "Name",
  "tw.palette.ph": "Search commands or sessions", "tw.hint": "Copy: Ctrl+Shift+C · Paste: Ctrl+V · Commands: Ctrl+Shift+P",
  "tw.s.powerShell": "Windows PowerShell", "tw.s.pwsh": "PowerShell 7", "tw.s.cmd": "Command Prompt", "tw.s.gitBash": "Git Bash", "tw.s.wsl": "WSL", "tw.s.claudeCli": "Claude Code", "tw.s.codexCli": "Codex", "tw.s.githubLogin": "GitHub sign-in (gh)",
  "errors.internal": "The operation could not be completed.",
};
let lang: "tr" | "en" = "tr";
export const setLang = (l: string) => { lang = l === "en" ? "en" : "tr"; document.documentElement.lang = lang; };
const ALL: Record<"tr" | "en", Record<string, string>> = { tr: { ...DEV_ERR_TR, ...TR }, en: { ...DEV_ERR_EN, ...EN } };
export function t(k: string, p: Record<string, string | number> = {}): string {
  return (ALL[lang][k] ?? ALL.tr[k] ?? k).replace(/\{(\w+)\}/g, (_, n: string) => String(p[n] ?? ""));
}
export function err(e: unknown): string {
  const k = (e as { messageKey?: string } | null)?.messageKey;
  return k && k in ALL.tr ? t(k) : t("errors.internal");
}
export const TERM_KEYS = { tr: Object.keys(TR), en: Object.keys(EN) };
