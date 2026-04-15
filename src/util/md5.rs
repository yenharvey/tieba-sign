use md5::compute as md5_compute;

pub fn md5_hex(bytes: &[u8]) -> String {
    format!("{:x}", md5_compute(bytes))
}
