# ADR-0021 — Phase 11 S Assistant engine (`s-assistant`)

- **Durum:** Kabul edildi (kullanıcı onayı, 2026-12-04)
- **Tarih:** 2026-12-04
- **İlgili:** ADR-0003 (frontend güvenilmez), ADR-0005 (sırlar), ADR-0006 (iki adımlı işlemler), ADR-0007 (uydurma veri yok), ADR-0012 (React), ADR-0017 (AI), ADR-0018 (Knowledge), ADR-0019 (Automation), ADR-0020 (Activity)

## Bağlam
Phase 01B.3'teki Asistan ekranı demo verisiyle çalışan kural tabanlı bir prototipti. Phase 11 için gereken:
- S'nin gerçek verisini kullanan bir asistan,
- model olmadan da çalışan dürüst bir **Yerel Zekâ**,
- isteğe bağlı model sağlayıcıları (Ollama, OpenAI, Anthropic, Gemini, OpenAI uyumlu).

Asistan dosya sistemine, kabuğa, SQL'e veya serbest HTTP'ye erişmemeli. Hiçbir eylemi kullanıcı onayı olmadan yapmamalı. API anahtarları sızmamalı.

Eski MODULE_CATALOG notu ("Assistant ayrı engine değildir: s-ai + tool registry") geçersizdir. Sağlayıcı istemcisi, onay ve gizlilik kuralları tek bir sınırda toplanmalı. `s-ai`'nin kapsamı (yerel AI araçlarının gözlemi) değişmemeli.

## Karar
1. **Yeni crate `s-assistant`, katman 5.**
   - Bağımlılıkları yalnız `s-core`, `s-persistence` ve `s-security` (artı `windows`: WinHTTP + Credential Manager özellikleri; yeni crate yok).
   - S verisine yalnız kendi tanımladığı `AssistantHost` trait'i üzerinden erişir. IPC kabuğu bu trait'i gerçek engine'lerle uygular (`ShellAssistantHost`). Bağımlılık tersine çevrilir, döngü oluşmaz.
2. **Kapalı, tipli araç kaydı (27 araç).**
   - Her aracın girdi şeması (`additionalProperties: false`), izni, risk etiketi, onay gereksinimi, süre sınırı, yan etkisi ve hata davranışı vardır.
   - Model çağrıları `ToolCall::parse` ile katı biçimde ayrıştırılır. Bilinmeyen araç, bilinmeyen alan, yol/URL biçimli kimlik ve sınır dışı sayı reddedilir.
   - `apply_approved_workspace_plan` ve `execute_approved_automation` modele kapalıdır; yalnız onay kartından çalışır.
   - Okuma araçları engine'lerin mevcut sonuçlarını kullanır. Model için JSON yolsuz ve kompakttır; uzak URL'ler ve kimlik bilgisi taşıyabilecek alanlar çıkarılır.
3. **Yerel Zekâ.**
   - TR/EN deterministik niyet çözümleyici. Türkçe katlama yapar.
   - Varlık eşleştirme yalnız kayıtlı kayıtlarla yapılır: en uzun ad kazanır, eşitlik belirsizlik sayılır ve kullanıcıya sorulur.
   - Tanınmayan istek tahmin edilmez; öneri listesi gösterilir. Yanıtlar model değildir ve UI bunu açıkça söyler.
4. **Eylemler yalnız onay kartıyla.**
   - Kart plan, parametre ve konuşma ile bağlıdır. Tek kullanımlıktır, 10 dakika geçerlidir ve iptal edilebilir.
   - Onay anında plan canlı durumla yeniden çözülür; değiştiyse çalışmaz (`Changed`).
   - Yeni bir istek, aynı konuşmadaki eski kartı geçersiz kılar. Yanıt başına en fazla bir kart oluşur.
   - Modelin bir jeton üretmesi mümkün değildir. Jetonlar geçmişe yazılmaz; yeniden yüklenen kartlar `expired` olur.
   - Yürütme, sahip engine'in mevcut yolundan geçer: launch planı, kapsamlı belge, çalışma alanı planı ve jetonu, otomasyonun kendi onaylı çalıştırması, native Focus, izinli depolama kökü. Yan etkili adım yeniden denenmez.
5. **Ajan sınırları.** Tur başına en fazla 6 araç çağrısı ve 4 model turu. Aynı anda en fazla 2 tur çalışır. Yinelenen çağrı ilk sonuçla yanıtlanır. İptalden sonra yeni araç çalışmaz. Model isteği yalnız hiçbir veri alınmadıysa bir kez yeniden denenir. Model ajan başlatamaz.
6. **Sağlayıcılar.**
   - Ollama yalnız `127.0.0.1:11434` adresini kullanır (düz HTTP, chunked okuyucu). S model indirmez. `-cloud` ile biten modeller dış sağlayıcı sayılır.
   - OpenAI, Anthropic, Gemini ve OpenAI uyumlu sağlayıcılar WinHTTP kullanır: TLS 1.2/1.3, yönlendirme kapalı, çerez kapalı, istek ≤ 512 KiB, yanıt ≤ 4 MiB, zaman aşımı ve iptal (izleyici iş parçacığı handle'ı kapatır).
   - OpenAI uyumlu uç nokta açıkça yapılandırılmalıdır. Kurallar: yalnız `https`, kullanıcı bilgisi/sorgu/fragment yok, yalnız genel IP. Yerel ad sonekleri ve sayısal/hex host'lar reddedilir. Ad her istekten önce yeniden çözülür (DNS rebinding).
   - Genel HTTP vekili yoktur. Modelin yazdığı URL asla getirilmez.
   - Yetenek matrisi her sağlayıcı için `real / synthetic / unverified / notUsed / unsupported` bildirir.
7. **Sırlar.** API anahtarları yalnız Windows Credential Manager'da durur (`S.Assistant/<sağlayıcı>`; test modunda `S.Assistant.test-<etiket>/`). IPC yalnız `keyStored` döndürür. Anahtar SQLite'a, loglara, olaylara ve ön yüz depolamasına girmez. Hata ayrıntıları redakte edilir (anahtar önekleri, bearer, uzun belirteçler, profil yolu).
8. **Gizlilik.**
   - "Yerel izin" ile "dışarı aktarma izni" ayrıdır. Varsayılan `SharePolicy`: hiçbir S verisi dış sağlayıcıya gitmez.
   - Dış sağlayıcıya her mesajdan önce önizleme ve tek kullanımlık onay gerekir. Onay; metne, bağlam seçimine, sağlayıcıya, modele, paylaşım politikasına ve uç noktaya bağlıdır. Bunlardan biri onaydan önce değişirse onay geçersiz olur. Tur sırasında onaylı politika, canlı ayarla kesiştirilir (yalnız daralabilir).
   - Belge metni ve commit konusu gibi üçüncü taraf metni `<untrusted>` bloğunda gider; sahte kapanış etiketleri etkisizleştirilir. Bu tür içerikten sonra oluşan kart `tainted` işaretlenir ve UI uyarır.
9. **Kalıcılık (şema v10).**
   - Tablolar: `assistant_conversations`, `assistant_messages`, `assistant_settings`.
   - "Bu sohbeti kaydetme" ve "geçmişi kaydetme" seçenekleri vardır. Saklama 1–365 gün.
   - Tek sohbet silme tek adımlıdır (UI sorar). Tüm geçmişi temizleme iki adımlıdır.
   - Jetonlar ve ayrıntılı araç satırları yazılmaz. Fiziksel güvenli silme garanti edilmez.
10. **UI.**
    - Onaylı `.as` düzeni korunur; ekran React ile yazıldı (ADR-0012).
    - Model metni güvenli Markdown AST ile React metni olarak basılır: HTML ve script yok, kod blokları çalıştırılmaz, bağlantılar tıklanamaz.
    - Akan metin yalnız kendi bileşenini yeniden çizer.

## Sonuçlar
- Gerçek ücretli API'ler otomatik testlerde kullanılmaz. OpenAI, Anthropic ve Gemini tel biçimleri sentetik akışlarla, WinHTTP yolu yerel bir HTTP sunucusuyla, Ollama gerçek TCP üzerinden sentetik sunucuyla doğrulanır. Gerçek hesapla doğrulama MANUAL kalır (AS-01…).
- Asistan kötü niyetli bir belge veya model çıktısı yüzünden eylem yapamaz: en fazla bir onay kartı oluşur. Kart canlı doğrulamadan geçmedikçe çalışmaz.
- `s-ai` kapsamı değişmedi; S Island native uygulaması Phase 13'tedir. Uygulama içi Island yalnız onay bekleyen kart sayısını gösterir.
