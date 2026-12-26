/// Minecraft-ის წესი: 3-16 სიმბოლო, ლათინური ასოები, ციფრები, _
pub fn validate(name: &str) -> Result<(), String> {
    let ok = (3..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    ok.then_some(()).ok_or_else(|| "სახელი: 3-16 ლათინური ასო, ციფრი ან _".into())
}

/// ოფლაინ UUID, იგივე ალგორითმი, რასაც ოფლაინ სერვერი იყენებს
pub fn uuid(name: &str) -> String {
    let mut h = md5::compute(format!("OfflinePlayer:{name}")).0;
    h[6] = (h[6] & 0x0f) | 0x30; // ვერსია 3
    h[8] = (h[8] & 0x3f) | 0x80; // IETF ვარიანტი
    h.iter().map(|b| format!("{b:02x}")).collect()
}
