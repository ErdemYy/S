# S ile Claude Code ve Codex görevleri

S, AI görevlerini senin onayladığın planla ve sağlayıcının resmî komut satırı aracıyla başlatır. Kimlik bilgilerini okumaz, hiçbir zaman merge veya push yapmaz.

## Neyi destekliyor?
| Sağlayıcı | S görev başlatabilir mi? | Neden |
|---|---|---|
| Claude Code | Evet | Her görevin başında Claude'un bildirdiği araçlar, izin kipi ve klasör denetlenir. Onayladığından farklıysa görev durdurulur. |
| Codex | Hayır | Codex, sandbox'ının etkin olduğunu S'nin doğrulayabileceği biçimde bildirmiyor. **Görevi kopyala** ile metni alıp Codex'in kendi oturumunda çalıştırabilirsin. |
| Antigravity, Gemini | Hayır | Yalnız başlatma veya kopyalama. |

Gerçek bir görev Claude aboneliğinin veya API hesabının kullanım limitini harcar. S kalan kotanı bilemez; yalnız Claude'un bildirdiği token sayısını gösterir.

## İlk görev: küçük ve salt okunur
1. Claude Code kurulu ve oturumun açık olmalı. Terminalde `claude` yazarak denetleyebilirsin.
2. Boş bir deneme klasörü oluştur, içine kısa bir `ornek.txt` koy ve klasörü **Projeler** ekranından ekle.
3. **AI Center › Görevler › Yeni görev** ile bir taslak oluştur:
   - Proje: deneme klasörü
   - Sağlayıcı: Claude Code
   - Erişim: **Salt okunur**
   - Zaman aşımı: 2 dk
   - Talimat: "ornek.txt dosyasını oku ve iki cümleyle özetle. Hiçbir dosyayı değiştirme."
4. **Taslağı kaydet** ve ardından **Planla ve onaya gönder** de.
5. Açılan planda gönderilecek tam metni, erişimi ve sınırları oku. **Onayla ve çalıştır** demeden hiçbir şey başlamaz.
6. Görev bitince sonucu **AI Center › İnceleme** bölümünde kabul et veya reddet.

## Dosya değiştiren görev
1. Erişimi **Görev çalışma alanına yazma** seç. Proje bir Git deposu olmalı.
2. **Görev çalışma alanı hazırla…** ayrı bir onay ister. S yeni bir dalda ayrı bir klasör (worktree) açar; senin çalışma klasörüne dokunmaz.
3. Görev bitince **Farkı göster** ile değişiklikleri oku. Değişen dosya listesi Claude'un anlatımından değil, Git'ten gelir.
4. Sonucu kabul etmek birleştirme değildir. S birleştirme komutlarını gösterir; çalıştırmak sana kalır.

Worktree bir güvenlik sandbox'ı değildir, yalnız ayrı bir klasördür.

## Durdurma
- **İptal et** Ctrl+C gönderir. Görev, süreç gerçekten kapanınca "iptal edildi" olur.
- Yanıt vermezse **Süreci durdur…** açılır ve yalnız o görevin süreçlerini sonlandırır.
- S'yi kapatırsan çalışan görev "Yarıda kaldı" olur ve kendiliğinden yeniden başlamaz.
