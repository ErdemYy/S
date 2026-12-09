//! Optional external speech recognition (Phase 20A, VOI-09): `POST https://api.openai.com/v1/audio/transcriptions`
//! (multipart `file`, `model`, `language`, `response_format=json` → `{"text": …, "languages": [{"code": …}]}`).
//! Used only after the user's separate, explicit approval; the key is the one already stored for the Assistant in
//! Windows Credential Manager. Only S's official endpoint — never a custom one. One request, no retry, no fallback.
use crate::net::{Cancel, Endpoint, HttpRequest, NetError, Transport};
use serde_json::Value;
use std::time::Duration;

pub const MODEL: &str = "gpt-transcribe";
pub const HOST: &str = "api.openai.com";
/// OpenAI accepts 25 MB; S's longest utterance (120 s, 16 kHz, 16 bit) is under 4 MB.
const MAX_WAV: usize = 8 * 1024 * 1024;
const MAX_REPLY: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub lang: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SttError {
    NoKey,
    /// the key was refused
    Auth,
    /// rate limit or no credit left
    Limit,
    Network,
    Cancelled,
    Failed,
}

fn field(out: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    out.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .as_bytes(),
    );
}

/// The request body. `lang` is "tr" / "en" or empty (detect).
pub fn body(wav: &[u8], lang: &str, boundary: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(wav.len() + 1024);
    field(&mut b, boundary, "model", MODEL);
    field(&mut b, boundary, "response_format", "json");
    if matches!(lang, "tr" | "en") {
        field(&mut b, boundary, "language", lang);
    }
    b.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    b.extend_from_slice(wav);
    b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    b
}

fn parse(reply: &[u8]) -> Option<Text> {
    let v: Value = serde_json::from_slice(reply).ok()?;
    let code = v
        .pointer("/languages/0/code")
        .and_then(Value::as_str)
        .filter(|c| (2..=8).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphabetic()));
    Some(Text {
        text: v.get("text")?.as_str()?.to_owned(),
        lang: code.map(str::to_ascii_lowercase),
    })
}

pub fn transcribe(
    t: &dyn Transport,
    key: &str,
    wav: &[u8],
    lang: &str,
    cancel: &Cancel,
) -> Result<Text, SttError> {
    if wav.is_empty() || wav.len() > MAX_WAV {
        return Err(SttError::Failed);
    }
    let boundary = format!("s-{}", s_security::confirm::random_hex(16));
    let mut data = body(wav, lang, &boundary);
    let ep = Endpoint::official(HOST, "/v1");
    let req = HttpRequest {
        method: "POST",
        endpoint: &ep,
        path: "/audio/transcriptions".into(),
        headers: vec![
            ("Authorization", format!("Bearer {key}")),
            (
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            ),
        ],
        body: Some(&data),
        timeout: TIMEOUT,
        large: true,
    };
    let mut reply = Vec::new();
    let mut too_long = false;
    let r = t.send(&req, cancel, &mut |_, chunk| {
        too_long = reply.len() + chunk.len() > MAX_REPLY;
        if !too_long {
            reply.extend_from_slice(chunk);
        }
        !too_long
    });
    drop(req);
    // the user's recorded speech does not stay in memory after the request
    data.fill(0);
    if cancel.is() {
        return Err(SttError::Cancelled);
    }
    match r {
        Ok(200) if !too_long => parse(&reply).ok_or(SttError::Failed),
        // the provider's error text is never shown or logged (it can quote the request)
        Ok(401 | 403) => Err(SttError::Auth),
        Ok(402 | 429) => Err(SttError::Limit),
        Ok(_) => Err(SttError::Failed),
        Err(NetError::Cancelled) => Err(SttError::Cancelled),
        Err(_) => Err(SttError::Network),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        status: u16,
        reply: &'static str,
        seen: Mutex<Vec<String>>,
    }
    impl Transport for Fake {
        fn send(
            &self,
            r: &HttpRequest<'_>,
            _: &Cancel,
            on: &mut crate::net::OnData<'_>,
        ) -> Result<u16, NetError> {
            let h = r
                .headers
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect::<Vec<_>>()
                .join("\n");
            self.seen.lock().unwrap().push(format!(
                "{} {}{}{}\n{h}\n{}",
                r.method,
                r.endpoint.host,
                r.endpoint.base,
                r.path,
                String::from_utf8_lossy(r.body.unwrap())
            ));
            on(self.status, self.reply.as_bytes());
            Ok(self.status)
        }
    }
    fn fake(status: u16, reply: &'static str) -> Fake {
        Fake {
            status,
            reply,
            seen: Mutex::default(),
        }
    }

    #[test]
    fn one_official_request_with_the_documented_fields() {
        let f = fake(
            200,
            r#"{"text":"Sesi yüzde otuz yap.","languages":[{"code":"tr"}]}"#,
        );
        let t = transcribe(&f, "sk-test-key", b"RIFFdata", "tr", &Cancel::new()).unwrap();
        assert_eq!(t.text, "Sesi yüzde otuz yap.");
        assert_eq!(t.lang.as_deref(), Some("tr"));
        let seen = f.seen.lock().unwrap();
        assert_eq!(seen.len(), 1, "no retry");
        let s = &seen[0];
        assert!(s.starts_with("POST api.openai.com/v1/audio/transcriptions"));
        assert!(s.contains("Authorization: Bearer sk-test-key"));
        for part in [
            "name=\"model\"\r\n\r\ngpt-transcribe\r\n",
            "name=\"response_format\"\r\n\r\njson\r\n",
            "name=\"language\"\r\n\r\ntr\r\n",
            "filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\nRIFFdata\r\n--s-",
        ] {
            assert!(s.contains(part), "{part}");
        }
    }

    #[test]
    fn failures_are_typed_and_carry_no_provider_text() {
        for (status, want) in [
            (401, SttError::Auth),
            (429, SttError::Limit),
            (500, SttError::Failed),
            (302, SttError::Failed),
        ] {
            let f = fake(status, r#"{"error":{"message":"secret detail"}}"#);
            assert_eq!(
                transcribe(&f, "k", b"x", "", &Cancel::new()),
                Err(want),
                "{status}"
            );
        }
        for bad in ["", "not json", r#"{"text":5}"#, r#"{"languages":[]}"#] {
            assert_eq!(
                transcribe(&fake(200, bad), "k", b"x", "", &Cancel::new()),
                Err(SttError::Failed)
            );
        }
        let c = Cancel::new();
        c.cancel();
        assert_eq!(
            transcribe(&fake(200, r#"{"text":"x"}"#), "k", b"x", "", &c),
            Err(SttError::Cancelled)
        );
        // nothing to send / too large: no request at all
        let f = fake(200, "{}");
        assert!(transcribe(&f, "k", b"", "", &Cancel::new()).is_err());
        assert!(transcribe(&f, "k", &vec![0; MAX_WAV + 1], "", &Cancel::new()).is_err());
        assert!(f.seen.lock().unwrap().is_empty());
        // a detected language must look like a code
        assert_eq!(
            parse(br#"{"text":"a","languages":[{"code":"<b>"}]}"#)
                .unwrap()
                .lang,
            None
        );
    }
}
