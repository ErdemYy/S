// Phase 25 — S Web Intelligence strings other surfaces need (navigation, S Command, Activity Center, Atlas, Assistant,
// Backup, errors produced by Rust). The Studio's own strings are in i18n-res.ts. tr + en together.
import { addDict } from "./i18n";

const TR: Record<string, string> = {
  "nav.research": "Web Intelligence", "mod.n.research": "S Web Intelligence", "cmd.group.research": "Araştırma",
  "resc.home.active": "Araştırma sürüyor: {t}", "resc.home.kept": "{n} kayıtlı araştırma", "resc.home.collections": "{n} araştırma koleksiyonu",
  "resc.cmd.studio": "Research Studio'yu aç", "resc.cmd.new": "Yeni araştırma", "resc.cmd.sessions": "Araştırmalarım", "resc.cmd.collections": "Araştırma koleksiyonları", "resc.cmd.academic": "Akademik araştırma", "resc.cmd.developer": "Geliştirici araştırması", "resc.cmd.providers": "Araştırma sağlayıcıları",
  "uni.ev.research.started": "Araştırma başladı", "uni.ev.research.completed": "Araştırma tamamlandı", "uni.ev.research.partial": "Araştırma kısmi bitti", "uni.ev.research.cancelled": "Araştırma iptal edildi", "uni.ev.research.failed": "Araştırma başarısız",
  
  
  "res.err.invalid": "Araştırma isteği geçersiz.", "res.err.plan": "Plan eksik veya geçersiz.", "res.err.noProvider": "Kullanılabilir arama sağlayıcısı yok. Sağlayıcılar bölümünden bir anahtar ekleyin veya kendi adreslerinizi yazın.", "res.err.privatePage": "Gizli penceredeki sayfalar araştırılmaz.",
  "res.err.notFound": "Araştırma bulunamadı.", "res.err.busy": "Başka bir araştırma sürüyor (aynı anda bir tane).", "res.err.confirm": "Onay bu planla eşleşmiyor veya süresi doldu. Planı yeniden gözden geçirin.", "res.err.aiBudget": "Bu araştırmanın model isteği hakkı doldu.",
  "res.err.full": "Kayıt sınırına ulaşıldı. Eski araştırmaları silin.", "res.err.storage": "Kaydedilemedi.", "res.err.key": "Anahtar geçersiz veya kaydedilemedi.", "res.err.running": "Araştırma sürerken bu değiştirilemez.",
  "res.err.url": "Adres geçersiz.", "res.err.urlLong": "Adres çok uzun.", "res.err.scheme": "Yalnız http ve https adresleri açılır.", "res.err.credentials": "Kullanıcı adı veya parola içeren adresler açılmaz.", "res.err.port": "Bu port araştırma için açılmaz (80, 443, 8080, 8443).",
  "res.err.private": "Yerel ağ, bu bilgisayar veya bulut metadata adresi: araştırma motoru buraya bağlanmaz.", "res.err.resolve": "Ad çözümlenemedi.", "res.err.connect": "Bağlanılamadı.", "res.err.tls": "Güvenli bağlantı kurulamadı (sertifika doğrulanamadı).",
  "res.err.timeout": "Zaman aşımı.", "res.err.cancelled": "İptal edildi.", "res.err.tooLarge": "Yanıt izin verilen boyutu aşıyor.", "res.err.protocol": "Sunucu geçersiz yanıt verdi.", "res.err.encoding": "Desteklenmeyen sıkıştırma.",
  "res.err.downgrade": "https'den http'ye yönlendirme reddedildi.", "res.err.redirect": "Yönlendirme hedefi yok.", "res.err.redirects": "Çok fazla yönlendirme.", "res.err.status": "Sunucu hata döndürdü.", "res.err.contentType": "Bu içerik türü okunmaz.",
  "res.err.pdf": "PDF metni çıkarılamadı.", "res.err.noParser": "Belge ayrıştırıcı (s-knowledge-parse.exe) S'nin yanında yok.", "res.err.noKey": "Bu sağlayıcı için anahtar kaydedilmedi.", "res.err.auth": "Sağlayıcı anahtarı reddetti.",
  "res.err.rate": "Sağlayıcı istek sınırına ulaşıldı.", "res.err.parse": "Sağlayıcı yanıtı okunamadı.", "res.err.noModel": "Assistant'ta bir model seçilmedi (Local Intelligence ile sentez yapılmaz).", "res.err.assistantOff": "Assistant modülü kapalı.",
  "res.err.knowledgeOff": "Knowledge modülü kapalı.", "res.err.knowledge": "Knowledge notu oluşturulamadı.", "res.err.project": "Proje bulunamadı.", "res.err.off": "S Web Intelligence kapalı.", "res.err.testOnly": "Test modunda dış sağlayıcıya bağlanılmaz.",
  "res.log.ai": "Model isteği gönderildi", "res.log.aiFailed": "Model isteği başarısız", "res.log.dedupe": "Aynı kaynağın tekrarları birleştirildi", "res.log.pageChanged": "Sayfa metni onaylanan plandan farklı; kullanılmadı", "res.log.sourceCap": "Kaynak sınırına ulaşıldı",
  "res.stop.bytes": "Toplam veri sınırı doldu", "res.stop.cancelled": "Kullanıcı durdurdu", "res.stop.queries": "Sorgu sınırı doldu", "res.stop.requests": "İstek sınırı doldu", "res.stop.time": "Süre sınırı doldu",
  "res.reason.budget": "Bütçe dolduğu için açılmadı", "res.reason.dynamic": "Sayfa JavaScript ile oluşuyor; metni S Browser'dan aktarabilirsiniz", "res.reason.login": "Giriş gerektiriyor", "res.reason.payment": "Ödeme gerektiriyor",
  "res.un.docs": "Resmî belgeleri bu sürüm hazırlanırken okunamadı; uydurulmamak için eklenmedi.", "res.un.aiSearch": "Maliyet ve veri paylaşımı nedeniyle eklenmedi.", "res.un.scrape": "Arama motoru sonuç sayfalarını kazımak kullanım koşullarına aykırıdır; yapılmaz.",
};
const EN: Record<string, string> = {
  "nav.research": "Web Intelligence", "mod.n.research": "S Web Intelligence", "cmd.group.research": "Research",
  "resc.home.active": "Research running: {t}", "resc.home.kept": "{n} research kept", "resc.home.collections": "{n} research collections",
  "resc.cmd.studio": "Open the Research Studio", "resc.cmd.new": "New research", "resc.cmd.sessions": "My research", "resc.cmd.collections": "Research collections", "resc.cmd.academic": "Academic research", "resc.cmd.developer": "Developer research", "resc.cmd.providers": "Research providers",
  "uni.ev.research.started": "Research started", "uni.ev.research.completed": "Research finished", "uni.ev.research.partial": "Research finished partially", "uni.ev.research.cancelled": "Research cancelled", "uni.ev.research.failed": "Research failed",
  
  
  "res.err.invalid": "The research request is invalid.", "res.err.plan": "The plan is incomplete or invalid.", "res.err.noProvider": "No search provider can be used. Add a key under Providers or write your own addresses.", "res.err.privatePage": "Pages of a private window are not researched.",
  "res.err.notFound": "Research not found.", "res.err.busy": "Another research is running (one at a time).", "res.err.confirm": "The approval does not match this plan or has expired. Review the plan again.", "res.err.aiBudget": "This research has used its model requests.",
  "res.err.full": "The record limit is reached. Delete older research.", "res.err.storage": "Could not be saved.", "res.err.key": "The key is invalid or could not be stored.", "res.err.running": "This cannot change while the research runs.",
  "res.err.url": "The address is invalid.", "res.err.urlLong": "The address is too long.", "res.err.scheme": "Only http and https addresses are opened.", "res.err.credentials": "Addresses with a user name or password are not opened.", "res.err.port": "This port is not opened for research (80, 443, 8080, 8443).",
  "res.err.private": "A local network, this computer or a cloud metadata address: the research engine does not connect there.", "res.err.resolve": "The name could not be resolved.", "res.err.connect": "Could not connect.", "res.err.tls": "No secure connection (the certificate could not be verified).",
  "res.err.timeout": "Timed out.", "res.err.cancelled": "Cancelled.", "res.err.tooLarge": "The answer is larger than allowed.", "res.err.protocol": "The server answered with an invalid response.", "res.err.encoding": "Unsupported compression.",
  "res.err.downgrade": "A redirect from https to http was refused.", "res.err.redirect": "The redirect has no target.", "res.err.redirects": "Too many redirects.", "res.err.status": "The server returned an error.", "res.err.contentType": "This content type is not read.",
  "res.err.pdf": "The PDF text could not be extracted.", "res.err.noParser": "The document parser (s-knowledge-parse.exe) is not next to S.", "res.err.noKey": "No key is stored for this provider.", "res.err.auth": "The provider refused the key.",
  "res.err.rate": "The provider's request limit was reached.", "res.err.parse": "The provider's answer could not be read.", "res.err.noModel": "No model is chosen in the Assistant (Local Intelligence does not synthesise).", "res.err.assistantOff": "The Assistant module is off.",
  "res.err.knowledgeOff": "The Knowledge module is off.", "res.err.knowledge": "The Knowledge note could not be created.", "res.err.project": "Project not found.", "res.err.off": "S Web Intelligence is off.", "res.err.testOnly": "Test mode never connects to an external provider.",
  "res.log.ai": "Model request sent", "res.log.aiFailed": "Model request failed", "res.log.dedupe": "Copies of the same source were merged", "res.log.pageChanged": "The page text differs from the approved plan; not used", "res.log.sourceCap": "Source limit reached",
  "res.stop.bytes": "Total data limit reached", "res.stop.cancelled": "Stopped by the user", "res.stop.queries": "Query limit reached", "res.stop.requests": "Request limit reached", "res.stop.time": "Time limit reached",
  "res.reason.budget": "Not opened: the budget ran out", "res.reason.dynamic": "The page is built by JavaScript; you can send its text from S Browser", "res.reason.login": "Needs a login", "res.reason.payment": "Needs a payment",
  "res.un.docs": "Its official documentation could not be read when this version was built; not added rather than guessed.", "res.un.aiSearch": "Not added because of cost and data sharing.", "res.un.scrape": "Scraping search engine result pages breaks their terms; S does not do it.",
};
addDict(TR, EN);
