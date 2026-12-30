//! rustls is the only TLS implementation in this workspace, with the aws-lc-rs crypto provider:
//! it is the provider rustls ships post-quantum key exchange for (X25519MLKEM768, preferred via
//! the `prefer-post-quantum` feature). Install it once, before any client is built, so crates
//! that use the process-wide default agree with those that pick the provider themselves.

/// Installs aws-lc-rs as the process-wide rustls provider. Respects a provider that is already
/// installed, so it is safe to call from library constructors and tests.
pub fn install_default_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// A reqwest client using rustls (aws-lc-rs) and the OS trust roots.
pub fn http_client() -> reqwest::Result<reqwest::Client> {
    install_default_provider();
    reqwest::Client::builder().build()
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_provider_prefers_post_quantum_key_exchange() {
        super::install_default_provider();
        let provider = rustls::crypto::CryptoProvider::get_default().unwrap();
        assert_eq!(
            provider.kx_groups.first().map(|group| group.name()),
            Some(rustls::NamedGroup::X25519MLKEM768)
        );
    }
}
