//! Phân tích phản hồi HTTP. Không mở socket nào.

use vietpii_llm::parse_http_response_for_tests as parse;

#[test]
fn content_length_body() {
    let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
    assert_eq!(parse(raw).expect("đọc được"), "{}");
}

#[test]
fn chunked_body() {
    let raw =
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n3\r\n xx\r\n0\r\n\r\n";
    assert_eq!(parse(raw).expect("đọc được"), "hello xx");
}

#[test]
fn an_error_status_is_an_error() {
    let raw = b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nkhong thay";
    assert!(parse(raw).is_err());
}

#[test]
fn a_truncated_response_is_an_error_not_a_panic() {
    for raw in [
        &b"HTTP/1.1 200 OK"[..],
        &b"\r\n\r\n"[..],
        &b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nFF\r\nshort"[..],
    ] {
        assert!(parse(raw).is_err(), "{:?}", String::from_utf8_lossy(raw));
    }
}
