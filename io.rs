fn convert(bytes: &[u8], to: &str, from: &str) -> Option<Vec<u8>> {
    let latin = |n: &str| matches!(n, "ISO-8859-1" | "LATIN1" | "ISO8859-1");
    let s = if from == "UTF-8" {
        alloc::borrow::Cow::Borrowed(str::from_utf8(bytes).ok()?)
    } else if latin(from) {
        alloc::borrow::Cow::Owned(bytes.iter().map(|b| *b as char).collect())
    } else {
        encoding_rs::Encoding::for_label(from.as_bytes())?
            .decode_without_bom_handling_and_without_replacement(bytes)?
    };
    match to {
        "UTF-8" => Some(s.into_owned().into_bytes()),
        "UTF-16LE" | "UTF-16" | "UTF-16BE" => Some(
            s.encode_utf16()
                .flat_map(|n| {
                    if to == "UTF-16BE" {
                        n.to_be_bytes()
                    } else {
                        n.to_le_bytes()
                    }
                })
                .collect(),
        ),
        _ if latin(to) => s.chars().map(|ch| u8::try_from(ch as u32).ok()).collect(),
        _ => {
            let (bytes, _, bad) = encoding_rs::Encoding::for_label(to.as_bytes())?.encode(&s);
            (!bad).then(|| bytes.into_owned())
        }
    }
}
fn decode(mut bytes: Vec<u8>, forced: &str) -> Option<(String, String, usize, bool)> {
    let mut b = &bytes[..];
    let mut enc = forced.to_ascii_uppercase();
    let mut bom = false;
    for (mark, name) in [
        (&b"\xef\xbb\xbf"[..], "UTF-8"),
        (&b"\xff\xfe"[..], "UTF-16LE"),
        (&b"\xfe\xff"[..], "UTF-16BE"),
    ] {
        if b.starts_with(mark) && (enc.is_empty() || enc == name) {
            b = &b[mark.len()..];
            enc = name.into();
            bom = true;
            break;
        }
    }
    let validated = enc.is_empty() && str::from_utf8(b).is_ok();
    if enc.is_empty() {
        enc = if validated {
            "UTF-8".into()
        } else {
            use chardetng::*;
            let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
            detector.feed(b, true);
            detector
                .guess(None, Utf8Detection::Deny)
                .name()
                .to_ascii_uppercase()
        }
    }
    let mut s = if enc == "UTF-8" {
        let prefix = bytes.len() - b.len();
        if prefix != 0 {
            bytes.drain(..prefix);
        }
        // Auto-detection already checked these exact bytes.
        if validated {
            unsafe { String::from_utf8_unchecked(bytes) }
        } else {
            String::from_utf8(bytes).ok()?
        }
    } else {
        String::from_utf8(convert(b, "UTF-8", &enc)?).ok()?
    };
    if s.contains('\0') {
        return None;
    }
    let mut bytes = s.into_bytes();
    let eol = normalize(&mut bytes, true);
    if bytes.capacity().saturating_sub(bytes.len()) > 65536 {
        bytes.shrink_to(bytes.len() + 8192);
    }
    // normalize changes ASCII delimiters only.
    s = unsafe { String::from_utf8_unchecked(bytes) };
    Some((s, enc, eol, bom))
}
// Paste keeps standalone CRs, while opening a file normalizes them to LF.
fn normalize(bytes: &mut Vec<u8>, file: bool) -> usize {
    let Some(first) = bytes.iter().position(|&x| x == 13) else {
        return 0;
    };
    let mut eol = 1;
    let mut j = first;
    for i in first..bytes.len() {
        let mut b = bytes[i];
        if b == 13 {
            if bytes.get(i + 1) == Some(&10) {
                eol = 2;
                continue;
            }
            if file {
                b = 10
            }
        }
        bytes[j] = b;
        j += 1;
    }
    bytes.truncate(j);
    eol
}
fn encode(s: &str, enc: &str, eol: usize, bom: bool) -> Option<Vec<u8>> {
    if enc != "UTF-8" && !bom && eol == 0 {
        return convert(s.as_bytes(), enc, "UTF-8");
    }
    let extra = if eol == 2 { count_bytes::<true>(s) } else { 0 };
    let mut v = Vec::with_capacity(s.len() + extra + 3);
    if bom {
        v.extend_from_slice(&[239, 187, 191]);
    }
    if eol == 0 {
        v.extend_from_slice(s.as_bytes());
    } else {
        for b in s.bytes() {
            if b == 10 {
                v.push(13);
                if eol == 1 {
                    continue;
                }
            }
            v.push(b)
        }
    }
    if enc == "UTF-8" {
        Some(v)
    } else {
        convert(&v, enc, "UTF-8")
    }
}
