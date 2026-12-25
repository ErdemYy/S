//! Built-in templates and the closed set of template variables. A template is text: nothing in it runs, reads a file or
//! refers to anything outside the four values below.
use crate::model::Vars;

/// `(key, (Turkish name, body), (English name, body))`
pub type Built = (
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str),
);

pub const BUILT_IN: [Built; 10] = [
    (
        "daily",
        (
            "Günlük not",
            "## Bugünkü hedefler\n\n- [ ] \n\n## Yapılacaklar\n\n- [ ] \n\n## Öğrendiklerim\n\n\n## Proje ilerlemesi\n\n\n## Notlar\n\n\n## Sonraki adımlar\n\n",
        ),
        (
            "Daily note",
            "## Goals for today\n\n- [ ] \n\n## To do\n\n- [ ] \n\n## What I learned\n\n\n## Project progress\n\n\n## Notes\n\n\n## Next steps\n\n",
        ),
    ),
    (
        "project",
        (
            "Proje notu",
            "**Proje:** {{project}}\n**Tarih:** {{date}}\n\n## Amaç\n\n\n## Kararlar\n\n\n## Açık sorular\n\n\n## Sonraki adımlar\n\n- [ ] \n",
        ),
        (
            "Project notes",
            "**Project:** {{project}}\n**Date:** {{date}}\n\n## Goal\n\n\n## Decisions\n\n\n## Open questions\n\n\n## Next steps\n\n- [ ] \n",
        ),
    ),
    (
        "meeting",
        (
            "Toplantı notu",
            "**Tarih:** {{date}} {{time}}\n**Katılanlar:** \n\n## Gündem\n\n- \n\n## Konuşulanlar\n\n\n## Kararlar\n\n- \n\n## Yapılacaklar\n\n- [ ] \n",
        ),
        (
            "Meeting notes",
            "**Date:** {{date}} {{time}}\n**Present:** \n\n## Agenda\n\n- \n\n## Discussion\n\n\n## Decisions\n\n- \n\n## To do\n\n- [ ] \n",
        ),
    ),
    (
        "study",
        (
            "Ders ve çalışma notu",
            "**Konu:** {{title}}\n**Tarih:** {{date}}\n\n## Ana fikirler\n\n- \n\n## Ayrıntılar\n\n\n## Anlamadıklarım\n\n- \n\n## Kendime sorular\n\n1. \n",
        ),
        (
            "Lecture and study notes",
            "**Topic:** {{title}}\n**Date:** {{date}}\n\n## Main ideas\n\n- \n\n## Details\n\n\n## What is unclear\n\n- \n\n## Questions to myself\n\n1. \n",
        ),
    ),
    (
        "research",
        (
            "Araştırma özeti",
            "**Soru:** {{title}}\n**Tarih:** {{date}}\n\n## Bulgular\n\n- \n\n## Kaynaklar\n\n- \n\n## Belirsiz kalanlar\n\n- \n",
        ),
        (
            "Research summary",
            "**Question:** {{title}}\n**Date:** {{date}}\n\n## Findings\n\n- \n\n## Sources\n\n- \n\n## Still uncertain\n\n- \n",
        ),
    ),
    (
        "bug",
        (
            "Hata raporu",
            "**Proje:** {{project}}\n**Tarih:** {{date}}\n\n## Ne oldu\n\n\n## Nasıl tekrarlanır\n\n1. \n\n## Beklenen\n\n\n## Ortam\n\n\n## Kayıt\n\n```\n\n```\n",
        ),
        (
            "Bug report",
            "**Project:** {{project}}\n**Date:** {{date}}\n\n## What happened\n\n\n## Steps to reproduce\n\n1. \n\n## Expected\n\n\n## Environment\n\n\n## Log\n\n```\n\n```\n",
        ),
    ),
    (
        "adr",
        (
            "Mimari karar",
            "- **Durum:** Önerildi\n- **Tarih:** {{date}}\n- **Proje:** {{project}}\n\n## Bağlam\n\n\n## Karar\n\n\n## Sonuçlar\n\n\n## Seçilmeyen yollar\n\n",
        ),
        (
            "Architecture decision",
            "- **Status:** Proposed\n- **Date:** {{date}}\n- **Project:** {{project}}\n\n## Context\n\n\n## Decision\n\n\n## Consequences\n\n\n## Alternatives\n\n",
        ),
    ),
    (
        "journal",
        (
            "Günce",
            "*{{date}} {{time}}*\n\n## Bugün\n\n\n## Aklımda kalan\n\n\n## Yarın\n\n",
        ),
        (
            "Journal",
            "*{{date}} {{time}}*\n\n## Today\n\n\n## What stayed with me\n\n\n## Tomorrow\n\n",
        ),
    ),
    (
        "book",
        (
            "Kitap notu",
            "**Yazar:** \n**Okuma tarihi:** {{date}}\n\n## Ana düşünce\n\n\n## Alıntılar\n\n> \n\n## Düşüncelerim\n\n",
        ),
        (
            "Book notes",
            "**Author:** \n**Read:** {{date}}\n\n## Main idea\n\n\n## Quotes\n\n> \n\n## My thoughts\n\n",
        ),
    ),
    (
        "vocab",
        (
            "İngilizce kelimeler",
            "| Kelime | Anlam | Örnek cümle |\n|---|---|---|\n|  |  |  |\n",
        ),
        (
            "English vocabulary",
            "| Word | Meaning | Example |\n|---|---|---|\n|  |  |  |\n",
        ),
    ),
];

/// One pass: a value is never scanned again, so it cannot smuggle in another variable.
pub fn fill(body: &str, v: &Vars) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    let mut rest = body;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let value = after.find("}}").and_then(|e| {
            let x = match after[..e].trim() {
                "date" => &v.date,
                "time" => &v.time,
                "title" => &v.title,
                "project" => &v.project,
                _ => return None,
            };
            Some((x, e))
        });
        match value {
            Some((x, e)) => {
                out.push_str(x);
                rest = &after[e + 2..];
            }
            None => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
