//! Ba định dạng dây: Ollama, tương thích OpenAI, tương thích Anthropic.

use vietpii_llm::Api;

const SYS: &str = "chỉ thị";
const DATA: &str = "===DATA:abc===\nChị Hoa\n===END:abc===";

fn body(api: Api) -> serde_json::Value {
    serde_json::from_str(&api.request_body("m", SYS, DATA, 512)).expect("thân là JSON")
}

#[test]
fn paths_and_headers() {
    assert_eq!(Api::Ollama.default_path(), "/api/chat");
    assert_eq!(Api::OpenAi.default_path(), "/v1/chat/completions");
    assert_eq!(Api::Anthropic.default_path(), "/v1/messages");

    assert!(Api::Ollama.headers().is_empty());
    assert!(Api::OpenAi.headers().is_empty());
    // Messages API đòi header phiên bản, không đòi thì 400.
    assert_eq!(
        Api::Anthropic.headers(),
        &[("anthropic-version", "2023-06-01")]
    );
}

#[test]
fn ollama_puts_temperature_in_options() {
    let v = body(Api::Ollama);
    // Ollama bỏ qua `temperature` ở cấp trên; nó chỉ đọc trong `options`.
    assert_eq!(v["options"]["temperature"], 0.0);
    assert_eq!(v["stream"], false);
    assert_eq!(v["format"], "json");
    assert_eq!(v["messages"][0]["role"], "system");
    assert_eq!(v["messages"][1]["content"], DATA);
}

#[test]
fn openai_asks_for_a_json_object() {
    let v = body(Api::OpenAi);
    assert_eq!(v["temperature"], 0.0);
    assert_eq!(v["response_format"]["type"], "json_object");
    assert_eq!(v["max_tokens"], 512);
    assert_eq!(v["messages"][0]["role"], "system");
    assert_eq!(v["messages"][1]["role"], "user");
}

#[test]
fn anthropic_takes_system_at_the_top_level() {
    let v = body(Api::Anthropic);
    // Messages API không có vai "system" trong `messages`; nó là tham số riêng.
    assert_eq!(v["system"], SYS);
    assert_eq!(v["max_tokens"], 512);
    assert_eq!(v["temperature"], 0.0);
    assert_eq!(v["messages"].as_array().expect("mảng").len(), 1);
    assert_eq!(v["messages"][0]["role"], "user");
    assert_eq!(v["messages"][0]["content"], DATA);
}

#[test]
fn every_dialect_keeps_the_data_out_of_the_instructions() {
    for api in [Api::Ollama, Api::OpenAi, Api::Anthropic] {
        let raw = api.request_body("m", SYS, DATA, 512);
        let v: serde_json::Value = serde_json::from_str(&raw).expect("JSON");
        let system = if api == Api::Anthropic {
            v["system"].as_str().expect("system").to_string()
        } else {
            v["messages"][0]["content"]
                .as_str()
                .expect("system")
                .to_string()
        };
        assert!(!system.contains("Chị Hoa"), "{api:?}: {system}");
    }
}

#[test]
fn responses_of_all_three_shapes_are_read() {
    let ollama = r#"{"message":{"content":"{\"findings\":[]}"}}"#;
    let openai = r#"{"choices":[{"message":{"content":"ok-openai"}}]}"#;
    let anthropic = r#"{"content":[{"type":"text","text":"ok-anthropic"}]}"#;
    // Mỗi định dạng đọc được cả ba hình dạng: cầu nối trên localhost hay trả về
    // hình dạng khác cái nó nhận.
    for api in [Api::Ollama, Api::OpenAi, Api::Anthropic] {
        assert_eq!(
            api.extract_content(ollama).as_deref(),
            Some("{\"findings\":[]}")
        );
        assert_eq!(api.extract_content(openai).as_deref(), Some("ok-openai"));
        assert_eq!(
            api.extract_content(anthropic).as_deref(),
            Some("ok-anthropic")
        );
    }
}

#[test]
fn anthropic_text_blocks_are_joined_and_non_text_blocks_skipped() {
    let raw = r#"{"content":[
        {"type":"thinking","thinking":"bỏ qua"},
        {"type":"text","text":"{\"find"},
        {"type":"text","text":"ings\":[]}"}
    ]}"#;
    assert_eq!(
        Api::Anthropic.extract_content(raw).as_deref(),
        Some("{\"findings\":[]}")
    );
}

#[test]
fn an_unreadable_response_is_none_not_a_panic() {
    for bad in ["", "không phải json", "{}", r#"{"content":[]}"#, "[]"] {
        assert!(Api::Anthropic.extract_content(bad).is_none(), "{bad}");
    }
}
