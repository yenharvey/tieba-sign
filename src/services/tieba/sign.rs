use crate::util::md5::md5_hex;

// MD5 + this salt is what the Baidu Tieba sign endpoint validates against;
// the algorithm is dictated by the protocol and cannot be swapped.
const SIGN_SECRET: &str = "36770b1f34c9bbf2e7d1a99d2b82fa9e";

#[derive(Debug, Clone)]
pub struct SingleForumSignRequest {
    pub kw: String,
    pub fid: String,
    pub sign_from: String,
    pub sample_id: String,
    pub tbs: String,
    pub subapp_type: String,
    pub client_type: i32,
    pub sign: String,
}

impl SingleForumSignRequest {
    pub fn new(kw: &str, fid: &str, tbs: &str) -> Self {
        let mut request = Self {
            kw: kw.to_string(),
            fid: fid.to_string(),
            sign_from: "frs".to_string(),
            sample_id: String::new(),
            tbs: tbs.to_string(),
            subapp_type: "pc".to_string(),
            client_type: 20,
            sign: String::new(),
        };
        request.sign = request.compute_sign();
        request
    }

    fn compute_sign(&self) -> String {
        let mut params = vec![
            ("_client_type", self.client_type.to_string()),
            ("fid", self.fid.clone()),
            ("kw", self.kw.clone()),
            ("sample_id", self.sample_id.clone()),
            ("sign_from", self.sign_from.clone()),
            ("subapp_type", self.subapp_type.clone()),
            ("tbs", self.tbs.clone()),
        ];
        params.sort_by(|left, right| left.0.cmp(right.0));

        let mut payload = String::new();
        for (key, value) in params {
            payload.push_str(key);
            payload.push('=');
            payload.push_str(&value);
        }
        payload.push_str(SIGN_SECRET);

        md5_hex(payload.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden hash pinned against the protocol algorithm: any change to the
    // parameter set, sort order, payload format, or salt will fail this test.
    #[test]
    fn compute_sign_matches_golden() {
        let req = SingleForumSignRequest::new("foo", "12345", "abcdef");
        assert_eq!(req.sign, "e34f5beef5f99675f78163a6c967db84");
    }
}
