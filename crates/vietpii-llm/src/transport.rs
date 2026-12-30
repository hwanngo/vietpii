//! Đường truyền tới một endpoint HTTP.
//!
//! Tách thành trait vì đây là chỗ dữ liệu rời khỏi tiến trình.
//!
//! # Luật địa chỉ, và vì sao nó là luật này
//!
//! Điều phải tránh không phải là "gọi ra khỏi máy" — model có thể được triển
//! khai trên một server nội bộ, và đó là cách triển khai hợp lý. Điều phải
//! tránh là **có sẵn một đường một dòng để gửi PII chưa che ra internet**.
//!
//! Nên luật của [`PrivateHttp`] là: **từ chối mọi địa chỉ định tuyến được trên
//! internet công khai**. Server nội bộ có địa chỉ riêng (RFC 1918, ULA, Tailscale);
//! `api.openai.com` thì không. Cùng một luật vừa cho phép GPU box trong rack,
//! vừa chặn mọi nhà cung cấp bên ngoài.
//!
//! Luật kiểm trên **IP đã phân giải** chứ không trên chuỗi host, nên không lừa
//! được bằng một tên miền công khai trỏ vào đâu đó, và kiểm lại ngay trước khi
//! nối chứ không chỉ lúc dựng, nên DNS đổi giữa hai thời điểm cũng không lọt.
//!
//! Hai giới hạn còn lại, nói thẳng:
//!
//! - **Không nói TLS.** Trong mạng nội bộ không TLS là chuyện thường, nhưng nếu
//!   gateway của bạn đòi HTTPS thì [`PrivateHttp`] không dùng được — tự cài
//!   [`Transport`] với client của bạn.
//! - **Địa chỉ riêng không có nghĩa là đáng tin.** Luật này chặn nhà cung cấp
//!   bên ngoài, không chặn một máy trong cùng mạng. Ai nối tới đâu trong mạng
//!   của mình thì tự chịu; crate này chỉ bảo đảm nó không tự đi ra internet.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Phạm vi địa chỉ mà một [`PrivateHttp`] được phép nối tới.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Chỉ chính máy này (`127.0.0.1`, `::1`, `localhost`).
    ///
    /// Mặc định, vì đây là thứ chặt nhất mà vẫn đủ cho Ollama và llama.cpp
    /// chạy tại chỗ.
    Loopback,
    /// Chính máy này, hoặc một địa chỉ **không định tuyến được trên internet**.
    ///
    /// Gồm RFC 1918 (`10/8`, `172.16/12`, `192.168/16`), link-local
    /// (`169.254/16`, `fe80::/10`), ULA IPv6 (`fc00::/7`) và dải chia sẻ
    /// `100.64/10` mà Tailscale dùng. Mọi địa chỉ công khai bị từ chối.
    ///
    /// Dùng cho model triển khai trên server nội bộ. Phải viết ra, không có
    /// mặc định.
    PrivateNetwork,
}

impl Reach {
    /// `ip` có nằm trong phạm vi này không.
    pub fn allows(self, ip: IpAddr) -> bool {
        if ip.is_loopback() {
            return true;
        }
        if self == Self::Loopback {
            return false;
        }
        match ip {
            IpAddr::V4(v4) => {
                let o = v4.octets();
                v4.is_private()
                    || v4.is_link_local()
                    // 100.64/10: dải chia sẻ của RFC 6598, Tailscale dùng nó.
                    // `Ipv4Addr::is_shared` chưa ổn định nên tự kiểm.
                    || (o[0] == 100 && (64..128).contains(&o[1]))
            }
            IpAddr::V6(v6) => {
                let s = v6.segments();
                // ULA fc00::/7 và link-local fe80::/10.
                (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80
            }
        }
    }

    fn describe(self) -> &'static str {
        match self {
            Self::Loopback => "loopback only",
            Self::PrivateNetwork => "loopback or a private network address",
        }
    }
}

/// Lỗi khi gọi endpoint.
#[derive(Debug)]
pub enum TransportError {
    /// Địa chỉ nằm ngoài phạm vi cho phép.
    OutOfReach {
        /// Host đã yêu cầu.
        host: String,
        /// Địa chỉ bị từ chối.
        addr: IpAddr,
        /// Phạm vi đang áp dụng.
        reach: Reach,
    },
    /// Không phân giải được địa chỉ.
    BadAddress(String),
    /// Lỗi vào/ra.
    Io(std::io::Error),
    /// Endpoint trả về mã lỗi HTTP.
    Http(u16, String),
    /// Thân phản hồi không đọc được.
    BadResponse(String),
}

// Thông điệp ở đây viết bằng tiếng Anh, có chủ ý: chúng vượt qua biên binding
// và thành exception của Python, error của Go, throw của JavaScript — tới tay
// người chưa bao giờ chọn đọc tiếng Việt. Xem `crates/vietpii/src/error.rs`.
impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfReach { host, addr, reach } => write!(
                f,
                "`{host}` resolves to {addr}, which is outside the allowed reach \
                 ({}); this crate does not send PII to the public internet",
                reach.describe()
            ),
            Self::BadAddress(h) => write!(f, "cannot resolve `{h}`"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Http(c, m) => write!(f, "endpoint returned HTTP {c}: {m}"),
            Self::BadResponse(m) => write!(f, "cannot parse the response: {m}"),
        }
    }
}

impl std::error::Error for TransportError {}

impl From<std::io::Error> for TransportError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Gửi một thân JSON tới `path` và trả về thân phản hồi.
pub trait Transport: Send + Sync {
    /// POST `body` (JSON) tới `path`, trả về thân phản hồi dạng chuỗi.
    ///
    /// `headers` là các header bổ sung mà **định dạng API** đòi, ví dụ
    /// `anthropic-version`. Người cài trait không được đọc khóa xác thực từ
    /// biến môi trường: nếu endpoint cần khóa thì khóa phải được truyền vào
    /// một cách tường minh trong code của người dùng.
    fn post_json(
        &self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<String, TransportError>;
}

/// Client HTTP trần tới một endpoint **không nằm trên internet công khai**.
///
/// Mặc định chỉ nối tới chính máy này; mở ra mạng nội bộ phải viết tường minh
/// bằng [`PrivateHttp::private_network`]. Xem luật địa chỉ ở đầu module.
#[derive(Clone)]
pub struct PrivateHttp {
    host: String,
    port: u16,
    reach: Reach,
    timeout: Duration,
    headers: Vec<(String, String)>,
}

impl std::fmt::Debug for PrivateHttp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Chỉ in TÊN header, không in giá trị: một trong số đó có thể là token.
        let names: Vec<&str> = self.headers.iter().map(|(k, _)| k.as_str()).collect();
        f.debug_struct("PrivateHttp")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("reach", &self.reach)
            .field("timeout", &self.timeout)
            .field("headers", &names)
            .finish()
    }
}

impl PrivateHttp {
    fn build(host: &str, port: u16, reach: Reach) -> Result<Self, TransportError> {
        let resolved: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|_| TransportError::BadAddress(host.to_string()))?
            .collect();
        let Some(first) = resolved.first() else {
            return Err(TransportError::BadAddress(host.to_string()));
        };
        // MỌI địa chỉ phân giải được phải nằm trong phạm vi. Một tên trỏ tới cả
        // địa chỉ riêng và một IP công khai thì bị từ chối, chứ không chọn cái
        // nào — nếu chọn, thứ tự phân giải sẽ quyết định dữ liệu đi đâu.
        let bad = resolved.iter().find(|a| !reach.allows(a.ip()));
        if let Some(a) = bad {
            return Err(TransportError::OutOfReach {
                host: host.to_string(),
                addr: a.ip(),
                reach,
            });
        }
        let _ = first;
        Ok(Self {
            host: host.to_string(),
            port,
            reach,
            timeout: Duration::from_secs(120),
            headers: Vec::new(),
        })
    }

    /// Trỏ tới `host:port` trên **chính máy này**.
    pub fn loopback(host: &str, port: u16) -> Result<Self, TransportError> {
        Self::build(host, port, Reach::Loopback)
    }

    /// Trỏ tới `host:port` trong **mạng riêng**, cho model triển khai nội bộ.
    ///
    /// Từ chối mọi địa chỉ công khai, nên nó không thể thành đường gửi PII ra
    /// ngoài. Địa chỉ riêng không đồng nghĩa với đáng tin: xem đầu module.
    pub fn private_network(host: &str, port: u16) -> Result<Self, TransportError> {
        Self::build(host, port, Reach::PrivateNetwork)
    }

    /// Ollama ở cổng mặc định của nó trên máy này.
    pub fn ollama() -> Result<Self, TransportError> {
        Self::loopback("127.0.0.1", 11434)
    }

    /// `llama-server` của llama.cpp ở cổng mặc định của nó trên máy này.
    pub fn llama_cpp() -> Result<Self, TransportError> {
        Self::loopback("127.0.0.1", 8080)
    }

    /// Thêm một header cố định, ví dụ để xác thực với gateway nội bộ.
    ///
    /// Khóa phải truyền vào tường minh; crate này không bao giờ tự đọc biến môi
    /// trường. Giá trị không xuất hiện trong `Debug`.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    /// `Authorization: Bearer <token>`, cho gateway nội bộ đòi xác thực.
    pub fn with_bearer_token(self, token: &str) -> Self {
        self.with_header("Authorization", &format!("Bearer {token}"))
    }

    /// Đặt thời gian chờ (mặc định 120 giây).
    pub fn with_timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }

    /// Phạm vi đang áp dụng.
    pub fn reach(&self) -> Reach {
        self.reach
    }
}

impl Transport for PrivateHttp {
    fn post_json(
        &self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<String, TransportError> {
        let addrs: Vec<SocketAddr> = (self.host.as_str(), self.port).to_socket_addrs()?.collect();
        // Kiểm lại ngay trước khi nối, trên mọi địa chỉ có thể nối tới: DNS có thể
        // đổi sau lúc dựng.
        if let Some(a) = addrs.iter().find(|a| !self.reach.allows(a.ip())) {
            return Err(TransportError::OutOfReach {
                host: self.host.clone(),
                addr: a.ip(),
                reach: self.reach,
            });
        }
        // `localhost` thường ra `::1` trước, còn Ollama chỉ nghe ở `127.0.0.1`.
        let mut connected = Err(TransportError::BadAddress(self.host.clone()));
        for addr in &addrs {
            connected = TcpStream::connect_timeout(addr, self.timeout).map_err(Into::into);
            if connected.is_ok() {
                break;
            }
        }
        let mut sock = connected?;
        sock.set_read_timeout(Some(self.timeout))?;
        sock.set_write_timeout(Some(self.timeout))?;

        let own: Vec<(&str, &str)> = self
            .headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let mut extra = String::new();
        for (k, v) in headers.iter().chain(own.iter()) {
            // Header của định dạng API thì cố định, nhưng header người dùng
            // thêm vào thì không — CRLF ở đó là đường chèn header giả.
            if k.contains(['\r', '\n']) || v.contains(['\r', '\n']) {
                return Err(TransportError::BadResponse("header chứa CRLF".into()));
            }
            extra.push_str(&format!("{k}: {v}\r\n"));
        }
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
            self.host,
            self.port,
            body.len()
        );
        sock.write_all(req.as_bytes())?;
        sock.flush()?;

        parse_response(&read_response(&mut sock)?)
    }
}

/// Đọc một phản hồi, dừng ngay khi đủ `Content-Length`.
///
/// Có server giữ kết nối mở dù đã được bảo `Connection: close`; đọc tới khi nó đóng thì hết
/// hạn chờ, và câu trả lời đã nhận đủ bị vứt đi.
fn read_response(sock: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    let mut end = None;
    let mut in_head = true;
    while end.is_none_or(|end| raw.len() < end) {
        let n = match sock.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        raw.extend_from_slice(&buf[..n]);
        if in_head {
            if let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                in_head = false;
                end = content_length(&raw[..split]).map(|len| (split + 4).saturating_add(len));
            }
        }
    }
    raw.truncate(end.unwrap_or(raw.len()));
    Ok(raw)
}

/// `Content-Length` của phần header; `None` nếu không có, hoặc thân đi theo chunk.
fn content_length(head: &[u8]) -> Option<usize> {
    let head = String::from_utf8_lossy(head).to_ascii_lowercase();
    if head.contains("\ntransfer-encoding:") {
        return None;
    }
    let value = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))?;
    value.trim().parse().ok()
}

/// Tách thân khỏi phản hồi HTTP/1.1.
///
/// Để riêng và không dùng socket, nên test được mà không cần mạng.
pub(crate) fn parse_response(raw: &[u8]) -> Result<String, TransportError> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| TransportError::BadResponse("thiếu ranh giới header".into()))?;
    let head = String::from_utf8_lossy(&raw[..split]);
    let body = &raw[split + 4..];

    let status: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| TransportError::BadResponse("thiếu dòng trạng thái".into()))?;

    let chunked = head
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.contains("chunked"));
    let text = if chunked {
        dechunk(body)?
    } else {
        String::from_utf8_lossy(body).into_owned()
    };

    if !(200..300).contains(&status) {
        return Err(TransportError::Http(status, text));
    }
    Ok(text)
}

fn dechunk(mut body: &[u8]) -> Result<String, TransportError> {
    let mut out = Vec::new();
    loop {
        let nl = body
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| TransportError::BadResponse("chunk thiếu CRLF".into()))?;
        let size = usize::from_str_radix(
            String::from_utf8_lossy(&body[..nl])
                .trim()
                .split(';')
                .next()
                .unwrap_or(""),
            16,
        )
        .map_err(|_| TransportError::BadResponse("cỡ chunk không phải hex".into()))?;
        body = &body[nl + 2..];
        if size == 0 {
            break;
        }
        if body.len() < size {
            return Err(TransportError::BadResponse("chunk bị cắt".into()));
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}
