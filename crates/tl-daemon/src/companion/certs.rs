use rcgen::{BasicConstraints, CertificateParams, CidrSubnet, DnType, ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose, NameConstraints};
use std::net::IpAddr;
use std::path::Path;
use time::{Duration, OffsetDateTime};

const CA_NAME: &str = "Threadline on this Mac";

/// This Mac's own certificate authority. Phones install it once; it can only vouch for local and private-network names.
pub struct Authority {
    key: KeyPair,
    pub der: Vec<u8>,
}

fn ca_params() -> CertificateParams {
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, CA_NAME);
    params.distinguished_name.push(DnType::OrganizationName, "Threadline");
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign, KeyUsagePurpose::DigitalSignature];
    let net = |a: [u8; 4], m: [u8; 4]| GeneralSubtree::IpAddress(CidrSubnet::V4(a, m));
    params.name_constraints = Some(NameConstraints {
        permitted_subtrees: vec![
            GeneralSubtree::DnsName("local".into()),
            GeneralSubtree::DnsName("localhost".into()),
            net([10, 0, 0, 0], [255, 0, 0, 0]),
            net([172, 16, 0, 0], [255, 240, 0, 0]),
            net([192, 168, 0, 0], [255, 255, 0, 0]),
            net([169, 254, 0, 0], [255, 255, 0, 0]),
            net([100, 64, 0, 0], [255, 192, 0, 0]),
            net([127, 0, 0, 0], [255, 0, 0, 0]),
        ],
        excluded_subtrees: vec![],
    });
    params
}

impl Authority {
    pub fn load_or_create(dir: &Path) -> Result<Self, String> {
        let (key_file, cert_file) = (dir.join("ca.key"), dir.join("ca.der"));
        if let (Ok(pem), Ok(der)) = (std::fs::read_to_string(&key_file), std::fs::read(&cert_file))
            && let Ok(key) = KeyPair::from_pem(&pem)
        {
            return Ok(Self { key, der });
        }
        let key = KeyPair::generate().map_err(|e| e.to_string())?;
        let mut params = ca_params();
        let now = OffsetDateTime::now_utc();
        params.not_before = now - Duration::days(1);
        params.not_after = now + Duration::days(3650);
        let cert = params.self_signed(&key).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(&key_file, key.serialize_pem()).map_err(|e| e.to_string())?;
        crate::companion::store::private(&key_file);
        std::fs::write(&cert_file, cert.der().as_ref()).map_err(|e| e.to_string())?;
        Ok(Self { key, der: cert.der().to_vec() })
    }

    /// SHA-256 of the certificate in pairs, the way phones show it.
    pub fn fingerprint(&self) -> String {
        let digest = ring::digest::digest(&ring::digest::SHA256, &self.der);
        digest.as_ref().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
    }

    /// A short-lived server certificate for these addresses, signed by this authority. Returns (chain, PKCS#8 key).
    pub fn server_cert(&self, hosts: &[IpAddr], names: &[String]) -> Result<(Vec<Vec<u8>>, Vec<u8>), String> {
        let mut sans: Vec<String> = hosts.iter().map(ToString::to_string).collect();
        sans.extend(names.iter().cloned());
        sans.push("localhost".into());
        sans.push("127.0.0.1".into());
        let mut params = CertificateParams::new(sans).map_err(|e| e.to_string())?;
        params.distinguished_name.push(DnType::CommonName, "Threadline");
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        let now = OffsetDateTime::now_utc();
        params.not_before = now - Duration::days(1);
        // Apple refuses server certificates valid for more than 825 days.
        params.not_after = now + Duration::days(390);
        let key = KeyPair::generate().map_err(|e| e.to_string())?;
        let issuer = Issuer::new(ca_params(), &self.key);
        let cert = params.signed_by(&key, &issuer).map_err(|e| e.to_string())?;
        Ok((vec![cert.der().to_vec(), self.der.clone()], key.serialize_der()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_authority_and_signs_for_local_addresses() {
        let dir = std::env::temp_dir().join(format!("tl-ca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = Authority::load_or_create(&dir).expect("ca");
        let again = Authority::load_or_create(&dir).expect("same ca");
        assert_eq!(first.fingerprint(), again.fingerprint());
        assert_eq!(first.fingerprint().split(' ').count(), 32);
        let (chain, key) = first.server_cert(&["192.168.1.5".parse().expect("ip")], &["mac.local".into()]).expect("leaf");
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[1], first.der);
        assert!(!key.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
