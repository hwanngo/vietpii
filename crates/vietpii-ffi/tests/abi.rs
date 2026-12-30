//! Dùng C ABI đúng như bên gọi C sẽ dùng.
//!
//! Những test này là lưới an toàn thật của tầng FFI: binding Go và Java chỉ
//! chuyển tiếp các hàm ở đây, nên lỗi vòng đời bộ nhớ hay offset bắt được tại
//! đây là bắt được cho cả hai, bằng `cargo test` và dưới Miri nếu cần.

// Mọi lệnh gọi ở đây đều là `unsafe` theo bản chất: đó chính là thứ đang được
// test. Một chú thích SAFETY trên từng dòng sẽ là tiếng ồn, không phải thông
// tin — hợp đồng của từng hàm nằm ở tài liệu của nó trong `src/`.
#![allow(clippy::undocumented_unsafe_blocks)]

use std::ffi::{CString, c_char};
use std::ptr;
use vietpii_ffi::*;

/// Văn bản mẫu có dấu: mọi test offset đều dựa vào nó.
///
/// Byte UTF-8 và đơn vị UTF-16 lệch nhau ở đây, đúng như văn bản tiếng Việt
/// thật — nếu dùng chuỗi ASCII thì test sẽ xanh cả khi tầng chuyển đổi sai.
const TEXT: &str = "Anh Nguyễn Văn An, CCCD 001199012345, gọi 0912345678";

// Getter của ABI là `unsafe fn` vì chúng deref con trỏ của bên gọi. Bọc lại
// một lần ở đây: mọi handle trong file này do chính file này tạo ra và còn hiệu
// lực, nên điều kiện an toàn hiển nhiên đúng.
fn flen(h: *const VietpiiFindings) -> usize {
    unsafe { vietpii_findings_len(h) }
}

fn fdata(h: *const VietpiiFindings) -> *const VietpiiFinding {
    unsafe { vietpii_findings_data(h) }
}

fn fnote(h: *const VietpiiFindings, i: usize, j: usize) -> VietpiiStr {
    unsafe { vietpii_findings_note(h, i, j) }
}

fn rtext(h: *const VietpiiRedaction) -> VietpiiStr {
    unsafe { vietpii_redaction_text(h) }
}

fn rmap_len(h: *const VietpiiRedaction) -> usize {
    unsafe { vietpii_redaction_mapping_len(h) }
}

fn rmap_data(h: *const VietpiiRedaction) -> *const VietpiiMapping {
    unsafe { vietpii_redaction_mapping_data(h) }
}

fn r_reversible(h: *const VietpiiRedaction) -> u8 {
    unsafe { vietpii_redaction_is_fully_reversible(h) }
}

fn e_entity_len(h: *const VietpiiEngine) -> usize {
    unsafe { vietpii_engine_entity_len(h) }
}

fn e_entity_at(h: *const VietpiiEngine, i: usize) -> VietpiiStr {
    unsafe { vietpii_engine_entity_at(h, i) }
}

fn s(v: VietpiiStr) -> Option<String> {
    if v.ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(v.ptr, v.len) };
    Some(String::from_utf8(bytes.to_vec()).expect("FFI phải trả UTF-8 hợp lệ"))
}

fn new_default_engine() -> *mut VietpiiEngine {
    let mut e: *mut VietpiiEngine = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_new_default(&mut e) },
        VietpiiStatus::Ok
    );
    assert!(!e.is_null());
    e
}

fn analyze(e: *const VietpiiEngine, text: &str) -> *mut VietpiiFindings {
    let mut f: *mut VietpiiFindings = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_analyze(e, text.as_ptr(), text.len(), &mut f) },
        VietpiiStatus::Ok
    );
    f
}

#[test]
fn analyze_finds_entities_and_both_offset_systems_agree() {
    let e = new_default_engine();
    let f = analyze(e, TEXT);

    let n = flen(f);
    assert!(n >= 3, "phải thấy ít nhất tên, CCCD và số điện thoại");
    let items = unsafe { std::slice::from_raw_parts(fdata(f), n) };

    let mut labels: Vec<String> = items.iter().filter_map(|i| s(i.entity)).collect();
    labels.sort();
    for want in ["NATIONAL_ID", "PERSON", "PHONE"] {
        assert!(
            labels.contains(&want.to_string()),
            "thiếu {want} trong {labels:?}"
        );
    }

    let utf16: Vec<u16> = TEXT.encode_utf16().collect();
    for it in items {
        // Offset byte phải cắt đúng trên văn bản gốc.
        assert_eq!(&TEXT[it.start..it.end], s(it.text).unwrap().as_str());
        // Offset UTF-16 phải cắt đúng đoạn ấy trên chuỗi UTF-16 — đây chính là
        // phép cắt mà `String.substring` của Java sẽ làm.
        let via_utf16 = String::from_utf16(&utf16[it.utf16_start..it.utf16_end]).unwrap();
        assert_eq!(via_utf16, s(it.text).unwrap());
        assert!(it.score > 0.0 && it.score <= 1.0);
        assert!(s(it.recognizer).is_some());
    }

    unsafe { vietpii_findings_free(f) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn phone_offsets_match_hand_computed_values() {
    // Con số viết ra bằng tay: nếu tầng chuyển đổi hỏng theo cách vẫn "tự nhất
    // quán", test ở trên có thể xanh, test này thì không.
    let e = new_default_engine();
    let f = analyze(e, TEXT);
    let n = flen(f);
    let items = unsafe { std::slice::from_raw_parts(fdata(f), n) };

    let phone = items
        .iter()
        .find(|i| s(i.entity).as_deref() == Some("PHONE"))
        .expect("phải tìm được PHONE");
    assert_eq!(phone.start, 47); // byte: "ễ" "ă" "ọ" mỗi cái thêm byte
    assert_eq!(phone.utf16_start, 42); // Java: TEXT.indexOf("0912") == 42
    assert_eq!(phone.end - phone.start, 10);
    assert_eq!(phone.utf16_end - phone.utf16_start, 10);
    assert_eq!(s(phone.normalized).as_deref(), Some("+84912345678"));

    unsafe { vietpii_findings_free(f) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn findings_outlive_the_engine() {
    // Hợp đồng đã ghi trong tài liệu `vietpii_engine_free`. Binding nào giải
    // phóng engine sớm (Go với finalizer, Java với Arena) sẽ dựa vào nó.
    let e = new_default_engine();
    let f = analyze(e, TEXT);
    unsafe { vietpii_engine_free(e) };

    let n = flen(f);
    let items = unsafe { std::slice::from_raw_parts(fdata(f), n) };
    assert!(s(items[0].entity).is_some());
    unsafe { vietpii_findings_free(f) };
}

#[test]
fn redact_then_restore_round_trips() {
    let e = new_default_engine();
    let mut r: *mut VietpiiRedaction = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_redact(e, TEXT.as_ptr(), TEXT.len(), ptr::null(), &mut r) },
        VietpiiStatus::Ok
    );

    let redacted = s(rtext(r)).unwrap();
    assert!(!redacted.contains("0912345678"));
    assert!(redacted.contains("<PHONE_1>"));
    assert_eq!(r_reversible(r), 1);

    // Ánh xạ: vị trí phải nằm trên văn bản GỐC, không phải văn bản đã che.
    let m = unsafe { std::slice::from_raw_parts(rmap_data(r), rmap_len(r)) };
    for it in m {
        assert_eq!(&TEXT[it.start..it.end], s(it.original).unwrap().as_str());
    }

    // text_len == 0 nghĩa là khôi phục chính văn bản đã che.
    let mut out = VietpiiOwnedStr {
        ptr: ptr::null_mut(),
        len: 0,
        cap: 0,
    };
    assert_eq!(
        unsafe { vietpii_redaction_restore_in(r, ptr::null(), 0, &mut out) },
        VietpiiStatus::Ok
    );
    let restored =
        unsafe { String::from_utf8(std::slice::from_raw_parts(out.ptr, out.len).to_vec()) }
            .unwrap();
    assert_eq!(restored, TEXT);
    unsafe { vietpii_owned_str_free(&mut out) };
    // Giải phóng hai lần phải vô hại: `free` đặt lại struct về rỗng.
    unsafe { vietpii_owned_str_free(&mut out) };

    unsafe { vietpii_redaction_free(r) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn restore_in_works_on_a_different_text() {
    // Đây là trường hợp dùng với LLM: che trước khi gửi, khôi phục trong câu
    // trả lời của model.
    let e = new_default_engine();
    let mut r: *mut VietpiiRedaction = ptr::null_mut();
    unsafe { vietpii_engine_redact(e, TEXT.as_ptr(), TEXT.len(), ptr::null(), &mut r) };

    let reply = "Đã gọi <PHONE_1> cho khách.";
    let mut out = VietpiiOwnedStr {
        ptr: ptr::null_mut(),
        len: 0,
        cap: 0,
    };
    assert_eq!(
        unsafe { vietpii_redaction_restore_in(r, reply.as_ptr(), reply.len(), &mut out) },
        VietpiiStatus::Ok
    );
    let got = unsafe { String::from_utf8(std::slice::from_raw_parts(out.ptr, out.len).to_vec()) }
        .unwrap();
    assert_eq!(got, "Đã gọi 0912345678 cho khách.");

    unsafe { vietpii_owned_str_free(&mut out) };
    unsafe { vietpii_redaction_free(r) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn mask_operator_is_not_reversible() {
    let e = new_default_engine();
    let op = VietpiiOperator {
        kind: VietpiiOperatorKind::Mask,
        keep_last: 3,
        mask_char: '#' as u32,
        key: ptr::null(),
        key_len: 0,
        hash_len: 0,
    };
    let mut r: *mut VietpiiRedaction = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_redact(e, TEXT.as_ptr(), TEXT.len(), &op, &mut r) },
        VietpiiStatus::Ok
    );
    let out = s(rtext(r)).unwrap();
    assert!(out.contains("###"), "{out}");
    assert!(out.contains("678"), "giữ lại 3 ký tự cuối: {out}");
    assert_eq!(r_reversible(r), 0);

    unsafe { vietpii_redaction_free(r) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn options_select_entities_and_allow_list() {
    let phone = CString::new("PHONE").unwrap();
    let email = CString::new("EMAIL").unwrap();
    let labels: [*const c_char; 2] = [phone.as_ptr(), email.as_ptr()];
    let hotline = CString::new("0912345678").unwrap();
    let allow: [*const c_char; 1] = [hotline.as_ptr()];

    let opts = VietpiiEngineOptions {
        entities: labels.as_ptr(),
        entities_len: 2,
        allow_list: allow.as_ptr(),
        allow_list_len: 1,
        threshold: 0.3,
    };
    let mut e: *mut VietpiiEngine = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_new(&opts, &mut e) },
        VietpiiStatus::Ok
    );

    assert_eq!(e_entity_len(e), 2);
    assert_eq!(s(e_entity_at(e, 0)).as_deref(), Some("EMAIL"));
    assert!(s(e_entity_at(e, 99)).is_none());

    // Tên bị tắt, số điện thoại nằm trong allow-list: chỉ còn email.
    let text = "Nguyễn Văn An, 0912345678, an@vd.vn";
    let f = analyze(e, text);
    let n = flen(f);
    let items = unsafe { std::slice::from_raw_parts(fdata(f), n) };
    let labels: Vec<String> = items.iter().filter_map(|i| s(i.entity)).collect();
    assert_eq!(labels, vec!["EMAIL".to_string()]);

    unsafe { vietpii_findings_free(f) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn unknown_entity_is_an_error_with_a_message() {
    let bad = CString::new("KHONG_CO").unwrap();
    let labels: [*const c_char; 1] = [bad.as_ptr()];
    let opts = VietpiiEngineOptions {
        entities: labels.as_ptr(),
        entities_len: 1,
        allow_list: ptr::null(),
        allow_list_len: 0,
        threshold: -1.0,
    };
    let mut e: *mut VietpiiEngine = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_new(&opts, &mut e) },
        VietpiiStatus::UnknownEntity
    );
    // Lỗi thì không ghi vào `out`: bên gọi không bao giờ thấy con trỏ rác.
    assert!(e.is_null());
    assert!(s(vietpii_last_error()).unwrap().contains("KHONG_CO"));
    assert_eq!(
        s(vietpii_status_name(VietpiiStatus::UnknownEntity)).as_deref(),
        Some("UNKNOWN_ENTITY")
    );
}

#[test]
fn bad_threshold_is_an_error() {
    let opts = VietpiiEngineOptions {
        threshold: 7.0,
        ..vietpii_engine_options_default()
    };
    let mut e: *mut VietpiiEngine = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_new(&opts, &mut e) },
        VietpiiStatus::BadThreshold
    );
    assert!(e.is_null());
}

#[test]
fn a_nan_threshold_is_an_error_not_the_default() {
    let mut opts = vietpii_engine_options_default();
    opts.threshold = f32::NAN;
    let mut e: *mut VietpiiEngine = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_new(&opts, &mut e) },
        VietpiiStatus::BadThreshold
    );
    assert!(e.is_null());
}

#[test]
fn hash_without_key_is_an_error_not_a_panic() {
    let e = new_default_engine();
    let op = VietpiiOperator {
        kind: VietpiiOperatorKind::Hash,
        keep_last: 0,
        mask_char: 0,
        key: ptr::null(),
        key_len: 0,
        hash_len: 0,
    };
    let mut r: *mut VietpiiRedaction = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_redact(e, TEXT.as_ptr(), TEXT.len(), &op, &mut r) },
        VietpiiStatus::InvalidOperator
    );
    assert!(r.is_null());
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn invalid_utf8_is_rejected() {
    let e = new_default_engine();
    let bad: [u8; 3] = [0xff, 0xfe, 0xfd];
    let mut f: *mut VietpiiFindings = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_analyze(e, bad.as_ptr(), bad.len(), &mut f) },
        VietpiiStatus::InvalidUtf8
    );
    assert!(f.is_null());
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn null_arguments_give_a_status_not_a_crash() {
    let mut f: *mut VietpiiFindings = ptr::null_mut();
    assert_eq!(
        unsafe { vietpii_engine_analyze(ptr::null(), TEXT.as_ptr(), TEXT.len(), &mut f) },
        VietpiiStatus::NullPointer
    );
    let e = new_default_engine();
    assert_eq!(
        unsafe { vietpii_engine_analyze(e, TEXT.as_ptr(), TEXT.len(), ptr::null_mut()) },
        VietpiiStatus::NullPointer
    );
    unsafe { vietpii_engine_free(e) };

    // Hàm `free` và các getter phải chịu được NULL: bên gọi hay giải phóng
    // trong đường dẫn lỗi, khi handle chưa kịp tạo.
    unsafe { vietpii_engine_free(ptr::null_mut()) };
    unsafe { vietpii_findings_free(ptr::null_mut()) };
    unsafe { vietpii_redaction_free(ptr::null_mut()) };
    unsafe { vietpii_owned_str_free(ptr::null_mut()) };
    assert_eq!(flen(ptr::null()), 0);
    assert!(fdata(ptr::null()).is_null());
    assert!(s(rtext(ptr::null())).is_none());
}

#[test]
fn empty_text_is_fine() {
    let e = new_default_engine();
    let mut f: *mut VietpiiFindings = ptr::null_mut();
    // `ptr` NULL với `len` 0: đúng cái mà `[]byte(nil)` của Go gửi sang.
    assert_eq!(
        unsafe { vietpii_engine_analyze(e, ptr::null(), 0, &mut f) },
        VietpiiStatus::Ok
    );
    assert_eq!(flen(f), 0);
    assert!(fdata(f).is_null());
    unsafe { vietpii_findings_free(f) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn notes_are_readable_and_bounded() {
    let e = new_default_engine();
    let f = analyze(e, TEXT);
    let n = flen(f);
    let items = unsafe { std::slice::from_raw_parts(fdata(f), n) };
    let mut seen = 0;
    for (i, it) in items.iter().enumerate() {
        for j in 0..it.note_count {
            assert!(s(fnote(f, i, j)).is_some());
            seen += 1;
        }
        // Ngoài phạm vi thì NULL, không panic.
        assert!(s(fnote(f, i, it.note_count)).is_none());
    }
    assert!(seen > 0, "lõi phải giải thích ít nhất một kết quả");
    assert!(s(fnote(f, 9999, 0)).is_none());
    unsafe { vietpii_findings_free(f) };
    unsafe { vietpii_engine_free(e) };
}

#[test]
fn entity_catalogue_is_complete() {
    let n = vietpii_entity_len();
    assert!(n >= 14);
    for i in 0..n {
        let mut info = VietpiiEntityInfo {
            label: VietpiiStr {
                ptr: ptr::null(),
                len: 0,
            },
            description: VietpiiStr {
                ptr: ptr::null(),
                len: 0,
            },
            sensitivity: VietpiiStr {
                ptr: ptr::null(),
                len: 0,
            },
            in_default_set: 0,
        };
        assert_eq!(
            unsafe { vietpii_entity_at(i, &mut info) },
            VietpiiStatus::Ok
        );
        assert!(!s(info.label).unwrap().is_empty());
        assert!(!s(info.description).unwrap().is_empty());
        assert!(
            ["sensitive", "basic", "not_personal"].contains(&s(info.sensitivity).unwrap().as_str())
        );
    }
    let mut info = VietpiiEntityInfo {
        label: VietpiiStr {
            ptr: ptr::null(),
            len: 0,
        },
        description: VietpiiStr {
            ptr: ptr::null(),
            len: 0,
        },
        sensitivity: VietpiiStr {
            ptr: ptr::null(),
            len: 0,
        },
        in_default_set: 0,
    };
    assert_eq!(
        unsafe { vietpii_entity_at(n, &mut info) },
        VietpiiStatus::OutOfRange
    );
}

#[test]
fn version_is_reported() {
    assert_eq!(s(vietpii_version()).as_deref(), Some(vietpii::VERSION));
}

/// Handle chỉ-đọc, mang được sang thread khác mà không phải vòng qua `usize`.
///
/// Cách thường thấy là `let addr = e as usize` rồi ép ngược lại trong closure,
/// vì `*const T` không `Send`. Nhưng cú vòng đó **xoá provenance của con trỏ**,
/// và Miri nói thẳng ra điều đó: "this program is using integer-to-pointer
/// casts ... which means that Miri might miss pointer bugs in this program".
/// Nghĩa là đúng cái test kiểm chuyện chia sẻ handle giữa nhiều thread lại hoá
/// ra là test Miri soi kém nhất — ngược hẳn với thứ ta cần. Bọc trong newtype
/// thì con trỏ đi nguyên vẹn, Miri theo dõi được đầy đủ.
#[derive(Clone, Copy)]
struct SharedEngine(*const VietpiiEngine);

// SAFETY: `vietpii_engine_analyze` nhận `*const VietpiiEngine` và không ghi gì
// vào engine, còn engine thì bất biến sau khi dựng xong. "Một handle const dùng
// được đồng thời từ nhiều thread" chính là tính chất mà test dưới đây tồn tại
// để chứng minh — nên nếu giả định này sai thì chính test này phải đổ, đó là
// điều ta muốn.
unsafe impl Send for SharedEngine {}

impl SharedEngine {
    /// Lấy con trỏ ra. Phải đi qua một phương thức, không đọc thẳng `shared.0`.
    ///
    /// Từ Rust 2021, closure bắt **từng trường rời** thay vì cả biến. Viết
    /// `shared.0` trong closure thì nó chỉ bắt đúng cái `*const VietpiiEngine`,
    /// không bắt `SharedEngine` — và thế là `unsafe impl Send` ở trên thành vô
    /// nghĩa, closure vẫn không `Send`. Gọi phương thức thì `self` là cả struct,
    /// nên closure bắt cả struct và `Send` mới có hiệu lực.
    fn ptr(self) -> *const VietpiiEngine {
        self.0
    }
}

#[test]
fn one_engine_serves_many_threads() {
    // Go gọi từ nhiều goroutine, Java từ nhiều thread. Nếu handle không chịu
    // được việc đó thì cả hai binding phải thêm lock, nên kiểm ở đây.
    let e = new_default_engine();
    let shared = SharedEngine(e);

    // Dưới Miri, 8 thread **không** chạy song song: Miri xen kẽ chúng trên một
    // bộ thông dịch duy nhất, nên mỗi lượt cộng thẳng vào thời gian mà không
    // mua thêm chút độ phủ nào. Hai chế độ kiểm hai thứ khác nhau: chạy thật
    // cần nhiều lượt và song song thật mới có cơ bắt được data race, còn giá
    // trị của Miri nằm ở bộ lập lịch xen kẽ và phép kiểm UB chứ không nằm ở
    // thông lượng. Vậy nên để số lượt lớn cho `cargo test` và số lượt nhỏ cho
    // Miri: vẫn qua đủ các lối xen kẽ, mà không ngốn mười mấy phút CI.
    let (threads, rounds) = if cfg!(miri) { (3, 2) } else { (8, 20) };

    let handles: Vec<_> = (0..threads)
        .map(|_| {
            std::thread::spawn(move || {
                for _ in 0..rounds {
                    let f = analyze(shared.ptr(), TEXT);
                    assert!(flen(f) >= 3);
                    unsafe { vietpii_findings_free(f) };
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    unsafe { vietpii_engine_free(e) };
}
