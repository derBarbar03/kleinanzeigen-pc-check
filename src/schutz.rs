//! Geheimnisse wie die Cert-ID der eBay-API nicht im Klartext speichern: unter Windows mit DPAPI,
//! nur der angemeldete Windows-Nutzer kann sie wieder lesen. Auf anderen Systemen (Entwicklung) als Klartext.

/// Für die Einstellungsdatei: "dpapi:" und Hex unter Windows, sonst "klar:" und der Text. Leer bleibt leer.
pub fn verpacken(klar: &str) -> String {
    if klar.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    {
        if let Some(v) = win::dpapi(klar.as_bytes(), true) {
            return format!("dpapi:{}", v.iter().map(|b| format!("{b:02x}")).collect::<String>());
        }
        // Ohne DPAPI lieber nichts speichern als Klartext
        String::new()
    }
    #[cfg(not(windows))]
    {
        format!("klar:{klar}")
    }
}

/// Gegenstück zu `verpacken`; leer, wenn es nicht zu lesen ist (etwa von einem anderen Windows-Konto)
pub fn auspacken(gespeichert: &str) -> String {
    if let Some(k) = gespeichert.strip_prefix("klar:") {
        return k.to_string();
    }
    #[cfg(windows)]
    if let Some(hex) = gespeichert.strip_prefix("dpapi:") {
        let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect();
        return bytes.and_then(|b| win::dpapi(&b, false)).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default();
    }
    String::new()
}

#[cfg(windows)]
mod win {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    pub fn dpapi(daten: &[u8], verschluesseln: bool) -> Option<Vec<u8>> {
        let ein = CRYPT_INTEGER_BLOB { cbData: daten.len() as u32, pbData: daten.as_ptr() as *mut u8 };
        let mut aus = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        let ok = unsafe {
            if verschluesseln {
                CryptProtectData(&ein, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut aus)
            } else {
                CryptUnprotectData(&ein, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut aus)
            }
        };
        if ok == 0 || aus.pbData.is_null() {
            return None;
        }
        let v = unsafe { std::slice::from_raw_parts(aus.pbData, aus.cbData as usize).to_vec() };
        unsafe { LocalFree(aus.pbData.cast()) };
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck() {
        assert_eq!(verpacken(""), "");
        assert_eq!(auspacken(&verpacken("PRD-1234-abcd")), "PRD-1234-abcd");
        assert_eq!(auspacken("unsinn"), "");
    }
}
