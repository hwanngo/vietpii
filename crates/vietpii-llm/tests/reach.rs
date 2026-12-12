//! Luật địa chỉ: chặn internet công khai, cho phép mạng nội bộ.
//!
//! Phần lõi test trên `IpAddr` nên không cần DNS và không cần mạng.

use std::net::IpAddr;
use vietpii_llm::{PrivateHttp, Reach};

fn ip(s: &str) -> IpAddr {
    s.parse().expect("địa chỉ hợp lệ")
}

#[test]
fn loopback_is_allowed_by_both_reaches() {
    for a in ["127.0.0.1", "127.1.2.3", "::1"] {
        assert!(Reach::Loopback.allows(ip(a)), "{a}");
        assert!(Reach::PrivateNetwork.allows(ip(a)), "{a}");
    }
}

#[test]
fn private_addresses_need_the_private_reach() {
    let private = [
        "10.0.3.17",         // RFC 1918
        "172.16.4.1",        // RFC 1918
        "172.31.255.254",    // rìa trên của 172.16/12
        "192.168.1.50",      // RFC 1918
        "169.254.7.7",       // link-local IPv4
        "100.64.0.1",        // RFC 6598, Tailscale dùng dải này
        "100.127.255.1",     // rìa trên của 100.64/10
        "fd7a:115c:a1e0::1", // ULA, cũng là dải Tailscale
        "fc00::1",           // ULA
        "fe80::1",           // link-local IPv6
    ];
    for a in private {
        assert!(!Reach::Loopback.allows(ip(a)), "{a} không phải loopback");
        assert!(Reach::PrivateNetwork.allows(ip(a)), "{a} phải được phép");
    }
}

#[test]
fn public_addresses_are_refused_by_both_reaches() {
    let public = [
        "8.8.8.8",
        "1.1.1.1",
        "9.9.9.9",
        "172.15.0.1",  // ngay DƯỚI 172.16/12
        "172.32.0.1",  // ngay TRÊN 172.31/12
        "100.63.0.1",  // ngay DƯỚI 100.64/10
        "100.128.0.1", // ngay TRÊN 100.127/10
        "192.167.0.1", // ngay DƯỚI 192.168/16
        "11.0.0.1",    // ngay TRÊN 10/8
        "2001:4860:4860::8888",
        "fb00::1", // ngay DƯỚI fc00::/7
        "fec0::1", // ngay TRÊN fe80::/10
    ];
    for a in public {
        assert!(!Reach::Loopback.allows(ip(a)), "{a}");
        assert!(
            !Reach::PrivateNetwork.allows(ip(a)),
            "{a} là địa chỉ công khai, phải bị từ chối"
        );
    }
}

#[test]
fn a_public_literal_is_refused_even_with_the_private_reach() {
    // Không cần DNS: địa chỉ viết thẳng.
    for host in ["8.8.8.8", "1.1.1.1", "2001:4860:4860::8888"] {
        assert!(
            PrivateHttp::private_network(host, 443).is_err(),
            "`{host}` phải bị từ chối"
        );
    }
}

#[test]
fn a_private_literal_is_accepted_only_with_the_private_reach() {
    assert!(PrivateHttp::loopback("10.0.3.17", 8000).is_err());
    let ok = PrivateHttp::private_network("10.0.3.17", 8000).expect("địa chỉ riêng được phép");
    assert_eq!(ok.reach(), Reach::PrivateNetwork);
}

#[test]
fn the_error_names_the_address_and_the_reach() {
    let e = PrivateHttp::private_network("8.8.8.8", 443).expect_err("phải lỗi");
    let msg = e.to_string();
    assert!(msg.contains("8.8.8.8"), "{msg}");
    assert!(msg.contains("public internet"), "{msg}");
    assert!(msg.contains("loopback or a private network"), "{msg}");
}

#[test]
fn a_bearer_token_never_shows_up_in_debug() {
    let t = PrivateHttp::loopback("127.0.0.1", 8000)
        .expect("loopback")
        .with_bearer_token("s3cr3t-token-value")
        .with_header("X-Tenant", "finance");
    let shown = format!("{t:?}");
    assert!(!shown.contains("s3cr3t"), "{shown}");
    assert!(!shown.contains("finance"), "{shown}");
    // Tên header thì hiện, để gỡ lỗi được.
    assert!(shown.contains("Authorization"), "{shown}");
    assert!(shown.contains("X-Tenant"), "{shown}");
}

#[test]
fn defaults_point_at_this_machine() {
    assert_eq!(
        PrivateHttp::ollama().expect("ollama").reach(),
        Reach::Loopback
    );
    assert_eq!(
        PrivateHttp::llama_cpp().expect("llama.cpp").reach(),
        Reach::Loopback
    );
}
