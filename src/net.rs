//! The newest version of the app: `xlr.json` says which one it is (version, fingerprint, size and what's new), and
//! the exe lies next to it. Both come over Windows' own WinHTTP, and nothing is used before its fingerprint matches.
//! The installer uses this file too.
use serde_json::Value;
use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

const HOME: &str = "https://github.com/WEEEEED/inizio-discord-setup/releases/download/xlr";

/// A test copy (its data in `WXLR_DATA`, or the installer's test folder) may ask another place.
fn home() -> Option<String> {
    let test = std::env::var_os("WXLR_DATA").is_some() || std::env::var_os("WXLR_SETUP_ROOT").is_some();
    if test {
        std::env::var("WXLR_HOME").ok()
    } else {
        Some(HOME.into())
    }
}

struct H(*mut c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}
fn ok(h: *mut c_void) -> Option<H> {
    (!h.is_null()).then_some(H(h))
}

/// The whole answer of `url`, at most `cap` bytes. `step` hears how much came and how much there is.
fn get(url: &str, cap: usize, step: &mut dyn FnMut(u64, u64)) -> Option<Vec<u8>> {
    let (tls, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://")?),
    };
    let (host, path) = rest.split_at(rest.find('/')?);
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, if tls { 443 } else { 80 }),
    };
    unsafe {
        let s = ok(WinHttpOpen(w!("InizioXlr"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let _ = WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 20_000);
        let c = ok(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = ok(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        // the list is asked for anew every time, never out of a cache on the way
        WinHttpSendRequest(r.0, Some(&"Cache-Control: no-cache\r\n".encode_utf16().collect::<Vec<_>>()), None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
        let num = |what: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut u32 as *mut c_void), &mut n, std::ptr::null_mut()).ok().map(|_| v)
        };
        if num(WINHTTP_QUERY_STATUS_CODE)? != 200 {
            return None;
        }
        let total = num(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64;
        let mut out = Vec::with_capacity((total as usize).min(cap));
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let mut n = 0u32;
            WinHttpReadData(r.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n).ok()?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > cap {
                return None;
            }
            step(out.len() as u64, total);
        }
        (total == 0 || out.len() as u64 == total).then_some(out)
    }
}

pub fn sha(b: &[u8]) -> Option<[u8; 32]> {
    let mut o = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) }.is_ok().then_some(o)
}
pub fn sha256(b: &[u8]) -> String {
    sha(b).map(|o| o.iter().map(|x| format!("{x:02x}")).collect()).unwrap_or_default()
}

/// True when version `a` is newer than `b` (1.10.0 > 1.9.3).
pub fn newer(a: &str, b: &str) -> bool {
    let p = |v: &str| -> [u32; 3] {
        let mut o = [0; 3];
        for (i, x) in v.split('.').take(3).enumerate() {
            o[i] = x.trim().parse().unwrap_or(0);
        }
        o
    };
    p(a) > p(b)
}

/// `xlr.json`: `{ "version", "sha256", "size", "log": [{ "v", "ar": [..], "en": [..] }] }`
pub fn newest() -> Option<Value> {
    let b = get(&format!("{}/xlr.json", home()?), 1 << 20, &mut |_, _| {})?;
    let v: Value = serde_json::from_slice(&b).ok()?;
    (v["version"].is_string() && v["sha256"].as_str().is_some_and(|s| s.len() == 64)).then_some(v)
}

/// The exe `xlr.json` speaks of. Anything but that exact file is thrown away; a broken download is tried again.
pub fn exe(n: &Value, step: &mut dyn FnMut(u64, u64)) -> Option<Vec<u8>> {
    let (url, sha) = (format!("{}/InizioXlr.exe", home()?), n["sha256"].as_str()?.to_ascii_lowercase());
    for k in 0..3 {
        if k > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        if let Some(b) = get(&url, 64 << 20, step).filter(|b| b.starts_with(b"MZ") && sha256(b) == sha) {
            return Some(b);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("1.10.0", "1.9.3") && newer("2.0.0", "1.99.99") && newer("1.7", "1.6.9"));
        assert!(!newer("1.6.0", "1.6.0") && !newer("1.6.0", "1.6.1") && !newer("", "1.0.0"));
    }

    /// Needs the net: `cargo test --release -- --ignored`
    #[test]
    #[ignore]
    fn comes_from_github() {
        let n = newest().expect("xlr.json");
        let (mut last, mut all) = (0, 0);
        let b = exe(&n, &mut |a, b| (last, all) = (a, b)).expect("the exe");
        assert_eq!(b.len() as u64, n["size"].as_u64().unwrap());
        assert!(last == all && last == b.len() as u64);
    }

    #[test]
    fn fingerprint() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
