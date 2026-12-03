//! Small synthetic fixtures built in memory (no real user documents).
use super::*;
use std::io::Write;

/// Minimal ZIP writer (stored or deflate) for fixtures; `lie` overrides the declared uncompressed size.
pub(crate) fn zip(files: &[(&str, &[u8], bool)], lie: Option<u32>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for (name, data, deflate) in files {
        let comp = if *deflate {
            let mut e =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        } else {
            data.to_vec()
        };
        let size = lie.unwrap_or(data.len() as u32);
        let off = out.len() as u32;
        let method: u16 = if *deflate { 8 } else { 0 };
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0]);
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&[0; 8]); // time, date, crc
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&comp);
        cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cd.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&[0; 8]);
        cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
        cd.extend_from_slice(&[0; 12]);
        cd.extend_from_slice(&off.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

const CORE: &[u8] = br#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="c" xmlns:dc="d"><dc:title>Mimari &amp; Karar</dc:title></cp:coreProperties>"#;

#[test]
fn docx_text_paragraphs_and_entities() {
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE x [<!ENTITY xxe SYSTEM "file:///c:/windows/win.ini">]>
<w:document xmlns:w="w"><w:body><w:p><w:r><w:t>Işık ölçümü</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> &lt;b&gt; &#x130;stanbul &xxe;</w:t></w:r></w:p><w:p><w:r><w:t>İkinci</w:t></w:r></w:p></w:body></w:document>"#;
    let z = zip(&[("word/document.xml", doc.as_bytes(), true), ("docProps/core.xml", CORE, false), ("word/_rels/document.xml.rels", br#"<Relationships><Relationship TargetMode="External" Target="http://example.invalid/x"/></Relationships>"#, true)], None);
    let o = parse(Kind::Docx, &z);
    assert_eq!(o.state, "ok");
    assert_eq!(o.text, "Işık ölçümü\t <b> İstanbul \nİkinci\n");
    assert!(
        !o.text.contains("win.ini") && !o.text.contains("[fonts]"),
        "no DTD/external entity is resolved"
    );
    assert_eq!(o.title.as_deref(), Some("Mimari & Karar"));
}

#[test]
fn pptx_slides_in_numeric_order_and_xlsx_text_cells() {
    let s = |t: &str| {
        format!(r#"<p:sld xmlns:p="p" xmlns:a="a"><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>"#)
    };
    let (s1, s2, s10) = (s("bir"), s("iki"), s("on"));
    let z = zip(
        &[
            ("ppt/slides/slide10.xml", s10.as_bytes(), true),
            ("ppt/slides/slide2.xml", s2.as_bytes(), true),
            ("ppt/slides/slide1.xml", s1.as_bytes(), false),
        ],
        None,
    );
    let o = parse(Kind::Pptx, &z);
    assert_eq!((o.state, o.slides), ("ok", Some(3)));
    let order: Vec<&str> = o.text.split_whitespace().collect();
    assert_eq!(order, vec!["bir", "iki", "on"]);
    let wb = br#"<workbook><sheets><sheet name="B&#252;t&#231;e" sheetId="1"/><sheet name="Notlar" sheetId="2"/></sheets></workbook>"#;
    let ss = br#"<sst><si><t>Gelir</t></si><si><r><t>Gi</t></r><r><t>der</t></r></si></sst>"#;
    let z = zip(
        &[
            ("xl/workbook.xml", wb, true),
            ("xl/sharedStrings.xml", ss, true),
        ],
        None,
    );
    let o = parse(Kind::Xlsx, &z);
    assert_eq!((o.state, o.sheets), ("ok", Some(2)));
    assert!(
        o.text.contains("Bütçe") && o.text.contains("Gelir") && o.text.contains("Gider"),
        "{}",
        o.text
    );
}

#[test]
fn hostile_archives_are_refused() {
    // declared size that does not match the real data
    let z = zip(&[("word/document.xml", b"<w:t>x</w:t>", true)], Some(5));
    assert_eq!(parse(Kind::Docx, &z).state, "corrupt");
    // decompression bomb: 8 MiB of zeros compresses ~1000:1
    let bomb = vec![b'a'; 8 * 1024 * 1024];
    let z = zip(&[("word/document.xml", &bomb, true)], None);
    assert_eq!(parse(Kind::Docx, &z).state, "tooLarge");
    // truncated / garbage / not a zip
    let good = zip(
        &[("word/document.xml", b"<w:p><w:t>a</w:t></w:p>", true)],
        None,
    );
    assert_eq!(parse(Kind::Docx, &good[..good.len() / 2]).state, "corrupt");
    assert_eq!(parse(Kind::Docx, b"PK\x03\x04 nonsense").state, "corrupt");
    assert_eq!(parse(Kind::Docx, b"").state, "corrupt");
    // missing main part
    let z = zip(&[("other.xml", b"<a/>", false)], None);
    assert_eq!(parse(Kind::Docx, &z).state, "corrupt");
    // encrypted OOXML (OLE container with an EncryptionInfo stream) vs. a legacy binary document
    let mut ole = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    ole.extend_from_slice(&[0; 64]);
    assert_eq!(parse(Kind::Docx, &ole).state, "unsupported");
    ole.extend(
        "EncryptionInfo"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes()),
    );
    assert_eq!(parse(Kind::Docx, &ole).state, "passwordProtected");
    // malformed XML
    let z = zip(&[("word/document.xml", b"<w:p><w:t>a</w:p", true)], None);
    assert_eq!(parse(Kind::Docx, &z).state, "corrupt");
    // too many entries
    let names: Vec<String> = (0..MAX_ZIP_ENTRIES + 1).map(|i| format!("f{i}")).collect();
    let files: Vec<(&str, &[u8], bool)> = names
        .iter()
        .map(|n| (n.as_str(), &b""[..], false))
        .collect();
    assert_eq!(parse(Kind::Docx, &zip(&files, None)).state, "tooLarge");
}

/// A one-page PDF with a text layer (Helvetica, WinAnsi), built with correct xref offsets.
pub(crate) fn pdf_fixture(text: &str, encrypt: bool) -> Vec<u8> {
    let stream = format!("BT /F1 18 Tf 72 720 Td ({text}) Tj ET");
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        "<< /Title (Rapor) >>".to_string(),
    ];
    if encrypt {
        objs.push("<< /Filter /Standard /V 2 /R 3 /Length 128 /O <00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff> /U <00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff> /P -4 >>".to_string());
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    let enc = if encrypt {
        format!(
            " /Encrypt {} 0 R /ID [<00112233445566778899aabbccddeeff> <00112233445566778899aabbccddeeff>]",
            objs.len()
        )
    } else {
        String::new()
    };
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R{enc} >>\nstartxref\n{x}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn pdf_text_pages_title_and_failures() {
    let o = parse(Kind::Pdf, &pdf_fixture("Kalibrasyon raporu 2026", false));
    assert_eq!(o.state, "ok", "{o:?}");
    assert!(o.text.contains("Kalibrasyon raporu 2026"), "{:?}", o.text);
    assert_eq!((o.pages, o.title.as_deref()), (Some(1), Some("Rapor")));
    let o = parse(Kind::Pdf, &pdf_fixture("", false));
    assert_eq!(o.state, "noText", "a page without text (e.g. scanned)");
    assert_eq!(parse(Kind::Pdf, b"%PDF-1.4\ngarbage").state, "corrupt");
    assert_eq!(parse(Kind::Pdf, b"not a pdf").state, "corrupt");
    let enc = parse(Kind::Pdf, &pdf_fixture("gizli", true)).state;
    assert!(matches!(enc, "passwordProtected" | "corrupt"), "{enc}");
    assert_ne!(enc, "ok");
}

#[test]
fn output_is_capped() {
    let big = format!("<w:p><w:t>{}</w:t></w:p>", "a".repeat(MAX_TEXT_CHARS + 50));
    let z = zip(&[("word/document.xml", big.as_bytes(), true)], None);
    let o = parse(Kind::Docx, &z);
    assert!(o.truncated && o.text.chars().count() == MAX_TEXT_CHARS);
    assert_eq!(
        parse(Kind::Pdf, &vec![0u8; MAX_INPUT_BYTES + 1]).state,
        "tooLarge"
    );
}
