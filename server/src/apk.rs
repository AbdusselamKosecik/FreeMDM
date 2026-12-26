use apk_info::{Apk, Signature};
use std::path::Path;

pub struct ApkMeta {
    pub package: String,
    pub name: String,
    pub version_code: i64,
    pub version_name: String,
    pub min_sdk: i64,
    /// SHA-256 fingerprints of the signing certificates, sorted and comma separated.
    pub signer: String,
}

/// Reads what FreeMDM needs from an APK. The error is a stable code plus a message.
pub fn read(path: &Path) -> Result<ApkMeta, (&'static str, String)> {
    let invalid = |m: &str| ("invalid_apk", m.to_string());
    let apk = Apk::new(path).map_err(|e| invalid(&format!("not a readable APK: {e}")))?;
    if !apk.namelist().any(|n| n == "AndroidManifest.xml") {
        return Err(("bundle", "app bundles (XAPK, APKS, APKM) are not supported".into()));
    }
    let package = apk
        .get_package_name()
        .filter(|p| {
            !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
        })
        .ok_or_else(|| invalid("the package name is missing or invalid"))?;
    if apk.get_attribute_value("manifest", "split").is_some_and(|s| !s.is_empty()) {
        return Err(("bundle", "this is one part of a split APK".into()));
    }
    let version_code = apk
        .get_version_code()
        .and_then(|v| v.parse::<i64>().ok())
        .ok_or_else(|| invalid("versionCode is missing"))?;
    let signatures =
        apk.get_signatures().map_err(|e| invalid(&format!("unreadable signature: {e}")))?;
    // Newer schemes may carry a rotated key, so use the oldest scheme present: it holds the
    // original certificate, which stays the same across updates.
    let rank = |s: &Signature| match s {
        Signature::V1(_) => 1,
        Signature::V2(_) => 2,
        Signature::V3(_) => 3,
        Signature::V31(_) => 4,
        Signature::V32(_) => 5,
        _ => 99,
    };
    let mut signer: Vec<String> = match signatures.iter().min_by_key(|s| rank(s)) {
        Some(
            Signature::V1(c)
            | Signature::V2(c)
            | Signature::V3(c)
            | Signature::V31(c)
            | Signature::V32(c),
        ) => c.iter().map(|c| c.sha256_fingerprint.to_lowercase()).collect(),
        _ => vec![],
    };
    signer.sort();
    signer.dedup();
    if signer.is_empty() {
        return Err(("unsigned", "the APK is not signed, Android would refuse it".into()));
    }
    Ok(ApkMeta {
        name: apk
            .get_application_label()
            .filter(|l| !l.is_empty() && !l.starts_with('@'))
            .unwrap_or_else(|| package.clone()),
        version_name: apk.get_version_name().unwrap_or_else(|| version_code.to_string()),
        min_sdk: apk.get_min_sdk_version().and_then(|v| v.parse().ok()).unwrap_or(1),
        signer: signer.join(","),
        version_code,
        package,
    })
}
