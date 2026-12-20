//! Đỉnh bộ nhớ **sống** trong một lần `analyze`.
//!
//! ```text
//! cargo test --release -p vietpii --test memory -- --ignored --nocapture
//! ```
//!
//! `docs/performance.md` công bố "đỉnh khoảng 40 lần kích thước đầu vào" và dựa
//! vào đó để khuyên người dùng cắt nhỏ tài liệu lớn. Con số ấy từng được đo bằng
//! một bộ đo dùng-một-lần rồi xoá đi, nên suốt một thời gian nó là một lời khẳng
//! định không ai kiểm lại được — và khi lượt chuẩn hóa được gộp lại (mục 44 của
//! `docs/verification.md`) thì nó đã trôi mất 12% mà không có gì báo. Nay bộ đo
//! ở lại đây.
//!
//! `#[ignore]` vì nó đo chứ không kiểm đúng/sai: con số phụ thuộc máy và ngữ
//! liệu, nên không có ngưỡng nào đáng đặt thành test đỏ. **Chạy nó khi sửa những
//! gì nằm trên đường đi của mỗi token hay mỗi byte.**
//!
//! Đo *bộ nhớ sống* (cấp phát trừ giải phóng), không phải tổng đã cấp phát: thứ
//! quyết định một tiến trình có đủ RAM hay không là đỉnh của đường cong ấy.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicUsize = AtomicUsize::new(0);

struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ON.load(Relaxed) == 1 {
            COUNT.fetch_add(1, Relaxed);
            let now = LIVE.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(now, Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if ON.load(Relaxed) == 1 {
            LIVE.fetch_sub(l.size(), Relaxed);
        }
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn corpus(target: usize) -> String {
    let mut g = vietpii_gen::Generator::new(7);
    let mut s = String::with_capacity(target + 4096);
    while s.len() < target {
        s.push_str(&g.sample().text);
        s.push_str("\n\n");
    }
    s
}

#[test]
#[ignore]
fn peak_live_memory() {
    let e = vietpii::Engine::rules_only();
    for target in [193_000usize, 386_000, 772_000, 1_544_000] {
        let text = corpus(target);
        LIVE.store(0, Relaxed);
        PEAK.store(0, Relaxed);
        COUNT.store(0, Relaxed);
        ON.store(1, Relaxed);
        let n = e.analyze(&text).len();
        ON.store(0, Relaxed);
        let peak = PEAK.load(Relaxed);
        println!(
            "{:>9} byte · đỉnh {:>6.1} MB · {:>5.1}× · {} lần cấp phát · {} kết quả",
            text.len(),
            peak as f64 / 1e6,
            peak as f64 / text.len() as f64,
            COUNT.load(Relaxed),
            n
        );
    }
}
