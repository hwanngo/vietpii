//! Nhận diện tên người ở chế độ chỉ-luật.
//!
//! Không có model, bộ này dựa vào ba tín hiệu: từ điển họ / tên đệm / tên gọi,
//! dạng viết hoa, và từ khóa ngữ cảnh ("họ và tên", "anh", "bệnh nhân"). Nó cố
//! tình **không** bắt tên một token và tên không có token nào trong từ điển:
//! phần đó là việc của model NER (feature `ner`).
//!
//! Hai nguồn báo thừa lớn nhất đã được xử lý riêng:
//!
//! - Địa danh trùng tên người ("Hà Nội", "Hồ Chí Minh") bị loại bằng danh mục
//!   đơn vị hành chính.
//! - Tên đường ("đường Lê Lợi") bị loại bằng từ khóa cấu trúc địa chỉ đứng trước;
//!   phần đó do recognizer ADDRESS bắt.

use super::{Doc, Recognizer, Word};
use crate::data::{
    ADDRESS_CUE_FORMS, ADMIN_UNITS, ETHNIC_SURNAMES, HONORIFICS, ORG_FILLERS, ROLE_PREFIXES,
    is_viet_syllable,
};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::{accented_key, has_accented_key};
use std::sync::LazyLock;

const NAME: &str = "person-rules";
const LEFT_WINDOW: usize = 32;
const RIGHT_WINDOW: usize = 8;
pub(super) const MAX_TOKENS: usize = 5;

// "nui" (núi), "ho" (hồ). Sau khi bỏ dấu chúng trùng với những từ cực kỳ phổ biến
// ("cho" là giới từ, "song" là liên từ), nên dùng làm dấu hiệu địa chỉ sẽ chặn
// mất tên người đứng sau. Mất một tên tệ hơn thừa một địa chỉ.

/// Tên đệm chỉ dùng để làm tên đệm, không dùng làm gì khác.
///
/// `Thị` và `Văn` đứng **bên trong** một dãy ba thành tố trở lên là dấu hiệu tên
/// người gần như không lẫn được. Nó quan trọng vì cứu đúng nhóm mà từ điển họ bỏ
/// rơi: họ của 53 dân tộc thiểu số (Ksor, Kpă, Bế, Cà, Lò, Sùng, Thào, Điểu,
/// Pinăng, Zơrâm…) không có trong `surnames.txt`, nhưng rất nhiều người trong số
/// đó vẫn mang tên đệm Việt — "Bế Văn Khánh", "Cà Thị Mỏn", "Sùng Thị Máy".
///
/// Phải nằm bên trong, vì `Văn` cũng là từ thường: "Văn phòng", "Văn bản".
// Hai danh sách dưới đây CỐ Ý ở lại trong code, không ra `data/`: chúng không
// phải từ vựng để ai đó mở rộng, mà là một phần của chính luật — mỗi mục chỉ có
// nghĩa cùng với đoạn code đọc nó. Thêm từ vào đây mà không sửa luật thì vô
// nghĩa hoặc sai. Mọi từ vựng THẬT đã nằm ở `crates/vietpii/data/`.
const NAME_MIDDLE_MARKERS: &[&str] = &["thi", "van"];

/// Chữ đệm chỉ giới tính của một số dân tộc, đứng **trước** tên gọi.
///
/// Người Ê Đê và Gia Rai đặt tên gọi trước, họ (tên dòng họ) sau — ngược với
/// người Kinh — và đệm `Y` cho nam, `H'` cho nữ. Người Cơ Ho, Mạ dùng `K'` cho
/// nam và `Ka` cho nữ. Nguồn: Wikipedia tiếng Việt, "Tên người dân tộc thiểu số
/// tại Việt Nam" (CC BY-SA 4.0) — chỉ lấy **quy ước cấu trúc**, không lấy danh
/// sách họ — bài đó đang gắn nhãn sơ khai, "cần thêm chú thích nguồn gốc" và
/// "có thể chứa nghiên cứu chưa được công bố", nên không đủ tin cậy làm dữ liệu.
///
/// Quy ước đặt tên là **dữ kiện**, không phải biểu đạt có bản quyền, nên lấy nó
/// không cần giấy phép nào: chính CC cũng nói giấy phép của họ không áp đặt điều
/// kiện lên việc dùng những gì không có bản quyền nền. Ghi nguồn ở đây là để
/// kiểm chứng được, không phải vì nghĩa vụ pháp lý.
const GENDER_PREFIXES: &[&str] = &["y", "ka"];

/// Thành tố có nháy đơn bên trong, như `H'Hen`, `K'Brồi`, `Bh'riu`.
///
/// Trước dấu nháy là một hay hai phụ âm. Nhờ vậy sở hữu cách và rút gọn của tiếng Anh
/// (`Women's`, `We're`), mạo từ tiếng Pháp (`L'Oréal`) và họ Ireland (`O'Connor`) ở
/// ngoài: trên tin tức và Wikipedia, chúng từng là đa số của nhóm này.
pub(super) fn has_apostrophe(w: &Word<'_>) -> bool {
    // Phụ âm chiếm một hay hai byte, nên dấu nháy chỉ có thể mở đầu ở byte 1 hay 2.
    let quote = |i: usize| matches!(w.raw.as_bytes().get(i), Some(b'\'' | 0xE2));
    if !quote(1) && !quote(2) {
        return false;
    }
    let Some((head, tail)) = w.raw.split_once(['\'', '\u{2019}']) else {
        return false;
    };
    let head = head.as_bytes();
    let consonant = |b: &u8| {
        !matches!(b.to_ascii_lowercase(), b'a' | b'e' | b'i' | b'o' | b'u')
            && b.is_ascii_alphabetic()
    };
    (head == "Đ".as_bytes() || (1..=2).contains(&head.len()) && head.iter().all(consonant))
        && !matches!(head, [b'L' | b'D' | b'C' | b'S' | b'J' | b'l' | b'd'])
        && tail.chars().take(2).filter(|c| c.is_alphabetic()).count() == 2
}

const SPACED_APOSTROPHE: &str = "`H'` cách tên một dấu cách";

/// Dấu hiệu tên người không phụ thuộc từ điển họ Kinh.
///
/// Ba dấu hiệu, đều là **quy ước cấu trúc** chứ không phải danh sách tên, nên
/// chúng bao được cả những họ chưa ai đưa vào từ điển nào:
///
/// 1. Nháy đơn bên trong một thành tố viết hoa (`H'Hen`, `K'Brồi`, `Bh'riu`).
///    Trong văn bản tiếng Việt, dạng này gần như chỉ gặp ở tên người.
/// 2. `Y` / `Ka` mở đầu dãy: chữ đệm chỉ giới tính.
/// 3. `A` nằm giữa dãy: kiểu đặt tên của người H'Mông (`Vàng A Dìn`).
fn ethnic_marker(run: &[Word<'_>]) -> Option<&'static str> {
    // Chốt: hàm tra `run[0]` bên dưới, và từ `trims_as_leading_filler` nó được
    // gọi với phần dãy còn lại sau khi cắt, nên dãy rỗng là có thể.
    let first = run.first()?;
    if run.iter().any(has_apostrophe) {
        return Some("nháy đơn trong thành tố tên");
    }
    if GENDER_PREFIXES.contains(&first.folded) {
        return Some("chữ đệm chỉ giới tính mở đầu");
    }
    // `H' Lan Niê`: gõ thừa dấu cách sau nháy, nên khoảng giữa rộng hơn một dấu cách.
    if first.folded == "h" && run.get(1).is_some_and(|w| w.nstart - first.nend >= 2) {
        return Some(SPACED_APOSTROPHE);
    }
    // `H Đim Byă`, `H Wen Ayŭn`: tên nữ Ê Đê viết không nháy, có âm tiết không phải tiếng Việt.
    if first.raw == "H"
        && run.len() >= 2
        && run[1..].iter().all(|w| w.name_shaped() && !w.has_digit)
        && run[1..].iter().any(|w| !is_viet_syllable(w.folded))
        // `H Krông Năng`, `H Ea Kar`: `H` là huyện.
        && !matches!(
            run[1].folded,
            "krong" | "dak" | "dac" | "ea" | "ia" | "cu" | "chu" | "kong" | "lak" | "kbang" | "buon"
        )
    {
        return Some("chữ đệm `H` mở đầu, theo sau là âm tiết Ê Đê");
    }
    if run.len() >= 3 && run[1..run.len() - 1].iter().any(|w| w.folded == "a") {
        return Some("`A` nằm giữa dãy");
    }
    None
}

pub(crate) struct PersonRecognizer;

impl Recognizer for PersonRecognizer {
    fn name(&self) -> &'static str {
        NAME
    }

    fn entities(&self) -> &'static [Entity] {
        // Cả ADDRESS: `ở 15 Lý Tự Trọng` có hình dạng một cái tên.
        &[Entity::Person, Entity::Address]
    }

    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>) {
        let first = out.len();
        for run in candidate_runs(doc) {
            if let Some(f) = score_run(doc, run) {
                out.push(f);
            }
        }
        lowercase_names(doc, first, out);
        super::placed_names::add(doc, first, out);
    }
}

/// Trừ vào điểm của một tên viết thường: mất chữ hoa là mất một bằng chứng.
const LOWERCASE_PENALTY: f32 = 0.10;

/// Họ mà bản viết thường gần như không phải một từ thường.
///
/// Phần lớn họ còn lại là từ thường (`hồ`, `lý`, `cao`, `lưu`, `mai`, `kim`), và
/// `quản lý thị trường` thì có đủ họ lẫn "tên đệm" `thị`.
const PLAIN_SURNAMES: &[&str] = &[
    "nguyen", "tran", "pham", "hoang", "huynh", "le", "bui", "dinh", "trinh", "doan", "phan", "vu",
    "vo", "dang", "do", "ngo", "duong", "truong",
];

/// Những họ ở trên mà bỏ dấu đi thì lại thành từ thường: `đang`, `do`, `vỏ`.
const PLAIN_ONLY_WITH_ACCENTS: &[&str] = &[
    "phan", "vu", "vo", "dang", "do", "ngo", "duong", "truong", "doan",
];

/// Tiếng đệm cuối câu, không bao giờ là âm tiết cuối của tên.
const PARTICLES: &[&str] = &[
    "a", "nhe", "oi", "nha", "nhi", "day", "roi", "do", "nho", "luon", "voi", "di", "nua", "ne",
    "u", "vay", "la", "va", "da", "co",
];

/// Tên người gõ thường, như trong tin nhắn: `em tên là lê thị thu nguyệt`.
///
/// Chữ hoa vốn là thứ tách tên khỏi từ thường. Thiếu nó thì phải có bằng chứng
/// khác thế chỗ:
///
/// - `thị`/`văn` đứng ngay sau một họ, hoặc
/// - một nhãn chỉ tên đứng sát trước, có dấu `:`/`=` hay chữ "là".
///
/// Họ trùng từ thường thì cần **cả hai**. Mọi thành tố phải có trong từ điển, trừ
/// âm tiết cuối. Chỉ xét tại hai loại mốc ấy chứ không tra từng từ thường.
fn lowercase_names(doc: &Doc<'_>, first: usize, out: &mut Vec<Finding>) {
    let w = doc.words;
    // Các tên viết hoa đã tìm được, tăng dần theo vị trí.
    let known = first..out.len();
    for i in 1..w.len() {
        // Mọi mục của `NAME_MIDDLE_MARKERS` dài ba byte. Hỏi độ dài trước thì gần
        // hết từ của văn bản ra về mà không bị đọc một chữ nào.
        if w[i].folded.len() != 3
            || !NAME_MIDDLE_MARKERS.contains(&w[i].folded)
            || w[i].name_shaped()
        {
            continue;
        }
        // `thị trường`, `thị phần`: đây là một từ khác.
        if w[i].folded == "thi"
            && w.get(i + 1).is_some_and(|n| {
                matches!(
                    n.folded,
                    "truong" | "phan" | "gia" | "xa" | "tran" | "hieu" | "cong"
                )
            })
        {
            continue;
        }
        let introduced = plain_surname(w, i - 1)
            || i >= 2
                && only_spaces_between(doc.norm.text(), &w[i - 2], &w[i - 1])
                && HONORIFICS.contains(w[i - 2].folded)
                && accented(w, i - 1)
            || label_gap(doc, w[i - 1].start).is_some();
        if introduced {
            emit_lowercase(doc, i - 1, 3, &known, out);
        }
    }
    for end in doc.ctx.name_labels() {
        let i = w.partition_point(|x| x.start < end);
        let Some(mut head) = w.get(i) else { continue };
        let mut i = i;
        // `mình tên là …`: nhãn trong bảng dừng ở "tên".
        let copula = head.folded == "la";
        if copula {
            i += 1;
            let Some(next) = w.get(i) else { continue };
            head = next;
        }
        if head.name_shaped() || !plain_surname(w, i) {
            continue;
        }
        let gap = &doc.text[end..head.start];
        if !copula && !is_label_gap(gap) || gap.len() > 8 {
            continue;
        }
        let min = if gap.contains([':', '=']) { 2 } else { 3 };
        emit_lowercase(doc, i, min, &known, out);
    }
}

/// Giữa nhãn và giá trị chỉ có dấu nối, và có ít nhất một dấu gán.
fn is_label_gap(gap: &str) -> bool {
    gap.contains([':', '='])
        && gap
            .chars()
            .all(|c| matches!(c, ' ' | ':' | '=' | '"' | '\'' | '\t' | '*'))
}

/// Có nhãn chỉ tên người đứng sát trước byte `at` không.
pub(super) fn label_gap(doc: &Doc<'_>, at: usize) -> Option<()> {
    let end = doc.ctx.name_label_before(at)?;
    is_label_gap(doc.text.get(end..at)?).then_some(())
}

/// Văn bản quanh `i` có viết dấu không: `phan quốc bảo` thì có, dù `phan` không.
fn accented(w: &[Word<'_>], i: usize) -> bool {
    w[i..w.len().min(i + 3)].iter().any(|x| !x.raw.is_ascii())
}

pub(super) fn plain_surname(w: &[Word<'_>], i: usize) -> bool {
    let f = w[i].folded;
    // Họ `Nguyên` có thật nhưng hiếm; `nguyên văn` viết thường thì ở đâu cũng có.
    PLAIN_SURNAMES.contains(&f)
        && !(f == "nguyen" && w[i].raw.contains(['ê', 'Ê']))
        && w[i].surname_confidence() >= MIN_DICT_CONFIDENCE
        && (!PLAIN_ONLY_WITH_ACCENTS.contains(&f) || accented(w, i))
}

/// Dãy dài nhất bắt đầu ở `from` mà mọi thành tố đều là thành tố tên.
fn emit_lowercase(
    doc: &Doc<'_>,
    from: usize,
    min: usize,
    known: &std::ops::Range<usize>,
    out: &mut Vec<Finding>,
) {
    let w = doc.words;
    let hay = doc.norm.text();
    let mut to = from;
    while to < w.len()
        && to - from < MAX_TOKENS
        && !w[to].has_digit
        && (to == from || only_spaces_between(hay, &w[to - 1], &w[to]))
        && w[to].name_confidence() >= MIN_DICT_CONFIDENCE
    {
        to += 1;
    }
    if to - from < min || !leads_with_surname(&w[from..to]) {
        return;
    }
    to = super::placed_names::end_of_name(doc, from, to, false);
    // Tên gọi cuối ngoài từ điển: nhận khi sau nó không còn chữ nào nối tiếp, để
    // `lê thị thu nguyệt,` không bị che thiếu đúng phần tên gọi.
    if to - from >= 3
        && to - from < MAX_TOKENS
        && let Some(last) = w.get(to)
        && !last.has_digit
        && only_spaces_between(hay, &w[to - 1], last)
        && is_viet_syllable(last.folded)
        && !PARTICLES.contains(&last.folded)
        && w.get(to + 1)
            .is_none_or(|n| n.has_digit || !only_spaces_between(hay, last, n))
    {
        to += 1;
    }
    let run = &w[from..to];
    let persons = &out[known.clone()];
    let at = persons.partition_point(|f| f.end < run[run.len() - 1].end);
    if persons.get(at).is_some_and(|f| f.start <= run[0].start) {
        return;
    }
    if let Some(mut f) = score_run(doc, run) {
        f.score = (f.score - LOWERCASE_PENALTY).clamp(0.0, 1.0);
        out.push(f.note("viết thường: dựa vào nhãn hoặc tên đệm thay cho chữ hoa"));
    }
}

/// Giữa hai token chỉ có khoảng trắng (cùng một dòng).
fn only_spaces_between(text: &str, a: &Word<'_>, b: &Word<'_>) -> bool {
    // Soi chuỗi ĐÃ CHUẨN HÓA, không phải bản gốc: tokenizer vốn chạy trên chuỗi
    // đó, và với percent-encoding thì khoảng giữa hai token trong bản gốc là
    // "%20" chứ không phải dấu cách — soi bản gốc thì dãy tên vỡ ngay.
    // Với văn bản thường hai bản giống nhau: dấu câu và khoảng trắng chuẩn hóa
    // thành chính nó.
    let gap = &text[a.nend..b.nstart];
    !gap.is_empty()
        && gap
            .chars()
            .all(|c| c == ' ' || c == '\u{00a0}' || c == '\t')
}

/// Hai token liền nhau nối lại có phải một họ nhiều âm tiết không.
///
/// Họ của nhiều dân tộc có hai âm tiết — `Rơ Châm`, `Rơ Lan`, `Buôn Krông`,
/// `Niê Kdăm` — nên tra từng token là không bao giờ khớp.
pub(super) fn two_token_surname(w: &[Word<'_>], i: usize) -> bool {
    // Chốt rẻ trước: phần lớn token không mở đầu họ nhiều âm tiết nào, nên
    // thoát ở đây và khỏi nối chuỗi.
    if !crate::data::starts_multiword_surname(w[i].folded) {
        return false;
    }
    w.get(i + 1).is_some_and(|next| {
        let mut joined = String::with_capacity(w[i].folded.len() + next.folded.len() + 1);
        joined.push_str(w[i].folded);
        joined.push(' ');
        joined.push_str(next.folded);
        ETHNIC_SURNAMES.contains(&joined)
    })
}

/// Dưới mức này thì coi như không có trong từ điển.
///
/// `1.0` là khớp cả dấu, `0.5` là văn bản gốc viết không dấu nên không phân biệt
/// được, `0.0` là văn bản CÓ dấu mà dấu lệch — tức không phải từ đó. Lấy ngưỡng
/// `0.5` để vẫn nhận văn bản gõ không dấu (nội dung chuyển khoản, SMS), mà
/// không còn coi `Hòa`/`Thạnh`/`Chư`/`Phòng` là thành tố tên.
const MIN_DICT_CONFIDENCE: f32 = 0.5;

/// Token có thể là một thành tố tên: trong từ điển họ/đệm/tên của người Kinh,
/// hoặc là họ của một dân tộc thiểu số. **Có xét dấu.**
fn is_name_component(w: &[Word<'_>], i: usize) -> bool {
    w[i].name_confidence() >= MIN_DICT_CONFIDENCE || two_token_surname(w, i)
}

/// Token mở đầu dãy có phải một họ không, **có xét dấu**.
fn leads_with_surname(run: &[Word<'_>]) -> bool {
    run[0].surname_confidence() >= MIN_DICT_CONFIDENCE || two_token_surname(run, 0)
}

/// Token ở `i` là **từ dẫn** cần cắt (lời chào, từ xưng hô, nhãn trường) chứ
/// không phải thành tố mở đầu của tên?
///
/// Vắng mặt trong từ điển **không** chứng tỏ là từ dẫn: họ của 53 dân tộc thiểu
/// số không có trong `surnames.txt`. Nên ba dấu hiệu dưới đây ghim vị trí bắt
/// đầu của tên, và khi có chúng thì token được giữ lại dù từ điển không biết nó.
// Bốn chốt dưới đây đều CÒN CẦN, đã đo bằng cách bỏ từng cái rồi chạy lại bộ
// viết tay (F1 PERSON, mốc 0,936):
//
//   bỏ chốt nháy-đơn-tại-token    -> 0,912   (−0,024)
//   bỏ chốt tên-đệm-ngay-sau      -> 0,835   (−0,101)  ← gánh nhiều nhất
//   bỏ chốt nháy-đơn-ngay-sau     -> 0,925   (−0,011)
//   bỏ chốt xưng-hô-cũng-là-họ    -> 0,933   (−0,003)
//
// Chúng KHÔNG trùng với việc xét dấu: xét dấu quyết định một token có phải thành
// tố tên, còn bốn chốt này quyết định dãy BẮT ĐẦU ở đâu. Hai việc khác nhau.
fn trims_as_leading_filler(w: &[Word<'_>], i: usize, end: usize) -> bool {
    let tok = &w[i];
    if tok.raw == "H" && ethnic_marker(&w[i..end]).is_some() {
        return false;
    }
    let honorific = HONORIFICS.contains(tok.folded);
    if !honorific && is_name_component(w, i) {
        return false;
    }

    // Chốt "xưng hô cũng là họ": từ này vừa là xưng hô vừa là một cái họ, và
    // cắt nó đi thì phần còn lại không còn gì đỡ. `Chau` là họ Khmer (vùng Châu Đốc) mà bỏ dấu thì trùng
    // `cháu`, từ gọi người nhỏ tuổi; cắt đi còn "Sóc Khon", không thành tên.
    // Chỉ chốt khi phần còn lại THẬT SỰ trống: "Cháu Nguyễn Văn An" vẫn cắt
    // đúng, vì phần sau đầy mục từ điển, và "Chị H'Hen Êban" cũng vậy nhờ dấu
    // hiệu nháy đơn.
    if honorific
        && is_name_component(w, i)
        && !(i + 1..end).any(|k| is_name_component(w, k))
        && ethnic_marker(&w[i + 1..end]).is_none()
    {
        return false;
    }

    // Chốt "viết đúng một cái họ": `Chu Song Tuyền`, `Ma Thanh Đạt`. Xưng hô viết
    // là `Chú`, `Má`, nên dấu phân biệt được. Không cắt khi ngay sau đã là một họ
    // (`Chu Nguyen Van An`). `Ông` thì chính tả giống hệt xưng hô, mà họ Ông
    // hiếm hơn nhiều, nên vẫn cắt: phần tên đứng sau vẫn được che.
    if honorific
        && end - i >= 3
        && tok.surname_confidence() >= MIN_DICT_CONFIDENCE
        // `Chu Hà Khôi`, `Châu Hoàng Hải`: chữ sau cũng là một họ, nhưng văn bản có dấu
        // mà không viết `Chú`, `Cháu`.
        && (!leads_with_surname(&w[i + 1..end])
            || w[i..end].iter().any(|x| !x.raw.is_ascii()))
        && ((i + 1..end).all(|k| is_name_component(w, k))
            || w[i + 1..end].iter().any(|x| !x.raw.is_ascii()))
        && tok.folded != "ong"
    {
        return false;
    }

    // Chốt "nháy đơn tại token": chính nó là thành tố tên có nháy đơn
    // (`H'Hen`, `K'Brồi`), nên không phải từ dẫn.
    if has_apostrophe(tok) {
        return false;
    }
    if let Some(next) = w.get(i + 1) {
        // Chốt "tên đệm ngay sau": `Thị`/`Văn` đứng liền sau, nên token này là
        // họ. Thiếu chốt này thì "Sùng Thị Máy" bị cắt thành "Thị Máy" — và đây
        // là chốt gánh nhiều nhất trong bốn cái.
        if NAME_MIDDLE_MARKERS.contains(&next.folded) {
            return false;
        }
        // Chốt "nháy đơn ngay sau": thành tố sau có nháy đơn, nên token này là
        // họ — "Rmah H'Lưn". Trừ từ xưng hô, vì "Chị H'Hen Êban" phải cắt `Chị`.
        if has_apostrophe(next) && !honorific {
            return false;
        }
    }
    true
}

fn gap_is_tab(doc: &Doc<'_>, pair: &[Word<'_>]) -> bool {
    doc.text.as_bytes()[pair[0].end] == b'\t'
}

/// Nguyên văn giữa token `i` và token kế tiếp.
fn gap_after<'a>(doc: &Doc<'a>, i: usize) -> &'a str {
    doc.words
        .get(i + 1)
        .map_or("", |next| &doc.text[doc.words[i].end..next.start])
}

/// Danh xưng đứng **sau** tên trên vé máy bay.
const TITLES: &[&str] = &["MR", "MS", "MRS", "MSTR", "MISS"];

/// `w[i]` là họ trong `HO/TEN DEM TEN`. Đòi ít nhất hai chữ sau gạch chéo, để
/// `VO/CHONG` hay `HA/NOI` không thành tên người.
fn names_a_passenger(doc: &Doc<'_>, i: usize) -> bool {
    let w = doc.words;
    let [Some(given), Some(next)] = [w.get(i + 1), w.get(i + 2)] else {
        return false;
    };
    w[i].all_caps
        && given.all_caps
        && next.all_caps
        && &doc.text[w[i].end..given.start] == "/"
        && &doc.text[given.end..next.start] == " "
        && w[i].surname_confidence() > 0.0
        && is_name_component(w, i + 1)
        && (TITLES.contains(&next.raw) || is_name_component(w, i + 2))
}

/// `Trần Quốc Bảo Địa chỉ: …`: chữ hoa cuối dãy mở đầu nhãn kế tiếp.
pub(super) fn is_half_a_label(doc: &Doc<'_>, last: usize) -> bool {
    let w = doc.words;
    w.get(last + 1).is_some_and(|next| {
        only_spaces_between(doc.norm.text(), &w[last], next)
            && !next.capitalized
            // `Triệu Quí Tú Hồ và …`: `Hồ` không phải `Họ`.
            && (w[last].raw.is_ascii()
                || matches!(
                    crate::normalize::nfc_lower(w[last].raw).as_str(),
                    "địa" | "họ" | "điện" | "ngày" | "giới" | "nơi" | "quê"
                ))
            && matches!(
                (w[last].folded, next.folded),
                ("dia", "chi")
                    | ("ho", "ten" | "va")
                    | ("dien", "thoai")
                    | ("ngay", "sinh" | "cap")
                    | ("gioi", "tinh")
                    | ("noi", "sinh" | "cap" | "o")
                    | ("que", "quan")
            )
    })
}

fn opens_a_new_field(rest: &[Word<'_>]) -> bool {
    const LABELS: &[&str] = &[
        "ck", "bks", "sdt", "stk", "cccd", "cmnd", "gplx", "mst", "bhxh", "bhyt", "ns", "imei",
        "ip", "dob", "sbd",
    ];
    LABELS.contains(&rest[0].folded)
        || rest.get(1).is_some_and(|next| {
            matches!(
                (rest[0].folded, next.folded),
                ("chuyen", "tien" | "khoan")
                    | ("thanh", "toan")
                    | ("tra" | "gui" | "nop" | "dong", "tien")
            )
        })
}

/// Một dãy viết hoa dài hơn chừng này thì không đọc tiếp một lượt: mỗi cái tên cắt ra từ nó
/// lại đi hết phần còn lại, nên một dòng 1 MB toàn chữ hoa đầu từng mất hàng phút.
const LONGEST_RUN: usize = 48;

/// Các dãy token liên tiếp có dạng tên người.
fn candidate_runs<'d, 'a>(doc: &'d Doc<'a>) -> Vec<&'d [Word<'a>]> {
    let mut runs = Vec::new();
    let w = doc.words;
    // Cụm liền mạch dấu cách vừa dò: chỗ kết thúc, và chữ hoa bị hỏng cuối cùng trong nó.
    // Nhớ lại để nhiều dãy trong cùng một câu không dò câu ấy nhiều lần: một dòng 1 MB có
    // chữ `MoMo` từng mất tám giây.
    let mut cluster = (0, None);

    let mut i = 0;
    while i < w.len() {
        if !w[i].name_shaped() {
            i += 1;
            continue;
        }
        let start = i;
        // Nới dãy qua token sai dạng tên, nhưng CHỈ trong văn bản đã bị làm
        // hỏng chữ hoa — nhận ra bằng một token có chữ thường rồi chữ hoa ngay
        // sau ("nhUNG"). Văn bản người viết không có dạng đó; nó là dấu vết của
        // một cột bị viết hoa máy móc rồi ghép lại, đúng ca "VÕ thị HỒNG nhUNG".
        //
        // Đây là bản thứ ba. Hai bản trước nới luật cho MỌI dãy — một bản đòi
        // dãy có token toàn hoa, một bản đòi khớp đúng dấu — và cả hai đều lỗ
        // trên dữ liệu sinh (F1 0,891 -> 0,879 và 0,882), vì span nuốt thêm một
        // từ viết thường ở đuôi trên khoảng 1,3% tên đã tìm đúng. Điều kiện
        // "chữ hoa bị hỏng" thì không bắn chút nào trên văn bản lành, nên nó
        // không có giá.
        // Vòng ngoài nhảy `i = j` qua cả dãy đã khớp, nên đoạn này chạy một
        // lần cho mỗi dãy ứng viên, không phải mỗi token — không phải bậc hai.
        // (Tôi từng nghĩ là bậc hai và thay bằng một mảng hậu tố tính trước; số
        // đo nói nó chậm hơn một chút vì thêm cấp phát, nên giữ bản đơn giản.)
        //
        // Cửa sổ chỉ được dò khi có người hỏi tới, và chỉ trong văn bản thật
        // sự bị hỏng chữ hoa. Nó chạy tới hết **cụm liền mạch dấu cách**, tức
        // cả câu trong văn xuôi, nên dò sẵn nghĩa là mỗi chữ hoa đầu câu — thứ
        // có ở mọi câu — kéo theo một lượt đi hết câu ấy rồi vứt đi.
        //
        // `any_internal_caps` trả lời một lần cho cả văn bản: không có token
        // nào hỏng chữ hoa thì không cửa sổ nào có, nên câu trả lời y hệt mà
        // không đụng tới token nào. Đo được **−2,3 ms trên 2 MB**. Xem mục 44
        // của `docs/verification.md`.
        let mut j = i + 1;
        while j < w.len()
            && j - i < LONGEST_RUN
            && (only_spaces_between(doc.norm.text(), &w[j - 1], &w[j])
                || j == i + 1 && w[i].raw == "H" && matches!(gap_after(doc, i), "' " | "’ "))
        {
            // `NGUYỄN THỊ LÀI    Tuổi: 71`: khoảng trống rộng là ranh giới cột, trừ khi
            // chính cái tên được giãn đều như thế.
            // Dấu tab cũng vậy: hai tên ở hai cột kề nhau từng gộp thành một dãy quá dài
            // rồi bị bỏ cả hai.
            if j - i >= 2
                && !matches!(&doc.text[w[j - 1].end..w[j].start], " " | "\u{a0}")
                && w[i..j]
                    .windows(2)
                    .all(|p| p[1].start - p[0].end == 1 && !gap_is_tab(doc, p))
            {
                break;
            }
            if !w[j].name_shaped() {
                let mangled = doc.norm.any_internal_caps() && {
                    if i >= cluster.0 {
                        let mut k = i + 1;
                        while k < w.len() && only_spaces_between(doc.norm.text(), &w[k - 1], &w[k])
                        {
                            k += 1;
                        }
                        cluster = (k, (i..k).rev().find(|&t| w[t].internal_caps));
                    }
                    cluster.1.is_some_and(|t| t >= i)
                };
                if !(mangled && !w[j].has_digit && is_name_component(w, j)) {
                    break;
                }
            }
            j += 1;
        }
        // `NGUYEN/THI HONG VAN MS`: vé máy bay viết họ, gạch chéo, tên, danh xưng.
        let passenger = j == start + 1 && names_a_passenger(doc, start);
        if passenger {
            j += 1;
            while j < w.len()
                && w[j].all_caps
                && only_spaces_between(doc.norm.text(), &w[j - 1], &w[j])
            {
                j += 1;
            }
        }
        if j - start >= 3 && w[j - 1].all_caps && TITLES.contains(&w[j - 1].raw) {
            j -= 1;
        }
        // `TRAN QUOC BAO CHUYEN TIEN`, `Mai Xuân Thưởng BKS`: hết tên, sang nhãn kế
        // tiếp hay nội dung chuyển khoản.
        if let Some(k) = (start + 2..j).find(|&k| {
            // `NGUYEN VAN THANH TOAN`: tên không dừng ở chữ đệm.
            w[k].all_caps
                && !NAME_MIDDLE_MARKERS.contains(&w[k - 1].folded)
                && opens_a_new_field(&w[k..j])
                // `BÀ TRẦN THỊ HOA Ở SỐ 18`. Chữ một ký tự không được tính là viết hoa toàn bộ.
                // `CÔNG NHÂN LÒ VĂN HẶC BỊ NGÃ`: sang vị ngữ.
                || matches!(w[k].raw, "BỊ" | "ĐÃ" | "ĐANG" | "ĐƯỢC" | "KHÔNG" | "NGHỈ" | "XIN")
                    && k + 1 < j
                    && w[k - 1].all_caps
                    && !NAME_MIDDLE_MARKERS.contains(&w[k - 1].folded)
                    && (k.saturating_sub(4).max(start)..k - 1).any(|t| {
                        (w[t].surname_confidence() >= 1.0
                            || super::placed_names::is_rare_surname(&w[t]))
                            && (t + 1..k - 1).all(|x| is_name_component(w, x))
                            && (is_name_component(w, k - 1)
                                || NAME_MIDDLE_MARKERS.contains(&w[k - 2].folded))
                    })
                || w[k].raw == "Ở"
                    && w[k - 1].all_caps
                    && (k.saturating_sub(3).max(start)..k).all(|t| is_name_component(w, t))
        }) {
            j = k;
        }
        if j - start >= 3 && is_half_a_label(doc, j - 1) {
            j -= 1;
        }
        // Cắt từ dẫn ở đầu dãy: "Anh Nguyễn Văn An" -> "Nguyễn Văn An",
        // "Chào Trương Khanh" -> "Trương Khanh", "Khách Thai Danh Tinh" ->
        // "Thai Danh Tinh". Cắt cả từ xưng hô và từ không có trong từ điển tên
        // (lời chào, nhãn trường), vì chúng viết hoa nên lọt vào dãy token.
        // Chỉ cắt khi phần còn lại vẫn có từ hai thành tố, nên "Trần Anh" và
        // "Anh An" không bị cắt mất tên.
        // Tên một thành tố thường bị bỏ (xem doc đầu file), nhưng thành tố có
        // nháy đơn là ngoại lệ: `K'Brồi` là một cái tên trọn vẹn của người Cơ
        // Ho, và dạng ấy trong văn bản tiếng Việt gần như chỉ là tên người. Giữ
        // mức tối thiểu hai thành tố thì "Ông K'Brồi" ra span lệch, kéo cả từ
        // xưng hô vào tên.
        let min_keep = if w[start..j].iter().any(has_apostrophe) {
            1
        } else {
            2
        };
        let mut from = start;
        // `tiếp nhận Nữ Nguyễn Phạm Hồng Khuê`, `TÔI HUỲNH VĨNH BÍNH CÓ NHẬN`: giới tính và
        // tiếng tự xưng đứng ngay trước một cái họ.
        if j - from > 3
            && matches!(
                crate::normalize::nfc_lower(w[from].raw).as_str(),
                "nữ" | "nam" | "tôi"
            )
            && (w[from + 1].surname_confidence() >= 1.0
                || super::placed_names::is_rare_surname(&w[from + 1]))
        {
            from += 1;
        }
        // `CHU TK DOAN VAN THUONG`.
        if j - from > 3 && w[from].folded == "chu" && matches!(w[from + 1].folded, "tk" | "the") {
            from += 2;
        }
        while from + min_keep < j
            && ethnic_marker(&w[from..j]) != Some(SPACED_APOSTROPHE)
            && trims_as_leading_filler(w, from, j)
        {
            from += 1;
        }
        // Chữ hoa toàn bộ: dời điểm bắt đầu tới họ.
        //
        // Vòng cắt trên dừng ngay khi gặp một token có trong từ điển tên, vì
        // vắng mặt trong từ điển không chứng tỏ là từ dẫn (họ của 53 dân tộc
        // không có trong `surnames.txt`). Ở văn bản thường thì không sao: dãy
        // token vốn đã vỡ tại ranh giới hoa-thường, nên `Tài xế Đoàn Minh Khoát`
        // chỉ cho dãy `Đoàn Minh Khoát`.
        //
        // Chữ hoa toàn bộ xoá mất ranh giới ấy. Khi đó một từ KHÔNG phải tên mà
        // tình cờ trùng một tên gọi có thật hàn cái tên thật vào những từ đứng
        // trước: `TÀI` trong `TÀI XẾ` là tên gọi, nên vòng cắt dừng tại đó và
        // `XẾ` không bao giờ được xét. Kết quả là `TÀI XẾ ĐOÀN MINH KHOÁT` ra
        // 0,29 (dưới ngưỡng) còn `TÀI XẾ TÊN ĐOÀN MINH KHOÁT` thì vượt
        // `MAX_TOKENS` và mất hẳn.
        //
        // Câu hỏi "tên bắt đầu ở đâu" khi mất tín hiệu hoa-thường được trả lời
        // bằng vị trí của HỌ. Chỉ chạy khi dãy chưa mở đầu bằng một họ, nên năm
        // cái tên hoa mở đầu bằng họ không bị đụng tới.
        //
        // `ethnic_marker` phải được chừa: `GIÀNG A KHÚA` chỉ có `GIÀNG` trong từ
        // điển, và dời theo họ ở đây thì hỏng span của chính những cái tên mà
        // `05-ethnic-names.txt` sinh ra để giữ.
        //
        // Và MỌI token của đoạn dời tới phải có trong từ điển. Chốt này không
        // phải đề phòng suông: bản đầu không có nó, và nó dựng lên
        // `LẠI CÁC MÃ ĐƠN` ở 0,76 từ câu `BẢNG TỔNG HỢP CHỈ CÒN LẠI CÁC MÃ ĐƠN`
        // — `LẠI` là một cái họ thật, nên điểm bắt đầu nhảy vào giữa câu. Một
        // báo thừa 0,76 còn tệ hơn lượt bỏ sót mà bản vá định chữa.
        //
        // Đòi từ điển phủ kín CHỈ ở nhánh này là có lý: ở đây tín hiệu hoa-thường
        // đã mất mà vị trí bắt đầu còn phải ĐOÁN, nên mức bằng chứng phải cao
        // hơn. Nhánh này không chạy cho dãy vốn đã mở đầu bằng họ, nên nó không
        // với tới `GIÀNG A KHÚA` hay `SÙNG THỊ MÁY`.
        if w[from..j].iter().all(|x| x.all_caps)
            && !leads_with_surname(&w[from..j])
            && ethnic_marker(&w[from..j]).is_none()
            && let Some(k) = (from + 1..j).find(|&k| {
                j - k >= min_keep
                    && leads_with_surname(&w[k..j])
                    && (k..j).all(|t| is_name_component(w, t))
            })
        {
            from = k;
        }
        // Nếu cắt hết mà chẳng còn thành tố tên nào thì dãy này không phải tên.
        //
        // Dấu hiệu cấu trúc của tên dân tộc thiểu số cũng mở được cổng này: họ
        // của 53 dân tộc không có trong `surnames.txt`, nên "H'Hen Êban" không
        // có một thành tố nào trong từ điển và trước đây bị loại tại đây — tức
        // là trượt trước khi được tính điểm.
        if !(from..j).any(|k| is_name_component(w, k)) && ethnic_marker(&w[from..j]).is_none() {
            i = j;
            continue;
        }
        // `Lê Thị Thu Nguyệt Trần Quốc Bảo`: hai họ tên nối nhau. Dài quá `MAX_TOKENS` thì
        // cả hai bị bỏ, nên cắt ở họ thứ hai.
        if j - from > MAX_TOKENS
            && leads_with_surname(&w[from..j])
            && (from..j).all(|k| is_name_component(w, k))
            && let Some(k) = [3, 4, 2]
                .iter()
                .map(|n| from + n)
                .find(|&k| k + 2 <= j && leads_with_surname(&w[k..j]))
        {
            j = k;
        }
        let len = j - from;
        if (min_keep..=MAX_TOKENS).contains(&len) {
            runs.push(&w[from..j]);
        }
        i = j;
    }
    runs
}

/// Bỏ các từ đệm doanh nghiệp ở cuối chuỗi, để từ khóa tổ chức lộ ra.
///
/// `"va"` được bỏ **chỉ khi** trước đó đã bỏ được một từ đệm thật, vì nó là từ
/// nối *giữa* các từ đệm ("Thương mại và Dịch vụ"), không phải từ đệm. Cho nó
/// đứng một mình thì "Hiệu trưởng và Nguyễn Văn An" rút về "truong", trùng từ
/// khóa địa chỉ, và một cái tên thật bị chặn mất.
fn strip_org_fillers(mut before: &str) -> &str {
    /// Byte cuối của mọi từ đệm, kể cả `va`. Gần hết các đoạn ra về ở phép hỏi này.
    static LAST_BYTES: LazyLock<[bool; 256]> = LazyLock::new(|| {
        let mut last = [false; 256];
        for b in ORG_FILLERS
            .iter()
            .chain([&"va"])
            .filter_map(|f| f.bytes().last())
        {
            last[usize::from(b)] = true;
        }
        last
    });
    let mut stripped_any = false;
    'outer: loop {
        if !before
            .bytes()
            .last()
            .is_some_and(|b| LAST_BYTES[usize::from(b)])
        {
            return before;
        }
        for f in ORG_FILLERS.iter().chain(stripped_any.then_some(&"va")) {
            if let Some(rest) = before.strip_suffix(*f) {
                // Phải đúng ranh giới từ, nếu không "va" sẽ cắt vào "Nha".
                if rest
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_alphanumeric())
                {
                    before = rest.trim_end_matches(|c: char| !c.is_alphanumeric());
                    stripped_any = true;
                    continue 'outer;
                }
            }
        }
        return before;
    }
}

type Cue = (String, Vec<String>);

/// [`ADDRESS_CUE_FORMS`] chia theo byte cuối của từ khóa.
static CUES_BY_LAST_BYTE: LazyLock<Vec<Vec<&'static Cue>>> = LazyLock::new(|| {
    let mut by_last = vec![Vec::new(); 256];
    for entry in ADDRESS_CUE_FORMS.iter() {
        if let Some(b) = entry.0.bytes().last() {
            by_last[usize::from(b)].push(entry);
        }
    }
    by_last
});

/// Ngay trước dãy có từ chỉ địa chỉ / tổ chức không.
///
/// Khớp trên bản đã bỏ dấu, để chịu được văn bản gõ không dấu, rồi **xác nhận
/// lại bằng dấu**: nếu văn bản gốc có dấu và dấu ấy cho ra một từ khác thì đây
/// không phải tín hiệu địa chỉ. Thiếu bước ấy thì "giấy tờ Nguyễn Văn An",
/// "bạn Trần Thị Mai Khuyên" và "cơ quan Nguyễn Văn An" đều mất tên, vì bỏ dấu
/// xong `tờ`, `bạn`, `quan` trùng `tổ`, `bản`, `quán`. Xem mục 42 của
/// `docs/verification.md`.
pub(super) fn preceded_by_address_cue(doc: &Doc<'_>, run: &[Word<'_>]) -> Option<String> {
    let start = run[0].start;
    // Đủ rộng cho `Công ty TNHH Thương mại Dịch vụ …`, có dấu là 45 byte.
    let window = start.saturating_sub(64)..start;
    // `before` là tiền tố của lát cắt này, nên hai bên bắt đầu cùng một chỗ: đó
    // là cái cho phép đổi độ dài trong `before` thành vị trí tuyệt đối bên dưới.
    let base = doc.norm.from_original(window.start);
    // `… cho đủ xa.⏎Trần Quốc Bảo`: nhãn không vượt qua chỗ hết câu hay hết đoạn.
    let gap = doc.text[..start]
        .trim_end_matches(|c: char| !c.is_alphanumeric())
        .len();
    let gap = &doc.text[gap..start];
    if gap.contains("\n\n") || gap.starts_with('.') && gap.contains('\n') {
        return None;
    }
    let before = doc
        .folded(window)
        .trim_end_matches(|c: char| !c.is_alphanumeric());
    let before = strip_org_fillers(before);
    // Chỉ xét những từ khóa có cùng byte cuối, vẫn theo thứ tự của bảng gốc.
    CUES_BY_LAST_BYTE[usize::from(*before.as_bytes().last()?)]
        .iter()
        .find(|(cue, accented)| {
            if !before.ends_with(cue.as_str()) {
                return false;
            }
            let head = &before[..before.len() - cue.len()];
            if head
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric())
            {
                return false;
            }
            // `bỏ xa Lê Diệu Cúc`: không phải xã.
            if cue == "xa" && head.trim_end().ends_with("bo") {
                return false;
            }
            // `Người lập biên bản: …`, `Porter bản: …`.
            if cue == "ban"
                && gap.contains(':')
                && ["lap bien", "porter"]
                    .iter()
                    .any(|w| head.trim_end().ends_with(w))
            {
                return false;
            }
            // Dấu trong văn bản gốc nói một từ khác thì không chặn.
            let nspan = (base + head.len())..(base + before.len());
            let ospan = doc.norm.to_original(nspan);
            if let Some(original) = doc.text.get(ospan)
                && crate::normalize::accent_confidence_prepared(original, cue, accented) == 0.0
            {
                return false;
            }
            // Từ khóa nằm trong một chức danh thì không chặn: xem `ROLE_PREFIXES`.
            let head = head.trim_end_matches(|c: char| !c.is_alphanumeric());
            !ROLE_PREFIXES.iter().any(|r| {
                head.ends_with(r)
                    && head[..head.len() - r.len()]
                        .chars()
                        .next_back()
                        .is_none_or(|c| !c.is_alphanumeric())
            })
        })
        .map(|(cue, _)| cue.clone())
}

/// Các mức điểm nền, theo loại bằng chứng mạnh nhất tìm được về một dãy token.
///
/// Ý nghĩa thật của những con số này là **quan hệ với ngưỡng quyết định**
/// ([`crate::DEFAULT_THRESHOLD`] = 0,40), không phải giá trị tuyệt đối:
///
/// - Trên ngưỡng: bằng chứng tự nó đã đủ gọi là tên người.
/// - Dưới ngưỡng: chỉ thành tên khi có thêm từ khóa ngữ cảnh ("em tên …") hoặc
///   một khoản cộng ở [`Evidence::bonus`]. Đây là chỗ cố ý: "Bình Minh",
///   "An Phú", "Long Thành" là cách đặt tên doanh nghiệp và đơn vị hành chính
///   y như cách đặt tên người, nên tự chúng không được thành người.
///
/// Quan hệ đó được một khối `const _: () = { … }` ngay dưới hai `mod` này kiểm
/// **lúc biên dịch**, nên đổi một con số sang bên kia ngưỡng thì không build nổi.
mod base {
    /// Họ dẫn đầu, và **mọi** thành tố đều có trong từ điển. Mạnh nhất.
    pub const SURNAME_AND_ALL_IN_DICT: f32 = 0.63;
    /// Dấu hiệu cấu trúc của tên dân tộc thiểu số (nháy đơn, chữ đệm giới tính).
    pub const ETHNIC_MARKER: f32 = 0.50;
    /// `Thị`/`Văn` nằm giữa dãy — dấu hiệu không phụ thuộc từ điển họ.
    pub const INTERIOR_MARKER: f32 = 0.50;
    /// Họ dẫn đầu, và từ nửa dãy trở lên có trong từ điển.
    pub const SURNAME_AND_HALF_IN_DICT: f32 = 0.45;
    /// Họ dẫn đầu, dãy từ 3 thành tố, nhưng phần còn lại lạ.
    pub const SURNAME_LONG_RUN: f32 = 0.35;
    /// Mọi thành tố trong từ điển nhưng **không** có họ dẫn đầu. Dưới ngưỡng.
    pub const ALL_IN_DICT_NO_SURNAME: f32 = 0.22;
}

/// Các khoản cộng thêm.
///
/// Chúng **có thể** đưa một dãy qua ngưỡng, và đó là cố ý: `SURNAME_LONG_RUN`
/// (0,35) cộng `REST_ARE_VIET_SYLLABLES` (0,10) thành 0,45, chính là đường cứu
/// những cái tên mà từ điển chưa có ("Kim Sô Phách", "Thào Mý Dua").
///
/// Cái **không** được phép là `ALL_IN_DICT_NO_SURNAME` qua ngưỡng nhờ các khoản
/// cộng: 0,22 cộng cả ba khoản vẫn là 0,39, sát dưới 0,40. Đó là thứ duy nhất
/// chặn "Bình Minh" hay "Long Thành" thành tên người khi không có ngữ cảnh, và
/// khối `const` ngay dưới giữ nó.
mod bonus {
    /// Thành tố ngoài từ điển nhưng đúng dạng âm tiết tiếng Việt.
    ///
    /// Từ điển tên là **tập mở**, nên vắng mặt không phải bằng chứng phủ định.
    /// Ca làm lộ ra: "Người nhận: Trần Tài" trượt ngưỡng vì `Tài` không có
    /// trong `given_names.txt`, mà bộ đo không thấy được — bộ sinh bốc tên từ
    /// chính từ điển ấy. Xem `docs/evaluation.md`.
    pub const REST_ARE_VIET_SYLLABLES: f32 = 0.10;
    /// Thành tố cuối là một tên gọi đã biết.
    pub const LAST_IS_GIVEN_NAME: f32 = 0.04;
    /// Viết hoa toàn bộ — dạng hay gặp trong biểu mẫu.
    pub const ALL_CAPS: f32 = 0.03;
}

// Các bất biến của bảng điểm, kiểm NGAY LÚC BIÊN DỊCH.
//
// Đặt ở đây, cạnh chính các hằng số, chứ không nằm trong `mod tests`: như vậy
// một bản vi phạm thậm chí không build được, và người sửa con số thấy ràng buộc
// ngay dưới mắt thay vì phải đi tìm test.
const _: () = {
    let t = crate::DEFAULT_THRESHOLD;

    // Bằng chứng tự nó đã đủ gọi là tên người.
    assert!(base::SURNAME_AND_ALL_IN_DICT >= t);
    assert!(base::ETHNIC_MARKER >= t);
    assert!(base::INTERIOR_MARKER >= t);
    assert!(base::SURNAME_AND_HALF_IN_DICT >= t);

    // Bằng chứng cần thêm thứ khác mới thành tên.
    assert!(base::SURNAME_LONG_RUN < t);
    assert!(base::ALL_IN_DICT_NO_SURNAME < t);

    // Dãy KHÔNG có họ dẫn đầu không được tự thành tên người, dù cộng hết khoản:
    // "Bình Minh", "An Phú", "Long Thành" là cách đặt tên doanh nghiệp và đơn vị
    // hành chính. Đây là ràng buộc chặt nhất của bảng — 0,39 so với 0,40.
    assert!(
        base::ALL_IN_DICT_NO_SURNAME
            + bonus::REST_ARE_VIET_SYLLABLES
            + bonus::LAST_IS_GIVEN_NAME
            + bonus::ALL_CAPS
            < t
    );

    // Nhưng đường cứu tên mà từ điển chưa có thì phải vượt được ngưỡng.
    assert!(base::SURNAME_LONG_RUN + bonus::REST_ARE_VIET_SYLLABLES >= t);
};

/// Bằng chứng thu được về một dãy token, **trước** khi quy ra điểm.
///
/// Tách khỏi việc tính điểm để mỗi bên đọc được một mình: ở đây chỉ có "thấy
/// gì", còn "thấy thế thì đáng mấy điểm" nằm ở [`Evidence::base`] và
/// [`Evidence::bonus`]. Trước kia hai việc này nằm chung một chuỗi `if` dài,
/// nên không nói được vì sao một mức là 0,45 mà không phải 0,44.
struct Evidence<'a> {
    len: usize,
    /// Dãy mở đầu bằng một họ (có xét dấu, kể cả họ hai âm tiết).
    surname_lead: bool,
    /// Số thành tố có trong từ điển.
    in_dict: usize,
    /// Tỉ lệ thành tố có trong từ điển.
    dict_frac: f32,
    /// Vì sao đây là dấu hiệu tên dân tộc thiểu số, nếu có.
    ethnic: Option<&'static str>,
    /// Thành tố `Thị`/`Văn` nằm giữa dãy, nếu có.
    interior_marker: Option<&'a str>,
    /// Mọi thành tố ngoài từ điển đều đúng dạng âm tiết tiếng Việt.
    rest_are_viet_syllables: bool,
    last_is_given: bool,
    all_caps: bool,
}

impl<'a> Evidence<'a> {
    fn gather(run: &'a [Word<'a>]) -> Self {
        let len = run.len();
        let in_dict = (0..len).filter(|&i| is_name_component(run, i)).count();
        let last = &run[len - 1];
        Self {
            len,
            surname_lead: leads_with_surname(run),
            in_dict,
            dict_frac: in_dict as f32 / len as f32,
            ethnic: ethnic_marker(run),
            interior_marker: (len >= 3)
                .then(|| {
                    run[1..len - 1]
                        .iter()
                        .find(|w| NAME_MIDDLE_MARKERS.contains(&w.folded))
                        .map(|w| w.raw)
                })
                .flatten(),
            rest_are_viet_syllables: in_dict < len
                && (0..len)
                    .filter(|&i| !is_name_component(run, i))
                    .all(|i| is_viet_syllable(run[i].folded)),
            last_is_given: crate::data::is_given_name(last.folded)
                && last.name_confidence() >= MIN_DICT_CONFIDENCE,
            all_caps: run.iter().all(|w| w.all_caps),
        }
    }

    /// Điểm nền và lý do, theo bằng chứng **mạnh nhất**. `None` = không phải tên.
    ///
    /// Thứ tự các nhánh là thứ tự mạnh dần từ dưới lên: nhánh đầu tiên khớp sẽ
    /// thắng, nên đừng đổi thứ tự mà không xem lại `base`.
    fn base(&self, run: &[Word<'_>]) -> Option<(f32, String)> {
        if self.surname_lead && self.dict_frac >= 1.0 {
            return Some((
                base::SURNAME_AND_ALL_IN_DICT,
                "mọi thành tố đều có trong từ điển họ/tên".into(),
            ));
        }
        if let Some(why) = self.ethnic {
            return Some((
                base::ETHNIC_MARKER,
                format!("dấu hiệu tên dân tộc thiểu số: {why}"),
            ));
        }
        if let Some(marker) = self.interior_marker {
            return Some((
                base::INTERIOR_MARKER,
                format!("tên đệm `{marker}` nằm giữa dãy"),
            ));
        }
        if self.surname_lead && self.dict_frac < 1.0 && self.reads_as_foreign(run) {
            return None;
        }
        if self.surname_lead && self.dict_frac >= 0.5 {
            return Some((
                base::SURNAME_AND_HALF_IN_DICT,
                format!(
                    "họ `{}` có trong từ điển, {}/{} thành tố khớp",
                    run[0].raw, self.in_dict, self.len
                ),
            ));
        }
        if self.surname_lead && self.len >= 3 {
            return Some((
                base::SURNAME_LONG_RUN,
                format!("họ `{}` có trong từ điển", run[0].raw),
            ));
        }
        if self.dict_frac >= 1.0 {
            return Some((
                base::ALL_IN_DICT_NO_SURNAME,
                "mọi thành tố có trong từ điển, nhưng không có họ dẫn đầu".into(),
            ));
        }
        None
    }

    /// `La Défense`, `Le Tour`, `Thai Airways`, `Kim Clijsters`, `Hồ Belton`: chữ đầu
    /// tình cờ là một họ, các chữ sau không phải âm tiết tiếng Việt.
    fn reads_as_foreign(&self, run: &[Word<'_>]) -> bool {
        !self.rest_are_viet_syllables
            && (run[0].raw.is_ascii()
                && matches!(run[0].folded, "la" | "le" | "to" | "thai" | "kim")
                || run[0].folded == "ho")
    }

    /// Tổng các khoản cộng, kèm lý do cho những khoản đáng giải trình.
    fn bonus(&self, notes: &mut Vec<String>) -> f32 {
        let mut add = 0.0;
        if self.rest_are_viet_syllables {
            add += bonus::REST_ARE_VIET_SYLLABLES;
            notes.push("thành tố ngoài từ điển vẫn đúng dạng âm tiết tiếng Việt".into());
        }
        if self.last_is_given {
            add += bonus::LAST_IS_GIVEN_NAME;
        }
        if self.all_caps {
            add += bonus::ALL_CAPS;
            notes.push("viết hoa toàn bộ, dạng hay gặp trong biểu mẫu".into());
        }
        add
    }
}

/// Nước, vùng đất và chức danh mở đầu bằng một họ. So **trọn** cụm, nên
/// `Nguyễn Việt Nam` không bị ảnh hưởng.
static NOT_PEOPLE: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "hoa kỳ",
        "việt nam",
        "vi bằng",
        "lý lịch",
        "đào nha",
        "trung quốc",
        "hàn quốc",
        "châu âu",
        "châu phi",
        "châu mỹ",
        "thái bình dương",
        "đại tây dương",
        "châu á",
        "châu úc",
        "châu đại dương",
        "châu nam cực",
        "châu mỹ la",
        "nhân viên",
        "dinh độc lập",
        "hoàng đế",
        "hoa kiều",
        "hoàng anh gia lai",
        "lưu ý",
        "hồ sơ số",
    ])
});

/// Từ ghép mở đầu bằng `Ma`, `Chu`, hai họ cũng là `mã` và `chủ` gõ không dấu.
/// Ba âm tiết thì chắc chắn, hai âm tiết còn có thể là tên (`Chu Kỳ Anh`) nên chỉ
/// loại khi không có nhãn chỉ người đứng cạnh.
static SURELY_COMPOUNDS: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "đào tạo",
        "tôn giáo",
        "mã đơn hàng",
        "mã khách hàng",
        "mã nhân viên",
        "mã số thuế",
        "mã vận đơn",
        "mã sản phẩm",
        "mã giao dịch",
        "mã hóa đơn",
        "mã giảm giá",
        "mã xác nhận",
        "mã hợp đồng",
        "mã hồ sơ",
        "mã sinh viên",
        "mã học sinh",
        "mã bệnh nhân",
        "chủ tài khoản",
        "chủ đầu tư",
        "chủ hộ kinh",
    ])
});
/// Từ ghép thường gặp trên biểu mẫu mà chữ đầu trùng một cái họ: `LÝ DO`, `NGUYÊN NHÂN`.
/// Viết hoa ở tiêu đề thì chúng có đúng hình dạng một cái tên.
const COMMON_WORDS: &[&str] = &[
    "lý do",
    "lý lịch",
    "từ thiện",
    "triệu đồng",
    "tra bằng",
    "tra cứu",
    "triệu chứng",
    "triệu tập",
    "kim ngạch",
    "kim loại",
    "cư trú",
    "lương hưu",
    "lương tháng",
    "lương thực",
    "lương thưởng",
    "hoa hồng",
    "hoa màu",
    "cảnh giác",
    "thái độ",
    "cao huyết",
    "cao độ",
    "vi phạm",
    "vi khuẩn",
    "vi sinh",
    "thạch cao",
    "tạ ơn",
    "mai táng",
    "tiêu chuẩn",
    "tiêu đề",
    "tiêu hao",
    "tăng ca",
    "tăng giảm",
    "giáp hạt",
    "trang bị",
    "trang thiết",
    "kiều hối",
    "hà hơi",
    "khổng lồ",
    "quang cảnh",
    "quang điện",
    "đinh vít",
    "đào thải",
    "đoàn kết",
    "đoàn phí",
    "đoàn khách",
    "đoàn kiểm",
    "đoàn thanh tra",
    "đoàn thể",
    "vũ khí",
    "phan rã",
    "trương mục",
    "trần nhà",
    "bùi nhùi",
    "hồ bơi",
    "ngô khoai",
    "dương tính",
    "dương lịch",
    "dương vật",
    "lê lết",
    "lưu trữ",
    "lưu kho",
    "lưu lượng",
    "lưu trú",
    "thân nhiệt",
    "thân nhân",
    "sơn nước",
    "sơn lót",
    "sử dụng",
    "giang hồ",
    "danh mục",
    "danh hiệu",
    "danh thiếp",
    "bạch cầu",
    "bạch kim",
    "bành trướng",
    "tra tai nạn",
    "nghiêm cấm",
    "nghiêm trọng",
    "ninh kết",
    "nông sản",
    "nông nghiệp",
    "ông bà",
    "phi công",
    "phi vụ",
    "phùng mang",
    "tô màu",
    "tống đạt",
    "tống tiền",
    "từ khóa",
    "từ khoá",
    "từ vựng",
    "viên nén",
    "viên chức",
    "vương miện",
    "xa lộ",
    "lâm sàng",
    "lâm nghiệp",
    "nguyên liệu",
    "nguyên nhân",
    "nguyên giá",
    "nguyên tắc",
    "nguyên văn",
    "nguyên trạng",
    "ý kiến",
    "lý vụ án",
    "lực trong",
    "đồng vô",
    "đồng vào",
    "đồng ngày",
    "mac wifi",
    "lương cơ bản",
    "phạm vi áp",
    "phạm vi từ",
    "phạm vi sử",
    "phạm vi công",
    "phạm vi hoạt",
    "phạm vi bảo",
    "đoàn viên thanh",
    "đoàn viên công",
    "đoàn viên đoàn",
    "vũ trang nhân",
    "làm văn phòng",
    "tra soát",
    "tra cáp",
    "danh sách chi",
    "danh sách lương",
    "danh sách nhân",
];
/// Trong số đó, những từ mà bỏ dấu đi cũng không giống tên của ai.
const COMMON_WORDS_PLAIN: &[&str] = &[
    "ly do",
    // Quốc hiệu và tiêu đề viết hoa không dấu.
    "hoa xa hoi",
    "chu nghia",
    "xa thong bao",
    "ly lich",
    "cu tru",
    "trieu chung",
    "nguyen nhan",
    "nguyen lieu",
    "nguyen tac",
    "vi pham",
    "pham vi ap",
    "pham vi su",
    "luu tru",
    "luong huu",
    "danh muc",
    "tieu chuan",
    "lam sang",
    "y kien",
    "su dung",
    "nong nghiep",
    "ly vu an",
    "mac wifi",
    "doan kiem tra",
    "doan thanh tra",
    // Nhãn của biểu mẫu gõ không dấu: `HO VA TEN`, `HO CHIEU`, `MA GD`.
    "ho va ten",
    "ho ten",
    "ho chieu",
    "ho khau",
    "ma so",
    "ma gd",
    "ma giao dich",
    "ma don",
    "ma kh",
    "ma nv",
    "ma hs",
    "ma sv",
    "ma bn",
    "chu tk",
    "chu tai khoan",
    "chu the",
    "chu ho",
    "thang nam sinh",
    "trieu tap",
    "tra soat",
    "nong dan",
    "ca nhan",
    "dai thao duong",
    "danh sach chi",
    "danh sach luong",
    "danh sach nhan",
    "tong gia tri",
    "tong so tien",
    "tra so tien",
    "lam van phong",
];

/// `run` mở đầu bằng một từ ghép thường gặp.
pub(super) fn opens_with_a_common_word(run: &[Word<'_>]) -> bool {
    /// Từng chữ bỏ dấu, và từng chữ dạng [`accented_key`]; vế sau rỗng thì phải gõ không dấu.
    type Compound = (Vec<String>, Vec<String>);
    static WORDS: LazyLock<Vec<Compound>> = LazyLock::new(|| {
        let split = |p: &str, form: fn(&str) -> String| p.split(' ').map(form).collect();
        let mut words: Vec<Compound> = COMMON_WORDS
            .iter()
            .map(|p| (split(p, crate::normalize::fold), split(p, accented_key)))
            .chain(
                COMMON_WORDS_PLAIN
                    .iter()
                    .map(|p| (split(p, str::to_string), Vec::new())),
            )
            .collect();
        words.sort();
        words
    });
    static FIRST: LazyLock<super::placed_names::WordList> = LazyLock::new(|| {
        super::placed_names::WordList::of(WORDS.iter().map(|(plain, _)| plain[0].clone()))
    });
    let [first, second, ..] = run else {
        return false;
    };
    if !FIRST.may_hold(first.folded) {
        return false;
    }
    // `Hoa Hồng Tuệ`, `NGHIÊM TRỌNG KHIÊM`: đủ họ, đệm và tên gọi thì vẫn là người.
    if let [_, middle, given] = run
        && crate::data::is_middle_name(middle.folded)
        && crate::data::is_given_name(given.folded)
    {
        return false;
    }
    let pair = (first.folded, second.folded);
    let of = |c: &Compound| (c.0[0].as_str(), c.0[1].as_str()).cmp(&pair);
    WORDS[WORDS.partition_point(|c| of(c).is_lt())..]
        .iter()
        .take_while(|c| of(c).is_eq())
        .any(|(plain, keys)| {
            if run.len() < plain.len() || plain.iter().zip(run).any(|(p, w)| w.folded != p) {
                return false;
            }
            if keys.is_empty() {
                return run[..plain.len()].iter().all(|w| w.raw.is_ascii());
            }
            keys.iter()
                .zip(run)
                .all(|(k, w)| has_accented_key(w.raw, k))
        })
}

static LIKELY_COMPOUNDS: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "tôn trọng",
        "ma trận",
        "ma túy",
        "ma sát",
        "ma thuật",
        "chu kỳ",
        "chu trình",
        "chu đáo",
        "chu vi",
        "chu toàn",
        "chu cấp",
        "chữ ký",
    ])
});

/// Chỉ dấu mới tách được khỏi tên người: `Do Thái` và `Đỗ Thái`, `lương tháng` và
/// `Lương Thắng`. Viết không dấu mà có nhãn chỉ người thì vẫn nhận.
static NAMES_WITHOUT_ACCENTS: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "do thái",
        "lương tháng",
        "triều tiên",
        "nguyên đán",
        "nguyên mông",
    ])
});

/// Các cụm từ loại trừ: dạng bỏ dấu để dò nhanh, dạng có dấu để khẳng định.
type Phrases = Vec<(String, &'static str)>;

fn phrases(list: &[&'static str]) -> Phrases {
    list.iter()
        .map(|p| (crate::normalize::fold(p), *p))
        .collect()
}

/// Các chữ đầu của `run` có viết đúng `phrase` không, dấu cũng phải khớp.
///
/// Bỏ dấu thì `Đỗ Thái` là `Do Thái`, `Lương Thắng` là `lương tháng`: so như vậy từng
/// để lộ tên người ngay sau nhãn `Khách hàng:`. Viết không dấu thì không phân biệt được,
/// nên vẫn tính là khớp.
fn spells(run: &[Word<'_>], phrase: &str) -> bool {
    let n = phrase.split(' ').count();
    let Some(head) = run.get(..n) else {
        return false;
    };
    head.iter().all(|w| w.raw.is_ascii())
        || head
            .iter()
            .zip(phrase.split(' '))
            .all(|(w, p)| spelled_as(w, p))
}

/// Tiêu đề và nhãn viết hoa: `DANH SÁCH LỚP`, `Ma OTP`, `HỒ SƠ GỒM`, `NXB VĂN HỌC`.
static HEADINGS: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "danh sách",
        "mã otp",
        "nxb",
        "hồ sơ",
        "lái xe",
        "vị trí",
        "từ chối",
        "bảo hiểm",
        "không phải",
        "không khớp",
        "đại học",
        "viện đại học",
        "vận động viên",
    ])
});

fn is_a_heading(doc: &Doc<'_>, folded: &str, run: &[Word<'_>]) -> bool {
    // `Danh` là một họ Khmer: `Danh Sách Tươi` viết hoa từng chữ là người.
    let title_case = !run[0].all_caps && run.len() >= 3 && run.iter().all(|w| w.capitalized);
    HEADINGS.iter().any(|(f, p)| {
        folded
            .strip_prefix(f.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            && spells(run, p)
            && !(title_case && f == "danh sach")
    }) || folded == "chanh van"
        // `Chánh Văn phòng`: chữ sau viết thường nên dãy đứt ở giữa chức danh.
        && doc.folded(run[1].end..super::floor_boundary(doc.text, doc.text.len().min(run[1].end + 8)))
            .starts_with(" phong")
}

/// `Chu Kỳ Anh`, `Chu Toàn Thắng`: đủ ba chữ, viết có dấu, chữ cuối là tên gọi.
fn ends_like_a_name(run: &[Word<'_>]) -> bool {
    run.len() == 3
        && run.iter().any(|w| !w.raw.is_ascii())
        && run[2].name_confidence() >= MIN_DICT_CONFIDENCE
}

fn spelled_as(w: &Word<'_>, plain: &str) -> bool {
    has_accented_key(w.raw, &accented_key(plain))
}

fn is_one_of(folded: &str, run: &[Word<'_>], list: &Phrases) -> bool {
    list.iter().any(|(f, p)| f == folded && spells(run, p))
}

/// `run` mở đầu bằng một cụm trong `list`, dừng đúng ranh giới từ.
fn opens_with_any(folded: &str, run: &[Word<'_>], list: &Phrases) -> bool {
    matches!(folded.get(..2), Some("ma" | "ch" | "da" | "to"))
        && list.iter().any(|(f, p)| {
            folded
                .strip_prefix(f.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                && spells(run, p)
        })
}

/// `Phó Chủ tịch`, `Phó Tổng Tham mưu trưởng`: chữ sau viết thường nên dãy chỉ còn
/// một mẩu chức danh, mà `Phó` cũng là một họ.
const DEPUTY_OF: &[&str] = &[
    "chủ",
    "thủ",
    "thư",
    "bí",
    "tổng",
    "trưởng",
    "giám",
    "tư",
    "chính",
    "ban",
    "viện",
    "phòng",
    "hiệu",
    "cục",
    "vụ",
    "khoa",
    "đoàn",
];

/// Khoa và trường ngành y: `Đại học Y Dược`. `Y` cũng mở đầu tên nam Ê Đê (`Y Moan`).
const MEDICAL: &[&str] = &["dược", "khoa", "tế", "hà", "tức"];

fn is_a_job_title_or_faculty(run: &[Word<'_>]) -> bool {
    // `Phó Đoan Trang` không phải `Phó Đoàn`.
    let ascii = run.iter().all(|w| w.raw.is_ascii());
    let reads = |w: &Word<'_>, list: &[&str]| {
        list.iter().any(|p| {
            if ascii {
                crate::normalize::fold(p) == w.folded
            } else {
                spelled_as(w, p)
            }
        })
    };
    match run {
        [first, second, rest @ ..] if rest.len() <= 1 => match first.folded {
            "pho" => reads(second, DEPUTY_OF),
            // `Y Khoa Niê`: chữ cuối là một họ Tây Nguyên.
            "y" => {
                reads(second, MEDICAL) && !rest.iter().any(|w| ETHNIC_SURNAMES.contains(w.folded))
            }
            _ => false,
        },
        _ => false,
    }
}

/// `sông Hoàng Hà`, `chùa Kim Sen`: ngay trước là một từ chỉ địa hình hay công trình.
///
/// Chỉ so dạng **có dấu**: gõ không dấu thì `chua`, `den`, `song` là từ thường.
/// Không có `đình`, vì `gia đình` đứng trước tên người thật; `cầu` thì chừa `yêu cầu`.
/// `Khách hàng: Đoàn Kết`, `anh Dương Tính`: có nhãn hay xưng hô đứng trước thì đó là người.
fn introduced_as_a_person(doc: &Doc<'_>, run: &[Word<'_>]) -> bool {
    if label_gap(doc, run[0].start).is_some() {
        return true;
    }
    let lo = super::floor_boundary(doc.text, run[0].start.saturating_sub(12));
    let before = crate::normalize::nfc_lower(&doc.text[lo..run[0].start]);
    !run[0].all_caps
        && before.strip_suffix(' ').is_some_and(|b| {
            ["anh", "chị", "ông", "bà", "cô", "chú", "em", "bác"]
                .iter()
                .any(|h| {
                    b.strip_suffix(h)
                        .is_some_and(|r| !r.ends_with(char::is_alphanumeric))
                })
        })
}

/// `trường THPT Nguyễn Huệ`, `TRƯỜNG THCS CHU VĂN AN`. Thiếu chữ `trường` thì không kết luận:
/// `giáo viên THCS Lê Văn Hùng` là một người.
fn names_a_school(doc: &Doc<'_>, run: &[Word<'_>]) -> bool {
    const LEVELS: &[&str] = &[
        "thpt",
        "thcs",
        "ptth",
        "ptcs",
        "th",
        "thpt chuyen",
        "tieu hoc",
        "trung hoc",
        "mam non",
        "mau giao",
        "dai hoc",
        "cao dang",
        "lien cap",
    ];
    if run[0].folded == "truong"
        && run
            .get(1)
            .is_some_and(|w| matches!(w.folded, "thpt" | "thcs" | "ptth" | "ptcs"))
    {
        return true;
    }
    let lo = super::floor_boundary(doc.text, run[0].start.saturating_sub(32));
    if !doc.folded(lo..run[0].start).contains("truong ") {
        return false;
    }
    let before = crate::normalize::nfc_lower(&doc.text[lo..run[0].start]);
    let Some(at) = before.rfind("trường ").or_else(|| before.rfind("truong ")) else {
        return false;
    };
    // `hieu truong thpt nguyen van an`.
    if before[..at].ends_with("hieu ") {
        return false;
    }
    let level = crate::normalize::fold(before[at..].trim_end());
    level
        .strip_prefix("truong ")
        .is_some_and(|level| LEVELS.contains(&level))
}

pub(super) fn preceded_by_a_landmark(doc: &Doc<'_>, run: &[Word<'_>]) -> bool {
    const LANDMARKS: &[&str] = &[
        "sông",
        "núi",
        "chùa",
        "đền",
        "đèo",
        "cảng",
        "vịnh",
        "ngã ba",
        "ngã tư",
        "Sông",
        "Núi",
        "Chùa",
        "Đền",
        "Đèo",
        "Cảng",
        "Vịnh",
        "miếu",
        "Miếu",
        "lăng",
        "Lăng",
        "nút",
        "ATM ở",
        "ATM o",
        "ATM tại",
        "ra hướng",
    ];
    let Some(before) = doc.text[..run[0].start].strip_suffix(' ') else {
        return false;
    };
    // `phải đền Nguyễn Văn An 5 triệu`: ở đây `đền` là bồi thường.
    if before.ends_with("đền")
        && run
            .get(1)
            .is_some_and(|w| NAME_MIDDLE_MARKERS.contains(&w.folded))
    {
        return false;
    }
    const NOT_A_BRIDGE: &[&str] = &[
        "yêu", "Yêu", "nhu", "Nhu", "thỉnh", "Thỉnh", "khẩn", "Khẩn", "bạch", "Bạch", "hồng",
        "Hồng", "tiểu", "Tiểu", "toàn",
    ];
    let bridge = ["cầu", "Cầu"].iter().any(|l| {
        before.strip_suffix(l).is_some_and(|h| {
            !h.ends_with(char::is_alphanumeric)
                && !NOT_A_BRIDGE.iter().any(|n| h.trim_end().ends_with(n))
        })
    });
    bridge
        || LANDMARKS.iter().any(|l| {
            before
                .strip_suffix(l)
                .is_some_and(|h| !h.ends_with(char::is_alphanumeric))
        })
}

/// Như trên, nhưng cũng đặt được cho người (`chị Hà Lan`): có nhãn thì vẫn nhận.
static PLACES_THAT_ARE_ALSO_NAMES: LazyLock<Phrases> = LazyLock::new(|| {
    phrases(&[
        "hà lan",
        "thái lan",
        "la mã",
        "ma cao",
        "cao miên",
        "cao đài",
        "sơn tây",
        "hà tây",
        "sơn động",
        "sơn đông",
    ])
});

/// `ngã tư Hùng Vương - Nguyễn Trãi`, `giao lộ Lê Văn Sỹ - Trần Huy Liệu`: hai tên đường.
///
/// So có dấu: bỏ dấu thì `ngã năm` trùng `Nga Nam`. Không nhận `đoạn` và `tuyến`, vì trong
/// câu chúng đứng trước tên người thường như đứng trước tên đường.
fn names_a_junction(doc: &Doc<'_>, span: &std::ops::Range<usize>) -> bool {
    const JUNCTIONS: &[&str] = &[
        "ngã ba",
        "ngã tư",
        "ngã năm",
        "ngã sáu",
        "ngã bảy",
        "giao lộ",
        "nút giao",
        "bùng binh",
    ];
    // Cổng rẻ: hầu hết tên người không đứng sau chữ nào trong số này.
    const LAST: &[&str] = &[
        "-", "–", "và", "ba", "tư", "năm", "sáu", "bảy", "lộ", "giao", "binh",
    ];
    let before = doc.text[..span.start].trim_end_matches(' ');
    if !LAST.iter().any(|l| before.ends_with(l)) {
        return false;
    }
    let from = super::scan::floor_boundary(doc.text, span.start.saturating_sub(64));
    let left = doc.text[from..span.start].to_lowercase();
    let left = &left[left
        .rfind(['\n', ',', '.', ':', ';', '('])
        .map_or(0, |i| i + 1)..];
    let Some(gap) = JUNCTIONS
        .iter()
        .filter_map(|c| left.rfind(c).map(|at| left[at + c.len()..].trim()))
        .min_by_key(|g| g.len())
    else {
        return false;
    };
    if gap.is_empty() {
        return true;
    }
    // Đường thứ hai. Sau nó là số điện thoại hay dấu mở ngoặc thì đó là người liên hệ.
    let after = doc.text[span.end..].trim_start_matches(' ');
    gap.strip_suffix(['-', '–'])
        .or_else(|| gap.strip_suffix(" và"))
        .is_some_and(|first| !first.trim().is_empty() && !first.contains(['-', '–']))
        && !after.starts_with(['-', '–', '(', '/', ':'])
        && !after.starts_with(|c: char| c.is_ascii_digit())
}

/// `các tuyến Hai Bà Trưng, Yên Ninh, Lê Thanh Nghị`: tên đường trong một danh sách.
///
/// Chỉ nhận dạng số nhiều. `trên tuyến Trần Văn Khoát` vẫn có thể là một người.
fn is_one_of_several_streets(doc: &Doc<'_>, start: usize) -> bool {
    let before = doc.text[..start].trim_end_matches(' ');
    if !before.ends_with([',', '-', '–']) && !before.ends_with("và") && !before.ends_with("tuyến")
    {
        return false;
    }
    let from = super::floor_boundary(doc.text, start.saturating_sub(96));
    let left = &doc.text[from..start];
    let left = &left[left.rfind(['\n', '.', ';', ':', '(']).map_or(0, |i| i + 1)..];
    ["ác tuyến ", "ác tuyến đường ", "ác tuyến phố "]
        .iter()
        .filter_map(|c| left.rfind(c).map(|at| &left[at + c.len()..]))
        .min_by_key(|list| list.len())
        .is_some_and(|list| {
            // Giữa đó chỉ có những cái tên khác.
            list.split([' ', ',', '-', '–'])
                .all(|w| w.is_empty() || w == "và" || w.starts_with(char::is_uppercase))
        })
}

/// `ra số 7 Trần Cao Vân`, `ở 15 Lý Tự Trọng`: chỗ mở đầu của số nhà.
///
/// Phải có từ chỉ nơi chốn đứng trước: `cầu thủ số 7 Nguyễn Văn Quyết` là người.
fn house_number_before(doc: &Doc<'_>, street: usize) -> Option<usize> {
    // Số nhà dài nhất bốn byte, rồi một dấu cách. Hỏi trước khi phải tìm từ.
    let near = &doc.text.as_bytes()[street.saturating_sub(5)..street];
    if near.last() != Some(&b' ') || !near.iter().any(u8::is_ascii_digit) {
        return None;
    }
    let end = doc.words.partition_point(|w| w.end <= street);
    let mut at = end.checked_sub(1)?;
    let number = &doc.words[at];
    let house = |w: &Word<'_>| w.raw.as_bytes()[0].is_ascii_digit() && w.raw.len() <= 4;
    let year =
        number.raw.len() == 4 && (number.raw.starts_with("19") || number.raw.starts_with("20"));
    if !house(number) || year || &doc.text[number.end..street] != " " {
        return None;
    }
    while at > 0
        && house(&doc.words[at - 1])
        && &doc.text[doc.words[at - 1].end..doc.words[at].start] == "/"
    {
        at -= 1;
    }
    if at > 0 && matches!(doc.words[at - 1].folded, "so" | "sn") {
        at -= 1;
    }
    let place = &doc.words[at.checked_sub(1)?];
    let start = doc.words[at].start;
    let known = matches!(
        place.folded,
        "o" | "tai" | "ra" | "den" | "toi" | "ve" | "ghe" | "tru"
    ) && matches!(
        place.raw.to_lowercase().as_str(),
        "ở" | "tại" | "ra" | "đến" | "den" | "tới" | "về" | "ghé" | "trú"
    );
    (known && &doc.text[place.end..start] == " ").then_some(start)
}

pub(super) fn score_run(doc: &Doc<'_>, run: &[Word<'_>]) -> Option<Finding> {
    let span = run[0].start..run[run.len() - 1].end;
    let raw = &doc.text[span.clone()];
    let folded = &doc.norm.text()[run[0].nstart..run[run.len() - 1].nend];

    // Cổng loại trừ. Đây là những cái "chắc chắn không", nên chặn trước khi tính
    // bằng chứng — vừa đúng vừa rẻ.
    //
    // Địa danh, không phải người.
    if ADMIN_UNITS.contains(folded)
        || is_one_of(folded, run, &NOT_PEOPLE)
        || !raw.is_ascii() && is_one_of(folded, run, &NAMES_WITHOUT_ACCENTS)
        || folded.ends_with("ghi chu")
        || is_a_job_title_or_faculty(run)
        || opens_with_any(folded, run, &SURELY_COMPOUNDS)
        || opens_with_a_common_word(run) && !introduced_as_a_person(doc, run)
        || names_a_school(doc, run)
        || is_a_heading(doc, folded, run)
    {
        return None;
    }
    // Tên đường / tên tổ chức.
    if preceded_by_address_cue(doc, run).is_some() || preceded_by_a_landmark(doc, run) {
        return None;
    }
    // `HÀ NỘI GIÚP EM`: câu nhắn viết hoa. Để nó thành tên người thì nó còn đẩy cả
    // địa chỉ đứng trước ra khỏi kết quả, vì hai span chồng nhau.
    // Chỉ khi trước nó là địa danh: `Nguyễn Văn Giúp`, `Trần Thị Nhẹ` là tên người.
    if let Some(k) = run.iter().position(|w| matches!(w.folded, "giup" | "nhe"))
        && (k < 1 || ADMIN_UNITS.contains(&doc.norm.text()[run[0].nstart..run[k - 1].nend]))
    {
        return None;
    }
    // `Đường Võ Văn Kiệt` đầu câu, và `Nhà Văn Hóa Thanh Niên`.
    if run.len() >= 3
        && (matches!(run[0].raw, "Đường" | "ĐƯỜNG") && leads_with_surname(&run[1..])
            || folded.starts_with("nha van hoa"))
    {
        return None;
    }
    // Ít nhất một token dài hơn 1 ký tự: "A B" không phải tên.
    if !run.iter().any(|w| w.folded.chars().count() > 1) {
        return None;
    }
    // Tên một thành tố chỉ được chấp nhận qua ngoại lệ nháy đơn.
    if run.len() == 1 && !has_apostrophe(&run[0]) {
        return None;
    }

    let ev = Evidence::gather(run);
    let (base, why) = ev.base(run)?;
    if names_a_junction(doc, &span) || is_one_of_several_streets(doc, span.start) {
        return None;
    }
    if let Some(start) = house_number_before(doc, span.start) {
        return Some(
            Finding::new(
                Entity::Address,
                start..span.end,
                0.50,
                &doc.text[start..span.end],
                NAME,
            )
            .note("số nhà và tên đường, sau một từ chỉ nơi chốn"),
        );
    }

    let mut notes = vec![why];
    let score = base + ev.bonus(&mut notes);

    let (boost, which) = doc
        .ctx
        .boost(Entity::Person, span.clone(), LEFT_WINDOW, RIGHT_WINDOW);
    if boost == 0.0
        && (is_one_of(folded, run, &PLACES_THAT_ARE_ALSO_NAMES)
            || is_one_of(folded, run, &NAMES_WITHOUT_ACCENTS)
            || opens_with_any(folded, run, &LIKELY_COMPOUNDS) && !ends_like_a_name(run))
    {
        return None;
    }
    if let Some(k) = which {
        notes.push(format!("từ khóa ngữ cảnh `{k}`"));
    }

    let mut f =
        Finding::new(Entity::Person, span, score + boost, raw, NAME).with_normalized(folded);
    for n in notes {
        f = f.note(n);
    }
    Some(f)
}

#[cfg(test)]
mod tests {
    use crate::Engine;
    use crate::entity::Entity;

    fn persons(text: &str) -> Vec<String> {
        Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| f.entity == Entity::Person)
            .map(|f| f.text)
            .collect()
    }

    #[test]
    fn an_all_caps_run_starts_the_name_at_the_surname() {
        // Chữ hoa toàn bộ không còn ranh giới hoa-thường để cắt dãy token, nên
        // một từ KHÔNG phải tên mà tình cờ trùng một tên gọi có thật hàn cái tên
        // vào những từ đứng trước nó. `TÀI` trong `TÀI XẾ` là tên gọi; `XẾ` thì
        // không, mà `XẾ` không được xét tới vì vòng cắt dừng ngay ở `TÀI`.
        //
        // Viết thường thì không có lỗi này: `Tài xế Đoàn Minh Khoát` vỡ dãy ở
        // `xế`, nên bản vá chỉ áp cho dãy toàn chữ hoa.
        let got = persons("XE ĐÃ VÀO CỔNG, TÀI XẾ TÊN ĐOÀN MINH KHOÁT");
        assert_eq!(got, vec!["ĐOÀN MINH KHOÁT"], "{got:?}");
        assert_eq!(persons("TÀI XẾ ĐOÀN MINH KHOÁT"), vec!["ĐOÀN MINH KHOÁT"]);
        // Một từ dẫn không phải tên thì đường cắt cũ vốn đã lo được.
        assert_eq!(persons("XẾ ĐOÀN MINH KHOÁT"), vec!["ĐOÀN MINH KHOÁT"]);
    }

    #[test]
    fn re_anchoring_demands_the_whole_span_be_in_the_dictionary() {
        // Bản đầu của phép dời trên chỉ đòi token mới mở đầu là một họ, và nó
        // dựng lên cụm này ở 0,76: `LẠI` là họ thật nên điểm bắt đầu nhảy vào
        // giữa câu. `CÁC` và `MÃ` không có trong từ điển tên, nên đòi phủ kín là
        // chặn được.
        assert!(
            persons("BẢNG TỔNG HỢP CHỈ CÒN LẠI CÁC MÃ ĐƠN, PHẦN THÔNG TIN KHÁCH ĐÃ BỊ CẮT")
                .is_empty(),
            "{:?}",
            persons("BẢNG TỔNG HỢP CHỈ CÒN LẠI CÁC MÃ ĐƠN, PHẦN THÔNG TIN KHÁCH ĐÃ BỊ CẮT")
        );
    }

    #[test]
    fn an_all_caps_name_that_already_leads_with_a_surname_is_untouched() {
        // Bản vá chỉ dời điểm bắt đầu khi dãy KHÔNG mở đầu bằng một họ. Năm cái
        // tên dưới đây đều mở đầu bằng họ, nên không cái nào được đụng tới.
        for n in [
            "TRẦN THỊ MAI KHUYÊN",
            "HỒ VĂN THUYỀN",
            "ĐOÀN MINH KHOÁT",
            "VI VAN KHOAN",
            "SÙNG THỊ MÁY",
        ] {
            assert_eq!(persons(n), vec![n.to_string()], "{n}");
        }
    }

    #[test]
    fn an_ethnic_all_caps_name_is_not_re_anchored() {
        // `GIÀNG A KHÚA`: từ điển chỉ biết `GIÀNG`, còn `A` và `KHÚA` thì không.
        // Dời điểm bắt đầu theo họ mà không chừa dấu hiệu dân tộc thì những cái
        // tên này mất span hoặc mất hẳn. Đây là lý do cổng có `ethnic_marker`.
        assert_eq!(persons("GIÀNG A KHÚA"), vec!["GIÀNG A KHÚA"]);
        assert_eq!(persons("H'HEN ÊBAN"), vec!["H'HEN ÊBAN"]);
    }

    #[test]
    fn a_mixed_case_name_is_found_when_the_run_has_an_all_caps_anchor() {
        // Dữ liệu biểu mẫu hay bị hoa-thường lẫn do một cột bị viết hoa máy
        // móc. `thị` và `nhUNG` đều không đúng dạng tên, nên dãy vỡ làm hai.
        let got = persons("Người nhận VÕ thị HỒNG nhUNG đã lấy hàng.");
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0], "VÕ thị HỒNG nhUNG", "{got:?}");
    }

    #[test]
    fn lowercase_words_do_not_join_a_merely_capitalized_run() {
        // Nới luật trên mà không đòi TOÀN HOA thì "Hoa hồng" thành tên người:
        // `Hoa` viết hoa vì đầu câu, `hồng` là tên gọi có thật.
        assert!(
            persons("Hoa hồng đẹp quá.").is_empty(),
            "{:?}",
            persons("Hoa hồng đẹp quá.")
        );
        assert!(persons("Mẹ mua hoa hồng ngoài chợ.").is_empty());
        // Và chốt xét dấu vẫn giữ: `giá` không phải `Gia`, `rẻ` không phải `Rê`.
        assert!(
            persons("BÁN NHÀ giá rẻ").is_empty(),
            "{:?}",
            persons("BÁN NHÀ giá rẻ")
        );
    }

    #[test]
    fn finds_full_names() {
        assert_eq!(persons("Anh Nguyễn Văn An đã gọi."), vec!["Nguyễn Văn An"]);
        assert_eq!(persons("Họ và tên: TRẦN THỊ BÍCH"), vec!["TRẦN THỊ BÍCH"]);
        assert_eq!(persons("Khách hàng Le Thi Thu Ha"), vec!["Le Thi Thu Ha"]);
    }

    #[test]
    fn skips_place_names_and_streets() {
        assert!(persons("Tôi sống ở Hà Nội").is_empty());
        assert!(persons("số 12 đường Lê Lợi").is_empty());
        assert!(persons("Công ty Minh Khai").is_empty());
    }

    #[test]
    fn common_prepositions_do_not_suppress_names() {
        // "cho" (giới từ) từng bị nhận là "chợ" và chặn mất tên đứng sau.
        assert_eq!(
            persons("gọi lại cho Nguyễn Văn An nhé"),
            vec!["Nguyễn Văn An"]
        );
        assert_eq!(persons("Quà của Trần Thị Mai"), vec!["Trần Thị Mai"]);
    }

    #[test]
    fn same_person_twice_is_found_twice() {
        assert_eq!(
            persons("Anh Nguyễn Văn An, gọi lại cho Nguyễn Văn An nhé").len(),
            2
        );
    }

    #[test]
    fn strips_leading_greetings_and_labels() {
        assert_eq!(persons("Chào Trương Khanh,"), vec!["Trương Khanh"]);
        assert_eq!(
            persons("Khách Thai Danh Tinh khiếu nại"),
            vec!["Thai Danh Tinh"]
        );
        assert_eq!(
            persons("Kính gửi Quý khách Hồ Khắc Khải,"),
            vec!["Hồ Khắc Khải"]
        );
    }

    #[test]
    fn skips_single_token() {
        assert!(persons("Chào An.").is_empty());
    }

    // --- Các ca lấy từ bộ dữ liệu viết tay `eval/external`, nơi PERSON chỉ đạt
    // precision 0.637. Xem `docs/verification.md` mục 13.

    #[test]
    fn interior_thi_or_van_marks_a_name_without_a_known_surname() {
        // `Thị` / `Văn` ở **giữa** là dấu hiệu tên người gần như không lẫn được
        // trong tiếng Việt. Nó cứu đúng nhóm mà từ điển họ bỏ rơi: họ của 53 dân
        // tộc thiểu số không có trong `surnames.txt`.
        assert_eq!(persons("Danh sách: Bế Văn Khánh"), vec!["Bế Văn Khánh"]);
        assert_eq!(persons("Cà Thị Mỏn đã nộp đơn"), vec!["Cà Thị Mỏn"]);
        assert_eq!(persons("Lò Văn Phánh ký nhận"), vec!["Lò Văn Phánh"]);
        assert_eq!(persons("Sùng Thị Máy nhận quà"), vec!["Sùng Thị Máy"]);
    }

    #[test]
    fn an_address_cue_inside_a_job_title_does_not_suppress() {
        // `bản`, `thôn`, `xã` là từ khóa địa chỉ, nhưng "Trưởng bản" là người.
        assert_eq!(
            persons("Trưởng bản Tòng Văn Nhứa xác nhận"),
            vec!["Tòng Văn Nhứa"]
        );
        assert_eq!(
            persons("Chủ tịch xã Nguyễn Văn An đã ký"),
            vec!["Nguyễn Văn An"]
        );
        // Vẫn phải chặn khi đúng là địa chỉ.
        assert!(persons("tại bản Nà Pán").is_empty());
        assert!(persons("số 12 đường Lê Lợi").is_empty());
    }

    #[test]
    fn a_cue_written_with_different_accents_is_a_different_word() {
        // Bỏ dấu xong `tờ` trùng `tổ`, `bạn` trùng `bản`, `tình` trùng `tỉnh`,
        // `bàn` trùng `bản`. Khớp trên bản bỏ dấu mà không xác nhận lại bằng dấu
        // thì mỗi câu dưới đây mất một cái tên thật — và không câu nào trong số
        // này là ca hiếm: "giấy tờ" là từ của chính thứ văn bản công cụ này đọc.
        assert_eq!(
            persons("Hồ sơ gồm giấy tờ Nguyễn Văn An đã nộp"),
            vec!["Nguyễn Văn An"]
        );
        assert_eq!(
            persons("Bạn Trần Thị Mai Khuyên đã đóng học phí"),
            vec!["Trần Thị Mai Khuyên"]
        );
        assert_eq!(
            persons("Bàn Sùng Thị Máy ngồi cuối lớp"),
            vec!["Sùng Thị Máy"]
        );
        assert_eq!(
            persons("Tình Hoàng Thị Lả và Điểu Văn Lôi rất tốt"),
            vec!["Hoàng Thị Lả", "Điểu Văn Lôi"]
        );

        // Và vẫn chặn khi dấu đúng là dấu của tín hiệu địa chỉ.
        //
        // "tổ 4 Hoàng Văn Thụ" KHÔNG nằm ở đây: `4` chen vào giữa nên cổng này
        // không với tới, và cái dẹp nó là bộ nhận ADDRESS cùng phép bỏ kết quả
        // nằm trong kết quả khác — một đường khác hẳn. Xem `tests/address.rs`.
        assert!(persons("bản Hoàng Thị Lả").is_empty());
        assert!(persons("Quán Phở Hoàng mở từ 6h").is_empty());
        assert!(persons("Tiệm vàng Kim Hoàn Lệ Trâm").is_empty());
    }

    #[test]
    fn an_unaccented_cue_still_suppresses() {
        // Văn bản gõ không dấu không phân biệt được `tổ` với `tờ`, nên ở đó phải
        // giữ nguyên hành vi cũ là chặn. Nửa điểm của `accent_confidence` cố ý
        // ngả về phía chặn: báo thừa một tên người thì lộ dữ liệu, còn chặn oan
        // chỉ mất một nhãn, và bản có dấu — dạng thường gặp hơn — đã đúng.
        assert!(persons("duong Nguyen Trai").is_empty());
        assert!(persons("nha sach Son Ca").is_empty());
        assert!(persons("cong ty Minh Khoi").is_empty());
    }

    #[test]
    fn ethnic_clan_surnames_are_recognised() {
        // Họ một âm tiết, từ nguồn đáng tin nhất (Gia Rai, dẫn qua tạp chí của
        // Bộ Tư pháp). Xem đầu `data/surnames_ethnic.txt`.
        assert_eq!(persons("Chị Ksor Hniu đã gọi"), vec!["Ksor Hniu"]);
        assert_eq!(persons("Ông Kpă Dơng ký nhận"), vec!["Kpă Dơng"]);
        assert_eq!(persons("Anh Nay Phôn xác nhận"), vec!["Nay Phôn"]);
        assert_eq!(persons("Bà Siu Bơng nộp đơn"), vec!["Siu Bơng"]);

        // Họ hai âm tiết: tra từng token thì không bao giờ khớp.
        assert_eq!(persons("Ông Rơ Châm Thuyn ký"), vec!["Rơ Châm Thuyn"]);
        assert_eq!(persons("Chị Rơ Lan Bĕ đã đến"), vec!["Rơ Lan Bĕ"]);
    }

    #[test]
    fn an_honorific_that_is_also_a_surname_is_not_trimmed_away() {
        // `Chau` là họ Khmer vùng Châu Đốc; bỏ dấu thì trùng `cháu`, từ gọi
        // người nhỏ tuổi. Cắt nó đi thì còn "Sóc Khon", không thành tên.
        assert_eq!(persons("Anh Chau Sóc Khon đã nộp"), vec!["Chau Sóc Khon"]);

        // Nhưng khi phần còn lại tự đứng được thì vẫn phải cắt.
        assert_eq!(persons("Cháu Nguyễn Văn An đã nộp"), vec!["Nguyễn Văn An"]);
        assert_eq!(persons("Chị H'Hen Êban đã đến"), vec!["H'Hen Êban"]);
    }

    #[test]
    fn a_business_type_cue_suppresses_a_shop_name() {
        // `Sơn` là họ Khmer thật (Sơn Ngọc Minh, Sơn Minh Thắng), nên không thể
        // bỏ khỏi từ điển; chặn đúng chỗ bằng từ khóa loại hình kinh doanh.
        assert!(persons("Nhà sách Sơn Ca mở thêm quầy").is_empty());
        assert!(persons("Quán cà phê Mai Khuê nghỉ Tết").is_empty());

        // Nhưng từ khóa đó không được chặn tên người đứng sau một cách tự nhiên.
        assert_eq!(
            persons("Nhà sách đã mời ông Nguyễn Văn An"),
            vec!["Nguyễn Văn An"]
        );
        assert_eq!(
            persons("Trung tâm do bà Trần Thị Mai phụ trách"),
            vec!["Trần Thị Mai"]
        );
    }

    #[test]
    fn common_nouns_left_out_of_the_ethnic_list_stay_out() {
        // `Vàng`, `Mùa`, `Lò`, `Mã` có trong nguồn nhưng cố ý không đưa vào, vì
        // sau khi bỏ dấu chúng trùng từ quá phổ biến. Xem cuối file dữ liệu.
        assert!(persons("Mùa Xuân năm nay đến sớm").is_empty());
        assert!(persons("Vàng Bạc Đá Quý Sài Gòn").is_empty());
    }

    #[test]
    fn ethnic_name_markers_are_recognised() {
        // Nháy đơn bên trong một thành tố viết hoa: trong văn bản tiếng Việt
        // gần như chỉ gặp ở tên người Ê Đê, Cơ Ho, Cơ Tu.
        assert_eq!(persons("Chị H'Hen Êban đã đến"), vec!["H'Hen Êban"]);
        assert_eq!(
            persons("Danh sách: Bh'riu Văn Chơơr"),
            vec!["Bh'riu Văn Chơơr"]
        );
        assert_eq!(persons("Ông K'Brồi ký nhận"), vec!["K'Brồi"]);
        assert_eq!(persons("Báo cho Rmah H'Lưn"), vec!["Rmah H'Lưn"]);

        // `Y` (nam) và `Ka` (nữ) là chữ đệm chỉ giới tính, đứng trước tên gọi.
        assert_eq!(persons("Anh Y Thim Bkrông đã nộp"), vec!["Y Thim Bkrông"]);
        assert_eq!(persons("Chị Ka Hồng xác nhận"), vec!["Ka Hồng"]);

        // `A` giữa dãy: kiểu đặt tên của người H'Mông.
        assert_eq!(persons("Ông Vàng A Dìn đã ký"), vec!["Vàng A Dìn"]);
    }

    #[test]
    fn van_leading_a_phrase_is_not_a_name() {
        // "Văn" cũng là từ thường ("văn phòng", "văn bản"), nên dấu hiệu chỉ tính
        // khi nó nằm **bên trong** dãy, không phải ở đầu.
        assert!(persons("Văn phòng Chính phủ ban hành").is_empty());
        assert!(persons("Văn bản Số 12 đã gửi").is_empty());
    }

    #[test]
    fn two_given_name_syllables_are_not_a_person() {
        // Tên người Việt gần như luôn mở đầu bằng họ. Hai âm tiết đều là tên gọi
        // nhưng không có họ dẫn đầu là dạng đặt tên của doanh nghiệp và địa danh.
        assert!(persons("Kho Bình Minh đã nhập hàng").is_empty());
        assert!(persons("kho An Phú cùng nhập ba container").is_empty());
        assert!(persons("Khu công nghiệp Long Thành").is_empty());
        assert!(persons("Nhà máy Tân Thịnh mở rộng").is_empty());
    }

    #[test]
    fn accent_mismatch_is_not_a_dictionary_hit() {
        // Từ điển có `hoa`/`thanh`, văn bản có `Hòa Thạnh` — dấu lệch, nên KHÔNG
        // phải thành tố tên. Trước đây cả hai token đều tính là khớp từ điển.
        assert!(persons("Thường trú: P. Hòa Thạnh, Q. Tân Phú").is_empty());
        // `Chư` lệch dấu với họ `Chu`; `Phòng` lệch với họ `Phong`.
        assert!(persons("Chư Sê và Chư Prông là tên huyện").is_empty());
        assert!(persons("Phòng Nhân sự đã nhận hồ sơ").is_empty());
        assert!(persons("Mã Số thuế đã được cấp").is_empty());
    }

    #[test]
    fn unaccented_text_still_matches() {
        // Lý do tồn tại của việc bỏ dấu: nội dung chuyển khoản, SMS, hệ thống cũ
        // thường không có dấu nào. Không được hy sinh nhóm này để chữa dấu lệch.
        assert_eq!(
            persons("CK CHO NGUYEN VAN AN, SDT 0912345678"),
            vec!["NGUYEN VAN AN"]
        );
        assert_eq!(persons("Nguoi nhan: Tran Thi Mai"), vec!["Tran Thi Mai"]);
        // Toàn chữ thường thì cần nhãn hoặc tên đệm: xem `lowercase_names`.
        assert_eq!(persons("nguoi nhan: tran thi mai"), vec!["tran thi mai"]);
    }

    #[test]
    fn ethnic_surnames_keep_their_own_accents() {
        // `Giàng`, `Lù`, `Hầu` trước đây chỉ "có trong từ điển" nhờ va chạm bỏ
        // dấu với `Giang`, `Lữ`, `Hậu`. File họ dân tộc ghi đúng dấu, nên khi
        // xét dấu chúng vẫn phải khớp.
        assert_eq!(persons("Ông Giàng A Sử đã ký"), vec!["Giàng A Sử"]);
        assert_eq!(persons("Anh Hầu Văn Pao xác nhận"), vec!["Hầu Văn Pao"]);
    }

    #[test]
    fn fold_collisions_are_not_dictionary_hits() {
        // Từ điển tra theo dạng đã bỏ dấu, nên `Thần` khớp mục `Thân`, `Điện`
        // khớp `Diên`, `Phòng` khớp `Phong`, `Kế` khớp `Kê`. Dấu thanh tiếng Việt
        // là âm vị: đó là những từ khác, không phải tên.
        assert!(persons("tại kho Sóng Thần").is_empty());
        assert!(persons("ĐIỆN THOẠI: 0912345678").is_empty());
        assert!(persons("Phòng Nhân sự đã nhận hồ sơ").is_empty());
        assert!(persons("Phòng Kế toán chuyển khoản").is_empty());
    }

    #[test]
    fn organisation_cue_survives_an_interposed_word() {
        // "Công ty" có trong danh sách từ khóa, nhưng phép kiểm chỉ xét từ ngay
        // sát trước dãy, nên "Cổ phần" chen vào là vô hiệu hóa được nó.
        assert!(persons("Công ty Trần Gia Phát đổi tên").is_empty());
        assert!(persons("Công ty Cổ phần Trần Gia Phát đổi tên").is_empty());
        assert!(persons("Công ty TNHH Thương mại Bình Minh").is_empty());
        assert!(persons("Công ty Thương mại và Dịch vụ Sơn Hà").is_empty());
    }

    #[test]
    fn the_filler_list_does_not_swallow_real_names() {
        // `"va"` từng được bỏ khi đứng một mình, nên "trường và X" rút về
        // "truong" — trùng từ khóa địa chỉ — và chặn mất tên thật.
        assert_eq!(
            persons("Hiệu trưởng và Nguyễn Văn An đã họp"),
            vec!["Nguyễn Văn An"]
        );
        assert_eq!(
            persons("Bệnh viện và Trần Thị Mai cùng ký"),
            vec!["Trần Thị Mai"]
        );
    }

    #[test]
    fn context_keyword_still_rescues_a_name_without_a_known_surname() {
        // Mặt khác của bản sửa: khi có từ khóa ngữ cảnh thì vẫn phải bắt được,
        // kể cả khi họ không có trong từ điển. Nếu không, bản sửa đã đổi lỗi báo
        // thừa thành lỗi bỏ sót.
        assert_eq!(persons("Em tên Bình Minh ạ"), vec!["Bình Minh"]);
    }
}
