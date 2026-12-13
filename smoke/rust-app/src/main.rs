use vietpii::{Engine, Operator};

fn main() {
    println!("--- crate vietpii lấy từ crates.io ---");
    let engine = Engine::rules_only();

    let text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901";
    for f in engine.analyze(text) {
        println!("{:<12} {:.2} {:?}", f.entity.label(), f.score, f.text);
    }

    let out = engine.redact("Gọi 0912345678 cho anh An", &Operator::default());
    println!("che      : {}", out.text);
    println!("khôi phục: {}", out.restore());
    assert_eq!(out.restore(), "Gọi 0912345678 cho anh An");
    println!("OK");
}
