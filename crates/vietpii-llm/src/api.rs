//! Định dạng dây của endpoint.
//!
//! # `Anthropic` không có nghĩa là gọi được `api.anthropic.com`
//!
//! Đây là **định dạng dây**, không phải nhà cung cấp. Luật địa chỉ của
//! [`PrivateHttp`](crate::PrivateHttp) từ chối mọi địa chỉ định tuyến được trên
//! internet công khai, nên [`Api::Anthropic`] dùng cho server nói định dạng đó
//! mà **nằm trên máy này hoặc trong mạng nội bộ** — LiteLLM proxy, vLLM,
//! llama.cpp và các cầu nối tương tự. Tương tự, [`Api::OpenAi`] là cho endpoint
//! tương thích OpenAI ở đó, kể cả `/v1/chat/completions` của chính Ollama và
//! của `llama-server`.
//!
//! Muốn gửi tới dịch vụ thật của một nhà cung cấp thì phải tự cài
//! [`Transport`](crate::Transport). Khi đó dữ liệu chưa che rời khỏi máy, và
//! lựa chọn ấy phải nằm trong code của bạn, viết ra rõ ràng.

use serde_json::json;

/// Định dạng dây của endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    /// Ollama `/api/chat`.
    Ollama,
    /// Tương thích OpenAI `/v1/chat/completions`.
    OpenAi,
    /// Tương thích Anthropic Messages `/v1/messages`.
    Anthropic,
}

impl Api {
    /// Đường dẫn mặc định.
    pub fn default_path(self) -> &'static str {
        match self {
            Self::Ollama => "/api/chat",
            Self::OpenAi => "/v1/chat/completions",
            Self::Anthropic => "/v1/messages",
        }
    }

    /// Header mà định dạng này đòi.
    pub fn headers(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Anthropic => &[("anthropic-version", "2023-06-01")],
            _ => &[],
        }
    }

    /// Thân yêu cầu.
    ///
    /// Chỉ thị đi ở vai **system**, dữ liệu cần quét đi ở vai **user**. Tách hai
    /// vai là một phần của hàng rào: nó cho model một thứ bậc để bám vào khi
    /// trong dữ liệu có câu ra lệnh.
    ///
    /// `temperature` 0 ở mọi định dạng, để cùng input ra cùng output hết mức
    /// model cho phép. Ollama nhận nó trong `options`, không phải ở cấp trên.
    pub fn request_body(self, model: &str, system: &str, data: &str, max_tokens: u32) -> String {
        match self {
            Self::Ollama => json!({
                "model": model,
                "stream": false,
                "format": "json",
                "options": { "temperature": 0.0, "num_predict": max_tokens },
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": data },
                ],
            }),
            Self::OpenAi => json!({
                "model": model,
                "temperature": 0.0,
                "max_tokens": max_tokens,
                "response_format": { "type": "json_object" },
                "messages": [
                    { "role": "system", "content": system },
                    { "role": "user", "content": data },
                ],
            }),
            Self::Anthropic => json!({
                "model": model,
                "temperature": 0.0,
                "max_tokens": max_tokens,
                "system": system,
                "messages": [{ "role": "user", "content": data }],
            }),
        }
        .to_string()
    }

    /// Lấy phần nội dung model trả về từ thân phản hồi.
    ///
    /// Thử cả ba hình dạng chứ không chỉ hình dạng của `self`: nhiều cầu nối
    /// trên localhost trả về hình dạng khác cái chúng nhận.
    pub fn extract_content(self, raw: &str) -> Option<String> {
        let v: serde_json::Value = serde_json::from_str(raw).ok()?;
        // Anthropic: `content` là mảng block, nối mọi block text.
        if let Some(blocks) = v["content"].as_array() {
            let joined: String = blocks
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect();
            if !joined.is_empty() {
                return Some(joined);
            }
        }
        // Ollama `/api/chat`
        if let Some(s) = v["message"]["content"].as_str() {
            return Some(s.to_string());
        }
        // Tương thích OpenAI
        if let Some(s) = v["choices"][0]["message"]["content"].as_str() {
            return Some(s.to_string());
        }
        None
    }
}
