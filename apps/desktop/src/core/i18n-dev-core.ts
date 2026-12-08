// Phase 22 — the few Developer Hub strings other screens need (navigation, Home, S Command, Assistant, Activity, Atlas,
// Automations, Modules, Project Details). The hub's own strings are in i18n-dev.ts and load with it. tr + en together.
import { addDict } from "./i18n";
import { DEV_ERR_EN, DEV_ERR_TR } from "./i18n-dev-data";

const TR: Record<string, string> = {
  ...DEV_ERR_TR,
  "nav.developer": "Geliştirici Merkezi", "cmd.group.developer": "Geliştirme", "mod.n.developer": "Geliştirici Merkezi", "mod.n.terminal": "S Terminal",
  "dvc.cmd.terminal": "Terminal aç", "dvc.cmd.git": "Git Merkezi", "dvc.cmd.services": "Yerel servisler ve portlar", "dvc.cmd.runs": "Çalıştırma profilleri", "dvc.cmd.tests": "Test ve derleme sonuçları", "dvc.cmd.docker": "Docker", "dvc.cmd.tools": "Geliştirme araçları", "dvc.cmd.termShow": "Açık terminalleri göster ({n})",
  "dvc.home.runs": "Çalışan geliştirme işlemi: {n}", "dvc.home.terms": "Açık terminal: {n}", "dvc.home.failed": "Son başarısız: {m}",
  "dvc.prj.t": "Geliştirme", "dvc.prj.d": "Git, çalıştırma profilleri, testler ve terminal", "dvc.prj.open": "Geliştirici Merkezi'nde aç", "dvc.prj.term": "Terminal aç", "dvc.prj.none": "Kayıtlı çalıştırma profili yok.", "dvc.prj.last": "Son sonuç", "dvc.prj.live": "çalışıyor",
  "dvc.ai.t": "AI araçlarını terminalde aç", "dvc.ai.d": "Claude Code veya Codex'i kayıtlı bir projede kendiniz kullanırsınız. Bu, S'nin AI görevlerinden ayrıdır; S terminale hiçbir şey yazmaz.",
  "dev.dk.notRunning": "çalışmıyor", "dev.dk.denied": "erişim yok", "dev.dk.error": "yanıt vermedi", "dev.dk.running": "çalışıyor",
  "dev.rs.queued": "sırada", "dev.rs.running": "çalışıyor", "dev.rs.stopping": "durduruluyor", "dev.rs.passed": "başarılı", "dev.rs.failed": "başarısız", "dev.rs.finished": "bitti, sonuç okunamadı", "dev.rs.cancelled": "durduruldu", "dev.rs.timedOut": "süre doldu", "dev.rs.interrupted": "S kapandığı için yarıda kaldı",
  "dev.runw.projectCode": "Proje klasöründeki kod sizin Windows haklarınızla çalışır. Yalnız güvendiğiniz projelerde onaylayın.", "dev.runw.installs": "Bu komut paket indirip kurabilir ve proje dosyalarını değiştirebilir.", "dev.runw.compose": "Container başlatabilir veya oluşturabilir. S imaj indirmez ve derlemez.", "dev.runw.venv": "Projenin kendi sanal ortamındaki Python kullanılır.",
  "uni.ev.dev.testPassed": "Testler geçti", "uni.ev.dev.testFailed": "Testler başarısız", "uni.ev.dev.buildDone": "Derleme tamamlandı", "uni.ev.dev.buildFailed": "Derleme başarısız", "uni.ev.dev.serviceEnded": "Yerel servis durdu", "uni.ev.dev.runEnded": "Çalıştırma bitti",
  "au.fx.runProfile": "onayladığınız bir geliştirme profilini başlatır", "au.ev.developer": "Geliştirici Merkezi", "au.note.notConfirmed": "Bu profil henüz Geliştirici Merkezi'nde onaylanmadı veya onaydan sonra değişti.", "au.live.noRefs.profiles": "Onaylanmış çalıştırma profili yok. Geliştirici Merkezi'nde bir profil oluşturup bir kez onaylayın.",
};
const EN: Record<string, string> = {
  ...DEV_ERR_EN,
  "nav.developer": "Developer Hub", "cmd.group.developer": "Development", "mod.n.developer": "Developer Hub", "mod.n.terminal": "S Terminal",
  "dvc.cmd.terminal": "Open a terminal", "dvc.cmd.git": "Git Center", "dvc.cmd.services": "Local services and ports", "dvc.cmd.runs": "Run profiles", "dvc.cmd.tests": "Test and build results", "dvc.cmd.docker": "Docker", "dvc.cmd.tools": "Development tools", "dvc.cmd.termShow": "Show open terminals ({n})",
  "dvc.home.runs": "Development runs active: {n}", "dvc.home.terms": "Open terminals: {n}", "dvc.home.failed": "Last failure: {m}",
  "dvc.prj.t": "Development", "dvc.prj.d": "Git, run profiles, tests and terminal", "dvc.prj.open": "Open in the Developer Hub", "dvc.prj.term": "Open a terminal", "dvc.prj.none": "No run profile yet.", "dvc.prj.last": "Last result", "dvc.prj.live": "running",
  "dvc.ai.t": "Open AI tools in a terminal", "dvc.ai.d": "You use Claude Code or Codex yourself in a registered project. This is separate from S's AI tasks; S types nothing into the terminal.",
  "dev.dk.notRunning": "not running", "dev.dk.denied": "no access", "dev.dk.error": "did not answer", "dev.dk.running": "running",
  "dev.rs.queued": "waiting", "dev.rs.running": "running", "dev.rs.stopping": "stopping", "dev.rs.passed": "passed", "dev.rs.failed": "failed", "dev.rs.finished": "ended, result not readable", "dev.rs.cancelled": "stopped", "dev.rs.timedOut": "timed out", "dev.rs.interrupted": "cut off because S closed",
  "dev.runw.projectCode": "Code in the project folder runs with your Windows rights. Confirm only for projects you trust.", "dev.runw.installs": "This command can download and install packages and change project files.", "dev.runw.compose": "Can start or create containers. S neither pulls nor builds images.", "dev.runw.venv": "Uses the Python of the project's own virtual environment.",
  "uni.ev.dev.testPassed": "Tests passed", "uni.ev.dev.testFailed": "Tests failed", "uni.ev.dev.buildDone": "Build finished", "uni.ev.dev.buildFailed": "Build failed", "uni.ev.dev.serviceEnded": "A local service stopped", "uni.ev.dev.runEnded": "A run ended",
  "au.fx.runProfile": "starts a development profile you confirmed", "au.ev.developer": "Developer Hub", "au.note.notConfirmed": "This profile has not been confirmed in the Developer Hub yet, or it changed afterwards.", "au.live.noRefs.profiles": "No confirmed run profile. Create one in the Developer Hub and confirm it once.",
};
addDict(TR, EN);
