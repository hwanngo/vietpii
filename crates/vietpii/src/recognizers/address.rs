//! Nhận diện địa chỉ ở chế độ chỉ-luật.
//!
//! Địa chỉ Việt Nam có cấu trúc rất ổn định: số nhà, tên đường, rồi các cấp đơn
//! vị hành chính, phân cách bằng dấu phẩy. Bộ này tìm **từ khóa cấu trúc**
//! ("đường", "phường", "quận", "tỉnh") và **tên đơn vị hành chính**, gom các lần
//! xuất hiện gần nhau thành một cụm, rồi nới cụm ra hai đầu để phủ hết địa chỉ.
//!
//! Danh mục đơn vị hành chính chứa cả tên trước và sau đợt sắp xếp 2025, vì dữ
//! liệu lịch sử vẫn ghi tên cũ. Thiếu một đơn vị trong danh mục không làm mất
//! kết quả: từ khóa cấu trúc đủ để bắt được cụm.

use super::Word;
use super::address_edges::{grow_left, is_an_amount, is_house_number, skip_a_name};
use super::{Doc, Recognizer};
use crate::context::{word_ends_at, word_starts_at};
use crate::entity::Entity;
use crate::finding::Finding;
use aho_corasick::{AhoCorasick, MatchKind};
use std::ops::Range;
use std::sync::LazyLock;

const NAME: &str = "address-rules";
const LEFT_WINDOW: usize = 40;
const RIGHT_WINDOW: usize = 16;
/// Khoảng cách tối đa giữa hai tín hiệu để coi là cùng một địa chỉ (byte).
///
/// Giữ hẹp có chủ ý: trong địa chỉ thật, các tín hiệu nằm sát nhau
/// ("đường Lê Lợi, phường Bến Nghé" — cách nhau 9 byte). Nới rộng ra thì một
/// họ trùng tín hiệu ("Xa Thu Hải" cho tín hiệu "xã") sẽ dính vào địa chỉ ở
/// cuối dòng và nuốt cả tên người lẫn số CMND nằm giữa.
const CLUSTER_GAP: usize = 32;
/// Nới cụm ra mỗi đầu tối đa bao nhiêu byte.
const MAX_EXTEND: usize = 96;

/// Một từ khóa cấu trúc địa chỉ.
///
/// `folded` là dạng đã bỏ dấu, dùng để so khớp (chịu được văn bản gõ không dấu).
/// `accented` là các cách viết có dấu được chấp nhận, dùng để **xác nhận lại**:
/// nếu không có bước này thì "Ngô" (họ) khớp "ngõ", "Tô" khớp "tổ", và một cái
/// tên biến thành một phần địa chỉ.
struct Cue {
    folded: &'static str,
    accented: &'static [&'static str],
    weight: f32,
    /// Từ này có chỉ một **cấp** hành chính hay đường phố không.
    ///
    /// Chỉ cấp mới được phép "bảo lãnh" cho một tên riêng đứng sau nó
    /// (`preceded_by_level_cue`): "TP Vinh" là địa danh, "Vinh" một mình là tên
    /// người. Các từ như `tổ`, `hẻm`, `tòa nhà` thì không bảo lãnh được.
    is_level: bool,
}

macro_rules! cue {
    ($f:literal, [$($a:literal),*], $w:expr) => {
        Cue { folded: $f, accented: &[$($a),*], weight: $w, is_level: false }
    };
    (level $f:literal, [$($a:literal),*], $w:expr) => {
        Cue { folded: $f, accented: &[$($a),*], weight: $w, is_level: true }
    };
}

/// Từ khóa cấu trúc địa chỉ.
const STRUCTURAL: &[Cue] = &[
    cue!(level "so nha", ["số nhà"], 0.10),
    cue!(level "duong", ["đường"], 0.08),
    cue!(level "pho", ["phố"], 0.06),
    cue!("quoc lo", ["quốc lộ"], 0.08),
    cue!(level "ngo", ["ngõ"], 0.06),
    cue!("ngach", ["ngách"], 0.06),
    cue!("hem", ["hẻm"], 0.06),
    cue!("to", ["tổ"], 0.03),
    cue!(level "khu pho", ["khu phố"], 0.06),
    cue!(level "thon", ["thôn"], 0.06),
    cue!(level "lang", ["làng"], 0.06),
    cue!("xom", ["xóm"], 0.05),
    cue!(level "ap", ["ấp"], 0.05),
    cue!("ban", ["bản"], 0.04),
    cue!("buon", ["buôn"], 0.05),
    cue!(level "phuong", ["phường"], 0.09),
    cue!(level "xa", ["xã"], 0.07),
    cue!(level "quan", ["quận"], 0.09),
    cue!(level "huyen", ["huyện"], 0.09),
    cue!(level "thi tran", ["thị trấn"], 0.08),
    cue!(level "thi xa", ["thị xã"], 0.08),
    cue!(level "thanh pho", ["thành phố"], 0.08),
    cue!(level "tp", ["tp"], 0.07),
    // Viết tắt: dạng gặp nhiều nhất trên đơn hàng và biểu mẫu ("P.12, Q.Bình
    // Thạnh"). Dấu chấm là phần của pattern, nên chúng không khớp một chữ cái
    // đứng lẻ — xem luật biên trong `find_signals`. Trọng số thấp hơn dạng đầy
    // đủ một chút vì một chữ cái mang ít thông tin hơn cả một từ.
    cue!(level "p.", ["p."], 0.07),
    cue!(level "q.", ["q."], 0.07),
    cue!(level "x.", ["x."], 0.05),
    cue!(level "h.", ["h."], 0.07),
    cue!(level "tt.", ["tt."], 0.06),
    cue!(level "kp.", ["kp."], 0.05),
    cue!(level "d.", ["đ."], 0.06),
    cue!(level "tinh", ["tỉnh"], 0.08),
    cue!("chung cu", ["chung cư"], 0.05),
    cue!(level "khu do thi", ["khu đô thị"], 0.06),
    cue!(level "kdt", ["kđt"], 0.06),
    cue!("toa nha", ["tòa nhà", "toà nhà"], 0.05),
    cue!("khu cong nghiep", ["khu công nghiệp"], 0.06),
    cue!("kcn", ["kcn"], 0.05),
];

/// Một pattern đã dựng: cách viết có dấu được chấp nhận, trọng số, và có phải
/// tên đơn vị hành chính hay không.
struct Def {
    /// Đã ở dạng `nfc_lower`, để [`crate::normalize::accent_confidence_prepared`]
    /// so thẳng mà không phải chuẩn hóa lại một lần cho mỗi lần khớp.
    accented: Vec<String>,
    weight: f32,
    is_unit: bool,
}

struct Signals {
    ac: AhoCorasick,
    defs: Vec<Def>,
}

static SIGNALS: LazyLock<Signals> = LazyLock::new(|| {
    let mut patterns: Vec<String> = Vec::new();
    let mut defs: Vec<Def> = Vec::new();

    for c in STRUCTURAL {
        patterns.push(c.folded.to_string());
        defs.push(Def {
            accented: c
                .accented
                .iter()
                .map(|a| crate::normalize::nfc_lower(a))
                .collect(),
            weight: c.weight,
            is_unit: false,
        });
    }
    for (folded, accented) in crate::data::ADMIN_UNIT_FORMS.iter() {
        patterns.push(folded.clone());
        defs.push(Def {
            accented: accented.clone(),
            weight: 0.10,
            is_unit: true,
        });
    }

    let ac = AhoCorasick::builder()
        .match_kind(MatchKind::LeftmostLongest)
        // Mặc định là NFA gọn; bảng này nhỏ nên dựng thẳng DFA. Số đo ở
        // `docs/performance.md`.
        .kind(Some(aho_corasick::AhoCorasickKind::DFA))
        .build(&patterns)
        .expect("bảng tín hiệu địa chỉ dựng được");
    Signals { ac, defs }
});

#[derive(Debug, Clone, Copy)]
struct Sig {
    start: usize,
    end: usize,
    weight: f32,
    is_unit: bool,
}

pub(crate) struct AddressRecognizer;

impl Recognizer for AddressRecognizer {
    fn name(&self) -> &'static str {
        NAME
    }

    fn entities(&self) -> &'static [Entity] {
        &[Entity::Address]
    }

    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>) {
        let first = out.len();
        for cluster in cluster(doc, &find_signals(doc)) {
            if let Some(f) = build(doc, cluster) {
                out.push(f);
            }
        }
        super::address_hamlets::add(doc, first, out);
    }
}

/// Tìm mọi tín hiệu địa chỉ, vị trí trả về theo văn bản gốc.
///
/// So khớp trên bản đã bỏ dấu, rồi xác nhận lại bằng dấu trên văn bản gốc. Tín
/// hiệu mà dấu cho ra một từ khác bị loại hẳn; tín hiệu từ văn bản gõ không dấu
/// chỉ được nửa trọng số.
fn find_signals(doc: &Doc<'_>) -> Vec<Sig> {
    let hay = doc.norm.text();
    let s = &*SIGNALS;
    let mut out: Vec<Sig> = Vec::new();

    for m in s.ac.find_iter(hay) {
        let left_ok = word_starts_at(hay, m.start());
        // Một pattern tự kết thúc bằng ký tự không phải chữ — các viết tắt
        // "p.", "q.", "đ." — đã TỰ cung cấp biên phải: trong "P.12" thì byte
        // ngay sau là `1`, nên đòi biên ở đó là loại mất chính dạng viết tắt
        // phổ biến nhất. Dấu chấm là phần của pattern, nên không có chuyện
        // khớp nhầm một chữ cái đứng lẻ.
        let self_delimited = word_starts_at(hay, m.end());
        let right_ok = self_delimited || word_ends_at(hay, m.end());
        if !left_ok || !right_ok {
            continue;
        }
        let span = doc.norm.to_original(m.start()..m.end());
        let def = &s.defs[m.pattern().as_usize()];
        // Bản `_prepared`: `def.accented` vốn đã `nfc_lower`, còn dạng bỏ dấu
        // của đoạn gốc chính là đoạn vừa khớp trên chuỗi chuẩn hóa. Bản thường
        // chuẩn hóa lại cả hai phía và cấp phát một `Vec` cho mỗi lần khớp —
        // mà trên văn xuôi thì "to", "xa", "ap" khớp ở khắp nơi.
        let conf = crate::normalize::accent_confidence_prepared(
            &doc.text[span.clone()],
            &hay[m.start()..m.end()],
            &def.accented,
        );
        if conf == 0.0 {
            continue;
        }
        // "Xa Thu Hải" cho tín hiệu "xã"; "Vinh" (tên gọi) trùng thành phố Vinh.
        // Một tín hiệu viết hoa kiểu tên người chỉ được tính khi có từ chỉ cấp
        // hành chính đứng ngay trước nó ("TP Vinh" là địa danh, "Vinh" là tên).
        let raw = &doc.text[span.clone()];
        if looks_like_a_name_token(raw) && !preceded_by_level_cue(doc, span.start) {
            continue;
        }
        if (!def.is_unit || raw == "vinh") && is_half_of_a_common_word(doc, span.start, span.end) {
            continue;
        }
        out.push(Sig {
            start: span.start,
            end: span.end,
            weight: def.weight * conf,
            is_unit: def.is_unit,
        });
    }
    glued_levels(doc, &mut out);
    out.sort_unstable_by_key(|s| (s.start, s.end));
    out
}

/// Gom tín hiệu thành cụm.
///
/// Cụm **không bao giờ vắt qua một dòng mới hay một tab**: trong biểu mẫu và
/// email, mỗi dòng là một trường riêng ("Người nhận: ...", "Địa chỉ: ..."), nên
/// một cụm vắt dòng sẽ nuốt cả tên người và số điện thoại vào span địa chỉ. Tab
/// ngăn cột trong dữ liệu dán từ bảng tính và làm đúng việc đó, nhưng nó là
/// khoảng trắng nên trước đây lọt qua: span ăn luôn chữ đầu của cột sau.
/// Đoạn văn bản là một token đơn, viết hoa chữ đầu (không phải toàn hoa), và là
/// một thành tố tên người trong từ điển.
fn looks_like_a_name_token(raw: &str) -> bool {
    if raw.contains(' ') {
        return false;
    }
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let title_case = first.is_uppercase() && chars.clone().any(char::is_lowercase);
    // Phải khớp CẢ DẤU mới coi là tên: "Quận" không phải "Quân", "Huế" không
    // phải "Huệ". Văn bản gõ không dấu cho 0.5 và không bị chặn, vì ở đó không
    // có cách nào phân biệt và bỏ sót địa chỉ tệ hơn.
    title_case && crate::data::name_token_confidence(raw) == 1.0
}

/// Ngay trước `at` có từ chỉ cấp hành chính không.
/// Các từ chỉ cấp, lấy từ chính `STRUCTURAL`.
///
/// Trước đây đây là một danh sách hardcode riêng, song song với `STRUCTURAL`.
/// Thêm một cue mà quên danh sách này thì nó âm thầm không bảo lãnh được tên
/// riêng nào — `Q.Vinh` trượt mà không có test nào đỏ. Nay chỉ còn một nguồn.
static LEVELS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    STRUCTURAL
        .iter()
        .filter(|c| c.is_level)
        .map(|c| c.folded)
        .collect()
});

fn preceded_by_level_cue(doc: &Doc<'_>, at: usize) -> bool {
    let before = doc
        .folded(at.saturating_sub(20)..at)
        .trim_end_matches(|c: char| !c.is_alphanumeric());
    LEVELS.iter().any(|lv| {
        before.ends_with(lv)
            && before[..before.len() - lv.len()]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric())
    })
}

/// Giữa hai tín hiệu có một hư từ không: `thành phố lớn là Hà Nội`.
///
/// Chỉ so dạng **có dấu, viết thường**. Địa chỉ gõ không dấu đi qua nguyên vẹn,
/// và không có hư từ nào ở đây là một phần của tên đường hay tên xã.
fn reads_as_prose(gap: &str) -> bool {
    // `dong nai. Người liên hệ: DUONG …`: hết câu, rồi một nhãn mới.
    if gap
        .split_once(". ")
        .is_some_and(|(_, rest)| rest.contains(':'))
    {
        return true;
    }
    // `Hậu Giang qua buôn Triết`, `Lâm Đồng; nơi cư trú: Tổ 16`.
    if gap.starts_with(" qua ")
        || gap
            .rsplit_once(':')
            .is_some_and(|(label, _)| label.trim_start().contains(' ') && label.contains(';'))
    {
        return true;
    }
    // `TP. Ho Chi Minh. Nay den o tro tai so nha 130`: hết câu.
    if gap.split_once(". ").is_some_and(|(_, rest)| {
        let mut words = rest.split(' ');
        words.next().is_some_and(|w| {
            w.starts_with(char::is_uppercase) && w.chars().all(char::is_alphabetic)
        }) && words
            .next()
            .is_some_and(|w| w.starts_with(char::is_lowercase))
    }) {
        return true;
    }
    // `…, TP Nghệ An, người đại diện Pho Phu Thong`: `Pho` là họ, không phải phố.
    if ["đại diện", "dai dien", "liên hệ", "lien he"]
        .iter()
        .any(|w| gap.contains(w))
    {
        return true;
    }
    // `còn 34 tỉnh, thành phố, không còn cấp huyện. Bà Rịa - Vũng Tàu`.
    if gap.contains("không còn") {
        return true;
    }
    const FUNCTION_WORDS: &[&str] = &[
        "đã", "là", "để", "với", "những", "được", "về", "trong", "tại", "như", "này", "sẽ", "có",
        "nằm", "cách", "từ", "đến", "một", "bao", "của", "trên", "gồm", "ở", "đang", "phải",
    ];
    // `hẻm 171 (trước đây là hẻm 302), khu phố 3A`: chú thích trong ngoặc.
    gap.len() > 3
        && !gap.is_ascii()
        && !gap.contains('(')
        && gap
            .split(|c: char| !c.is_alphabetic())
            .any(|w| FUNCTION_WORDS.contains(&w))
        // Thành phố Thủ Dầu Một, Từ Sơn, quận Nam Từ Liêm.
        && !["dầu một", "từ sơn", "từ liêm"].iter().any(|n| gap.contains(n))
}

fn holds_a_long_number(gap: &str) -> bool {
    gap.len() >= 9 && gap.bytes().filter(u8::is_ascii_digit).count() >= 9
}

/// `Hà Nội FC 4-0 Hải Phòng`: tỉ số giữa hai địa danh, không có dấu phẩy nào.
fn holds_a_score(gap: &str) -> bool {
    !gap.contains(',')
        && gap.split(' ').any(|w| {
            w.split_once('-').is_some_and(|(a, b)| {
                [a, b]
                    .iter()
                    .all(|n| (1..=2).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()))
            })
        })
}

fn cluster<'a>(doc: &Doc<'_>, sigs: &'a [Sig]) -> Vec<&'a [Sig]> {
    let text = doc.text;
    let mut out = Vec::new();
    let mut start = 0;
    if sigs.is_empty() {
        return out;
    }
    for i in 1..=sigs.len() {
        let split = i == sigs.len()
            || sigs[i].start.saturating_sub(sigs[i - 1].end) > CLUSTER_GAP
            || text[sigs[i - 1].end..sigs[i].start].contains(['\n', '\t', '`'])
            // `quốc lộ 1A đoạn qua Bắc Giang` là một đoạn đường, không phải nơi ở.
            || text[sigs[i - 1].end..sigs[i].start].contains("đoạn qua")
            // `duong viet - 0760865352 - xom chua`: hai trường ở hai bên một số dài.
            || holds_a_long_number(&text[sigs[i - 1].end..sigs[i].start])
            || sigs[i - 1].is_unit
                && sigs[i].is_unit
                && holds_a_score(&text[sigs[i - 1].end..sigs[i].start])
            // `cấp huyện. Bà Rịa`: hết câu. Chữ viết tắt (`TP. Huế`) thì không có dấu.
            || text[sigs[i - 1].end..].starts_with(". ")
                && !sigs[i - 1].is_unit
                && !text[sigs[i - 1].start..sigs[i - 1].end].is_ascii()
            || reads_as_prose(&text[sigs[i - 1].end..sigs[i].start]);
        if split {
            out.push(&sigs[start..i]);
            start = i;
        }
    }
    out
}

/// Token có là một từ khóa cấu trúc không, **có xét dấu**.
///
/// Bước khớp tín hiệu vẫn xét dấu từ đầu, nhưng bước nới biên thì từng chỉ so
/// dạng đã bỏ dấu, nên `trên địa bàn xã Đoàn Kết` nuốt luôn chữ `bàn` như thể nó
/// là `bản`.
fn is_structural(w: &Word<'_>) -> bool {
    STRUCTURAL.iter().any(|c| {
        c.folded == w.folded
            && (w.raw.is_ascii()
                || c.accented
                    .iter()
                    .any(|a| *a == crate::normalize::nfc_lower(w.raw)))
    })
}

/// Từ ghép thường gặp mà một nửa trùng với từ khóa cấu trúc.
///
/// Chỉ xét khi nửa kia viết thường: `xã Hội Sơn` là một xã, `xã hội` thì không.
fn is_half_of_a_common_word(doc: &Doc<'_>, start: usize, end: usize) -> bool {
    const AFTER: &[(&str, &[&str])] = &[
        ("xã", &["hội", "thuộc", "trưởng"]),
        // `Tỉnh ủy Cà Mau` là một tổ chức; `một xã thuộc tỉnh` không gọi tên xã nào.
        (
            "tỉnh",
            &["ủy", "uỷ", "trưởng", "lỵ", "đoàn", "đội", "thuộc"],
        ),
        (
            "huyện",
            &["ủy", "uỷ", "trưởng", "lỵ", "đoàn", "đội", "thuộc"],
        ),
        ("quận", &["ủy", "uỷ", "trưởng", "đoàn", "thuộc"]),
        ("tinh", &["tế", "thần", "hoa", "túy", "tuý", "khiết", "xảo"]),
        ("vinh", &["dự", "quang", "danh", "hạnh", "hoa"]),
        ("bản", &["địa", "thân", "đồ", "quyền", "sắc", "chất"]),
        (
            "quan",
            &["trọng", "hệ", "tâm", "điểm", "chức", "sát", "niệm"],
        ),
        ("tổ", &["chức", "quốc", "tiên", "hợp", "ấm"]),
        (
            "đường",
            &[
                "bộ", "sắt", "thủy", "hàng", "không", "lối", "kính", "mòn", "biên", "ống", "dây",
            ],
        ),
    ];
    const BEFORE: &[(&str, &[&str])] = &[
        (
            "bản",
            &[
                "cơ",
                "căn",
                "văn",
                "xuất",
                "phiên",
                "ấn",
                "kịch",
                "nhật",
                "tư",
                "biên",
                "trưởng",
            ],
        ),
        (
            "quan",
            &["cơ", "trực", "khách", "chủ", "liên", "tham", "hải"],
        ),
        ("vinh", &["tôn", "quang", "hiển"]),
        ("đường", &["quãng", "chặng"]),
        // `Trưởng thôn Siu Bhơk` là một người, `Hợp tác xã Tân Phú` là một tổ chức.
        ("xã", &["tác", "trưởng"]),
        ("thôn", &["trưởng"]),
        ("xóm", &["trưởng"]),
        ("ấp", &["trưởng"]),
        ("buôn", &["trưởng"]),
    ];
    // Đọc thẳng chữ kế bên thay vì tìm token: hàm này chạy cho mọi từ khóa trong
    // văn xuôi, mà `đường` với `xã` thì ở đâu cũng có.
    // `Tỉnh ủy`, `Tổ quốc` viết hoa chữ đầu; `TỈNH` toàn hoa thì để nguyên.
    let lowered;
    let mut raw = &doc.text[start..end];
    if raw.starts_with(char::is_uppercase) && raw.len() <= 9 {
        lowered = crate::normalize::nfc_lower(raw);
        raw = &lowered;
    }
    if let Some((_, next)) = AFTER.iter().find(|(k, _)| *k == raw)
        && let Some(rest) = doc.text[end..].strip_prefix(' ')
        && next.iter().any(|n| {
            rest.strip_prefix(n)
                .is_some_and(|r| !r.starts_with(char::is_alphanumeric))
        })
    {
        return true;
    }
    if let Some((_, prev)) = BEFORE.iter().find(|(k, _)| *k == raw)
        && let Some(rest) = doc.text[..start].strip_suffix(' ')
    {
        let word = rest
            .rsplit(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default();
        return prev.contains(&crate::normalize::nfc_lower(word).as_str());
    }
    false
}

/// Nới span sang phải, phủ các token còn thuộc địa chỉ.
fn extend_right(doc: &Doc<'_>, from: usize) -> usize {
    let limit = (from + MAX_EXTEND).min(doc.text.len());
    let mut last = from;
    let mut prev_end = from;
    // Token đã sắp theo `start`; nhảy thẳng tới chỗ cần, đừng quét lại từ đầu
    // cho mỗi cụm.
    let start_at = doc.words.partition_point(|w| w.start < from);
    for (at, w) in doc.words.iter().enumerate().skip(start_at) {
        if w.start >= limit || opens_another_field(doc, at) {
            break;
        }
        let gap = &doc.text[prev_end..w.start];
        if gap.contains(['\n', '\t'])
            || gap.contains(';')
            || gap.chars().filter(|c| *c == ',').count() > 1
        {
            break;
        }
        if !gap
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, ',' | '-' | '/' | '.' | ':'))
        {
            break;
        }
        // Dấu chấm kết câu (". " rồi chữ hoa) chấm dứt địa chỉ.
        if gap.contains('.') && gap.contains(' ') && w.capitalized && !w.has_digit {
            // `TP. HCM`, `TP. Sa Đéc`: dấu chấm của chữ viết tắt.
            let after_tp = at > 0 && doc.words[at - 1].folded == "tp";
            let known =
                after_tp || is_structural(w) || crate::data::admin_unit_confidence(w.raw) > 0.0;
            if !known {
                break;
            }
        }
        // Cùng một lẽ với `extend_left`, chỉ là bên này trước nay thiếu: số nhà,
        // số phường, số quận đều ngắn, nên một dãy dài hơn là số giấy tờ hoặc mã
        // đơn và nó thuộc về recognizer khác. Thiếu vế này thì
        // "Nguyễn Hoàng Nghĩa, 25/7 Tân Thịnh, P.12, Q.Bình Thạnh, TP.HCM,
        // 0987654321, 8123456789" ra MỘT span địa chỉ nuốt trọn cả số điện
        // thoại lẫn mã số thuế — hai thực thể biến mất khỏi kết quả, và cái
        // nuốt chúng thì mang nhãn sai.
        if w.has_digit && w.folded.chars().count() > 5 && !is_house_number(w) {
            break;
        }
        // `…, tỉnh Quảng Trị 540kg`, `… TU 26/09/2026`.
        let dated =
            matches!(w.raw, "TU" | "TỪ") && doc.words.get(at + 1).is_some_and(|n| n.has_digit);
        if is_an_amount(w) || dated || starts_a_sentence(doc, at) {
            break;
        }
        // `Q.10, TP.HCM, 0283 868 1122`: số viết thành nhóm ngắn vẫn là một số dài.
        if w.has_digit && opens_a_long_number(doc, w.start) {
            break;
        }
        // Chỉ sau một cấp hành chính đã gọi xong tên. `ngõ 120 Hoàng Quốc Việt` và
        // `đường Điện Biên Phủ, Nguyễn Tri Phương` thì tên ấy vẫn là tên đường.
        let boundary = w.capitalized && ends_with_a_named_level(doc, prev_end, gap);
        if trails_off(w) || boundary && opens_a_name(doc, at) {
            break;
        }
        // `…, Hà Nội - Thu hộ: 459.000đ`: sau gạch ngang là một nhãn hay một câu mới,
        // vì chữ thứ hai viết thường.
        if gap == " - "
            && w.capitalized
            && !w.has_digit
            && !is_structural(w)
            && crate::data::admin_unit_confidence(w.raw) == 0.0
            && doc.text[w.end..]
                .strip_prefix(' ')
                .and_then(|r| r.chars().next())
                .is_some_and(char::is_lowercase)
        {
            break;
        }
        // `…, Hải Phòng: Cơ sở trung tâm`: sau dấu hai chấm là chuyện khác, trừ khi
        // nó đứng sau một nhãn cấp (`Phường: 5`).
        if gap.contains(':')
            && !doc.words[..doc.words.partition_point(|x| x.end <= prev_end)]
                .last()
                .is_some_and(is_structural)
        {
            break;
        }
        let keep = w.capitalized
            || w.all_caps
            || w.folded == "hcm"
            || w.has_digit
            || is_structural(w)
            || crate::data::admin_unit_confidence(w.raw) > 0.0;
        if !keep {
            break;
        }
        last = w.end;
        prev_end = w.end;
    }
    last
}

/// Từ chỉ số nhà / lô / thửa: không đủ mạnh để làm tín hiệu riêng (chữ "số" ở
/// đâu cũng có), nhưng khi đã biết đây là địa chỉ thì chúng thuộc về span.
const LEFT_EXTRAS: &[&str] = &["so", "sn", "lo", "thua", "to", "kiot", "so nha", "canh ho"];

/// Như trên, **có xét dấu**: `trùng khơi` không phải `khối`, `Trần Thị Tố` không phải `tổ`.
fn is_left_extra(w: &Word<'_>) -> bool {
    LEFT_EXTRAS.contains(&w.folded) && w.raw.is_ascii()
        || !w.raw.is_ascii()
            && w.raw.len() <= 6
            && matches!(
                crate::normalize::nfc_lower(w.raw).as_str(),
                "số" | "lô" | "lộ" | "thửa" | "tổ" | "khối" | "tòa" | "toà" | "tầng" | "lầu"
            )
}

/// `Trần Thị Lộ, 12 Lê Lợi, phường 5`: tín hiệu đầu tiên nằm trong một họ tên đứng ngay
/// trước số nhà.
///
/// Để nó trong cụm thì địa chỉ nuốt cả tên, hoặc chồng lên tên rồi bị loại, và cả số nhà
/// lẫn tên đường lộ ra. Tên tỉnh, thành đứng một mình thì vẫn thuộc về địa chỉ.
fn opens_inside_a_name(doc: &Doc<'_>, cue: &Sig) -> bool {
    let w = doc.words;
    let part = |x: &Word<'_>| (x.capitalized || x.all_caps) && !x.has_digit;
    let joined = |i: usize| &doc.text[w[i].end..w[i + 1].start] == " ";
    let mut from = w.partition_point(|x| x.end <= cue.start);
    let mut last = from;
    if !w.get(from).is_some_and(part) {
        return false;
    }
    while from > 0 && last - from < 4 && part(&w[from - 1]) && joined(from - 1) {
        from -= 1;
    }
    while last + 1 < w.len() && last - from < 4 && part(&w[last + 1]) && joined(last) {
        last += 1;
    }
    let Some(house) = w.get(last + 1) else {
        return false;
    };
    if !(1..=3).contains(&(last - from))
        || !house.raw.starts_with(|c: char| c.is_ascii_digit())
        || &doc.text[w[last].end..house.start] != ", "
        || crate::data::surname_confidence_folded(w[from].folded, w[from].raw) == 0.0
        || crate::data::admin_unit_confidence(&doc.text[w[from].start..w[last].end]) > 0.0
    {
        return false;
    }
    // `DUONG LANG, 12 NGO 5` viết không dấu: sau con số lại là một cấp.
    !is_structural(&w[from])
        || w[from].raw.is_ascii()
            && w.get(last + 2)
                .is_some_and(|x| !x.has_digit && !is_structural(x))
}

pub(super) fn is_a_year(number: &str) -> bool {
    number.len() == 4
        && (number.starts_with("19") || number.starts_with("20"))
        && number.bytes().all(|b| b.is_ascii_digit())
}

/// `năm 1975, huyện Xuân Lộc`, `ngày 10 tháng 4, Tỉnh …`: con số đứng trước dấu phẩy
/// thuộc về ngày tháng, không phải số nhà.
fn after_a_date(doc: &Doc<'_>, start: usize, raw_start: usize) -> usize {
    let Some((number, rest)) = doc.text[start..raw_start].split_once(',') else {
        return start;
    };
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return start;
    }
    let before = doc.folded(start.saturating_sub(8)..start).trim_end();
    if is_a_year(number) || ["nam", "thang", "ngay"].iter().any(|w| before.ends_with(w)) {
        raw_start - rest.trim_start().len()
    } else {
        start
    }
}

/// `Địa chỉ: Căn hộ B12-08, chung cư Park View, 15 Phạm Hùng, …`: phần đầu không có
/// tín hiệu nào, nhưng nhãn đứng trước cả cụm. Trả về chỗ ngay sau nhãn.
fn right_after_its_label(doc: &Doc<'_>, start: usize) -> usize {
    const LABELS: &[&str] = &[
        "dia chi",
        "noi o",
        "cho o",
        "nhan hang",
        "giao hang",
        "lien he",
        "nha rieng",
    ];
    // Sau những nhãn này không bao giờ là tên người nhận.
    const PLACE_ONLY: &[&str] = &[
        "que quan",
        "nguyen quan",
        "tru quan",
        "sinh quan",
        "thuong tru",
        "tam tru",
        "noi sinh",
        "place of origin",
        "place of residence",
        "place of birth",
    ];
    const OPENERS: &[&str] = &[
        "can ho", "can so", "phong", "tang", "toa", "chung cu", "khu", "lo", "block", "kcn", "so",
    ];
    let mut from = start.saturating_sub(MAX_EXTEND);
    while !doc.text.is_char_boundary(from) {
        from += 1;
    }
    let Some(colon) = doc.text[from..start].rfind(':').map(|i| from + i) else {
        return start;
    };
    let between = doc.text[colon + 1..start].trim_start_matches([' ', '\r']);
    let between = between.strip_prefix('\n').unwrap_or(between);
    let at = start - between.trim_start().len();
    let label = doc.folded(from..colon).trim_end();
    let first = doc.folded(at..start);
    let place_only = PLACE_ONLY.iter().any(|l| label.ends_with(l));
    if at < start
        // `Căn hộ 2118, tòa R2`: chữ mở đầu đứng ngay trước chỗ địa chỉ bắt đầu.
        && (between.contains(',') || place_only || OPENERS.contains(&first.trim_end()))
        && !between.contains(['\n', ';', '|', '('])
        && !between.contains(" - ")
        && (place_only || LABELS.iter().any(|l| label.ends_with(l)))
        && (OPENERS.iter().any(|o| {
            first
                .strip_prefix(o)
                .is_some_and(|r| r.starts_with(|c: char| !c.is_alphabetic()))
        }) || place_only
            && words_in(doc, &(at..start))
                .iter()
                .all(|w| w.capitalized || w.all_caps || w.has_digit))
    {
        at
    } else {
        start
    }
}

/// `285 Cách Mạng Tháng 8, P.12`, `12 Ba Tháng Hai, Q.10`: tên đường là một ngày, nên
/// con số cuối của nó không phải số nhà. Trả về chỗ số nhà bắt đầu.
fn date_named_street(doc: &Doc<'_>, raw_start: usize) -> Option<usize> {
    let end = doc.words.partition_point(|w| w.end <= raw_start);
    let words = &doc.words[..end];
    let last = words.last()?;
    if doc.text[last.end..raw_start].trim() != "," && last.end + 1 != raw_start {
        return None;
    }
    let month = words.len().checked_sub(2)?;
    if words[month].folded != "thang" {
        return None;
    }
    let name = match last.folded {
        "8" | "tam" if month >= 2 && words[month - 1].folded == "mang" => month - 2,
        "2" | "hai" | "4" | "tu" | "9" | "chin" | "5" | "nam" => month.checked_sub(1)?,
        _ => return None,
    };
    let mut at = name.checked_sub(1)?;
    if words[at].folded == "duong" {
        at = at.checked_sub(1)?;
    }
    let house = |w: &Word<'_>| w.raw.as_bytes()[0].is_ascii_digit() && w.raw.len() <= 5;
    if !house(&words[at]) || &doc.text[words[at].end..words[at + 1].start] != " " {
        return None;
    }
    while at > 0 && house(&words[at - 1]) && &doc.text[words[at - 1].end..words[at].start] == "/" {
        at -= 1;
    }
    Some(words[at].start)
}

/// Số giấy tờ, số điện thoại, ngày tháng, IP viết thành nhóm ngắn, hay đuôi biển số.
fn ends_another_number(doc: &Doc<'_>, w: &Word<'_>) -> bool {
    // `sinh ngày 15/03/1985, …`, `sinh năm 1985. …`: dấu gạch chéo và chữ `năm` cắt dãy số.
    if w.raw.len() == 4 && (w.raw.starts_with("19") || w.raw.starts_with("20")) {
        let before = doc.folded(w.start.saturating_sub(12)..w.start);
        if before.ends_with(" nam ") || before.ends_with('/') && before.matches('/').count() == 2 {
            return true;
        }
    }
    let i = doc.runs.partition_point(|r| r.end <= w.start);
    doc.runs.get(i).is_some_and(|r| {
        r.start < w.end && (r.digits.len() >= 8 || r.raw.len() == 6 && r.raw.as_bytes()[3] == b'.')
    })
}

/// Nhãn của trường kế tiếp trên cùng một dòng: `…, TP.HCM, SĐT: 098 765 4321`.
fn opens_another_field(doc: &Doc<'_>, at: usize) -> bool {
    const LABELS: &[&str] = &[
        "sdt", "dt", "tel", "cccd", "cmnd", "ns", "dob", "stk", "mst", "bhxh", "bhyt", "gplx",
        "bks", "imei", "ip", "email", "zalo",
    ];
    let w = &doc.words[at];
    // `ĐT 741` là một con đường.
    LABELS.contains(&w.folded)
        && (w.folded != "dt" || doc.text[w.end..].trim_start().starts_with(':'))
        || super::person::is_half_a_label(doc, at)
}

/// Đoạn địa chỉ ngay trước `end` là một cấp hành chính đã có tên: `TP.HCM,`, `Q.5,`, `quận 3 `.
fn ends_with_a_named_level(doc: &Doc<'_>, end: usize, gap: &str) -> bool {
    let mut from = end.saturating_sub(48);
    while !doc.text.is_char_boundary(from) {
        from += 1;
    }
    let piece = doc.text[from..end]
        .rsplit([',', '\n'])
        .next()
        .unwrap_or_default();
    let piece = piece.trim_start();
    let numbered = piece.ends_with(|c: char| c.is_ascii_digit());
    if gap.trim().is_empty() && !numbered {
        return false;
    }
    const NAMED: &[&str] = &[
        "phuong", "xa", "quan", "huyen", "tran", "tinh", "tp", "p", "q",
    ];
    let start = end - piece.len();
    let first = doc.words.partition_point(|w| w.start < start);
    doc.words[first..]
        .iter()
        .take_while(|w| w.end < end)
        .any(|w| NAMED.contains(&w.folded) && (w.raw.len() <= 2 || is_structural(w)))
        || crate::data::admin_unit_confidence(piece) > 0.0
}

/// `…, quận 3, TP.HCM, Trần Quốc Bảo`: sau địa chỉ là họ tên đủ ba, bốn chữ.
fn opens_a_name(doc: &Doc<'_>, at: usize) -> bool {
    let run = &doc.words[at..doc.words.len().min(at + 5)];
    let n = 1 + run
        .windows(2)
        .take_while(|p| {
            &doc.text[p[0].end..p[1].start] == " "
                && (p[1].capitalized || p[1].all_caps)
                && !p[1].has_digit
        })
        .count();
    (3..=4).contains(&n)
        && crate::data::surname_confidence_folded(run[0].folded, run[0].raw) > 0.0
        && run[1..n]
            .iter()
            .all(|w| crate::data::name_token_confidence_folded(w.folded, w.raw) > 0.0)
        && crate::data::admin_unit_confidence(&doc.text[run[0].start..run[n - 1].end]) == 0.0
}

fn opens_a_long_number(doc: &Doc<'_>, at: usize) -> bool {
    let i = doc.runs.partition_point(|r| r.start < at);
    doc.runs
        .get(i)
        .is_some_and(|r| r.start == at && r.digits.len() >= 9)
}

/// `hẻm 48 Trần Kế Xương`: một tín hiệu, nhưng có cả số lẫn tên đường.
fn names_an_alley(doc: &Doc<'_>, cluster: &[Sig]) -> bool {
    let [cue] = cluster else { return false };
    if doc.folded(cue.start..cue.end) == "duong" {
        return is_a_numbered_street(doc, cue);
    }
    if !matches!(doc.folded(cue.start..cue.end), "hem" | "ngo" | "ngach") {
        return false;
    }
    let from = doc.words.partition_point(|w| w.start < cue.end);
    let mut rest = doc.words[from..].iter().take(5).peekable();
    let mut numbers = 0;
    while rest.next_if(|w| w.has_digit).is_some() {
        numbers += 1;
    }
    let mut end = None;
    let names = rest
        .take_while(|w| {
            let joined = end.is_none_or(|e| &doc.text[e..w.start] == " ");
            end = Some(w.end);
            joined && w.capitalized && !w.has_digit
        })
        .count();
    numbers > 0 && names >= 2
}

/// `118 đường Lương Thế Vinh, …`: số nhà, chữ `đường`, tên đường, rồi dấu phẩy.
fn is_a_numbered_street(doc: &Doc<'_>, cue: &Sig) -> bool {
    let at = doc.words.partition_point(|w| w.start < cue.start);
    let numbered = at > 0
        && is_house_number(&doc.words[at - 1])
        && &doc.text[doc.words[at - 1].end..cue.start] == " ";
    let name = doc.words[doc.words.len().min(at + 1)..]
        .iter()
        .take_while(|w| w.capitalized && !w.has_digit)
        .take_while({
            let mut end = cue.end;
            move |w| {
                let joined = &doc.text[end..w.start] == " ";
                end = w.end;
                joined
            }
        })
        .collect::<Vec<_>>();
    numbered
        && (2..=4).contains(&name.len())
        && doc.text[name[name.len() - 1].end..].starts_with(", ")
}

/// `Hồ Văn Thuyền144B Ngõ 32`: hai cột ghép mất dấu cách, số nhà dính vào tên.
fn glued_house_number(doc: &Doc<'_>, start: usize) -> usize {
    let i = doc.words.partition_point(|w| w.end <= start);
    let Some(prev) = i.checked_sub(1).map(|k| &doc.words[k]) else {
        return start;
    };
    let digits = prev.raw.find(|c: char| c.is_ascii_digit());
    match digits {
        Some(at)
            if at > 1
                && (1..=5).contains(&(prev.raw.len() - at))
                && prev.raw[..at].chars().all(char::is_alphabetic)
                && &doc.text[prev.end..start] == " " =>
        {
            prev.start + at
        }
        _ => start,
    }
}

/// `P5`, `Q7`, `F12`: phường, quận viết liền số. Chỉ chữ hoa.
fn glued_levels(doc: &Doc<'_>, out: &mut Vec<Sig>) {
    for run in doc.runs {
        // Đi từ các dãy số, vì chúng ít hơn hẳn các từ.
        if run.raw.len() > 2 || !matches!(run.left, Some('P' | 'Q' | 'F')) {
            continue;
        }
        let i = doc.words.partition_point(|w| w.end < run.end);
        let Some(w) = doc.words.get(i) else { break };
        if w.end != run.end || w.start + 1 != run.start {
            continue;
        }
        // Phải có số nhà ở trước (`56/12 Nguyễn Thượng Hiền P5`) hoặc nằm giữa hai dấu
        // phẩy: `Giàn P3`, `F7`, `P5 trong` là mã và tên máy.
        let numbered = doc.words[i.saturating_sub(6)..i]
            .iter()
            .any(|p| p.raw.as_bytes()[0].is_ascii_digit());
        let listed = doc.text[..w.start].ends_with(", ") && doc.text[w.end..].starts_with(',');
        if !numbered && !listed {
            continue;
        }
        // `Q1/2026`, `Q1 2026` là quý.
        if !doc.text[w.end..]
            .trim_start_matches([' ', '/', '-', '.'])
            .starts_with("20")
        {
            out.push(Sig {
                start: w.start,
                end: w.end,
                weight: 0.07,
                is_unit: false,
            });
        }
    }
}

/// Tên cơ quan mở đầu đoạn đã nới, hoặc đứng sát trước nó.
fn names_an_agency(doc: &Doc<'_>, start: usize, end: usize) -> bool {
    const AGENCIES: &[&str] = &[
        "ubnd",
        "uy ban nhan dan",
        "hdnd",
        "hoi dong nhan dan",
        "cong an",
        "toa an nhan dan",
        "vien kiem sat nhan dan",
        "bao hiem xa hoi",
        "doan dai bieu quoc hoi",
        "benh vien",
    ];
    let before = doc.folded(start.saturating_sub(48)..start).trim_end();
    let inside = doc.folded(start..end);
    AGENCIES.iter().any(|a| {
        before
            .strip_suffix(a)
            .is_some_and(|r| !r.ends_with(char::is_alphanumeric))
            || inside.strip_prefix(a).is_some_and(|r| r.starts_with(' '))
    })
}

/// Đoạn đã nới có mở đầu bằng số nhà, tên đường viết hoa, rồi dấu phẩy không.
/// `DUONG QUOC VINH`, `DAM VINH TINH`: họ tên viết hoa không dấu, tình cờ gồm một từ chỉ
/// cấp và một tên thành phố.
fn is_a_name_in_capitals(doc: &Doc<'_>, span: Range<usize>) -> bool {
    let words = words_in(doc, &span);
    let skip = words.iter().take_while(|w| !w.all_caps).count();
    let name = &words[skip..];
    (3..=4).contains(&name.len())
        && name
            .iter()
            .all(|w| w.all_caps && w.raw.is_ascii() && !w.has_digit)
        && name
            .windows(2)
            .all(|p| &doc.text[p[0].end..p[1].start] == " ")
        && crate::data::surname_confidence_folded(name[0].folded, name[0].raw) > 0.0
}

fn opens_with_a_street(doc: &Doc<'_>, start: usize, raw_start: usize) -> Option<usize> {
    let head = doc.text[start..raw_start].trim_end();
    let street = head.strip_suffix(',')?;
    // `tháp V3, 25 Nguyễn Hữu Thọ, quận 7`: số căn, số tháp đứng trước số nhà.
    let street = street.rsplit(", ").next().unwrap_or(street);
    // `số 301 Trương Vương, Bắc Kạn`.
    let street = ["số ", "Số ", "SỐ ", "so ", "So "]
        .iter()
        .find_map(|label| street.strip_prefix(label))
        .unwrap_or(street);
    let (number, name) = street.split_once(' ')?;
    (number.len() <= 8
        && !is_a_year(number)
        && number.starts_with(|c: char| c.is_ascii_digit())
        && !name.contains([',', '.', ':'])
        && (2..=4).contains(&name.split(' ').count())
        && name.chars().all(|c| c.is_alphabetic() || c == ' '))
    .then_some(start)
}

/// Chữ đứng ngay **trước** địa chỉ trong câu nhắn: `SHIP VỀ ẤP 3`, `Tại Bạc Liêu`.
///
/// Chỉ cần cho chữ hoa; gặp chữ thường thì bước nới đã tự dừng. Viết hoa chữ đầu
/// thì chỉ xét các giới từ, vì `Giao`, `Em` còn là một phần của tên riêng.
fn leads_in(w: &Word<'_>) -> bool {
    if w.raw.is_ascii() {
        return w.all_caps && matches!(w.folded, "ship" | "ve" | "tai" | "em" | "gui");
    }
    (w.all_caps || w.capitalized)
        && w.raw.len() <= 6
        && matches!(
            crate::normalize::nfc_lower(w.raw).as_str(),
            "ở" | "về" | "tới" | "đến" | "tại" | "gửi"
        )
}

/// Chữ đứng ngay **sau** địa chỉ trong câu nhắn viết hoa: `QUẬN 1 NHÉ`.
///
/// Không có `nha`: `NHA TRANG`.
fn trails_off(w: &Word<'_>) -> bool {
    (w.all_caps || w.folded.len() == 1 && w.capitalized)
        && if w.raw.is_ascii() {
            matches!(w.folded, "nhe" | "giup" | "em")
        } else {
            w.raw.len() <= 6
                && matches!(
                    crate::normalize::nfc_lower(w.raw).as_str(),
                    "nhé" | "ạ" | "giúp" | "với"
                )
        }
}

/// `…, Tỉnh Bắc Ninh Chị rảnh …`, `…, Nghệ An Sổ hồng riêng`, `… thanh hóa 2 bình nước`:
/// tên tỉnh đã trọn, rồi một câu khác, vì chữ thứ hai viết thường.
fn starts_a_sentence(doc: &Doc<'_>, at: usize) -> bool {
    let w = &doc.words[at];
    at >= 2
        && !is_structural(w)
        && doc.text[doc.words[at - 1].end..w.start] == *" "
        && crate::data::admin_unit_confidence(
            &doc.text[doc.words[at - 2].start..doc.words[at - 1].end],
        ) > 0.0
        && doc.text[w.end..]
            .strip_prefix(' ')
            .is_some_and(|r| r.starts_with(char::is_lowercase))
}

/// `12 lê lợi, quận 1`: số nhà rồi tên đường **viết thường**, ngay trước dấu phẩy.
///
/// Bước nới thường dừng ở chữ thường, nên từng che `quận 1` mà để lộ số nhà và tên
/// đường, tức đúng phần định danh nhất. Trả về chỗ bắt đầu của số nhà.
fn lowercase_street(doc: &Doc<'_>, first: usize) -> Option<usize> {
    /// Đứng ngay sau con số thì con số là số lượng, không phải số nhà. So **có
    /// dấu**: `12 tô phở` là món ăn, `12 tô hiến thành` thì không phân biệt được,
    /// nên những từ trùng tên đường không có ở đây.
    const COUNTED: &[&str] = &[
        "cái",
        "kg",
        "phần",
        "ngày",
        "giờ",
        "người",
        "tháng",
        "năm",
        "triệu",
        "hộp",
        "thùng",
        "đơn",
        "con",
        "chiếc",
        "ly",
        "suất",
        "tuổi",
        "phút",
        "km",
        "túi",
        "nghìn",
        "tỷ",
        "tỉ",
        "lần",
        "tổng",
        "khoa",
        "huyện",
        "xã",
        "tỉnh",
        "phường",
        "học",
        "xe",
        "bộ",
        "quyển",
        "cuốn",
        // Gõ không dấu: chỉ những chữ không mở đầu tên đường nào.
        "cai",
        "ngay",
        "gio",
        "nguoi",
        "thang",
        "trieu",
        "hop",
        "thung",
        "chiec",
        "suat",
        "tuoi",
        "phut",
        "nghin",
        "huyen",
        "xa",
        "tinh",
        "phuong",
    ];
    let before = doc.text[..first].trim_end_matches(' ');
    let before = before.strip_suffix(',')?;
    let end_at = doc.words.partition_point(|w| w.end <= before.len());
    let mut next = before.len();
    for (names, i) in (0..end_at).rev().enumerate() {
        let w = &doc.words[i];
        let gap = &doc.text[w.end..next];
        if !(gap.is_empty() && names == 0 || gap == " " || w.has_digit && gap == "/") {
            return None;
        }
        if w.has_digit {
            let first_name = doc.words.get(i + 1)?;
            let mut start = w.start;
            // `45/3/12`, `45/2a`: số nhà vỡ thành nhiều token.
            for p in doc.words[..i].iter().rev().take(3) {
                if !p.has_digit || &doc.text[p.end..start] != "/" {
                    break;
                }
                start = p.start;
            }
            let number = &doc.text[start..w.end];
            // Một âm tiết thì thường là số đếm: `49 động, 15 huyện`.
            if names < 2
                || number.len() > 12
                || is_a_year(number)
                || !number.starts_with(|c: char| c.is_ascii_digit())
                || COUNTED.contains(&first_name.raw)
                    // `91 trieu thin` là phố Triệu Thìn, `91 trieu dong` là tiền.
                    && !(first_name.raw == "trieu"
                        && matches!(
                            doc.words.get(i + 2).map(|w| w.folded),
                            Some("thin" | "viet" | "quang")
                        ))
            {
                return None;
            }
            // `so 83 chu thach`: từ chỉ số nhà cũng thuộc về địa chỉ.
            let label = doc.words.partition_point(|w| w.end <= start);
            return Some(match label.checked_sub(1).map(|j| &doc.words[j]) {
                Some(l) if is_left_extra(l) && &doc.text[l.end..start] == " " => l.start,
                _ => start,
            });
        }
        if names >= 4 && w.folded != "duong" || !crate::data::is_viet_syllable(w.folded) {
            return None;
        }
        next = w.start;
    }
    None
}

/// Nới span sang trái, phủ số nhà và tên riêng đứng trước.
fn extend_left(doc: &Doc<'_>, from: usize) -> usize {
    let limit = from.saturating_sub(MAX_EXTEND);
    let mut first = from;
    let mut next_start = from;
    // Đã vượt qua số nhà rồi hay chưa.
    //
    // Trong địa chỉ Việt Nam số nhà đứng ĐẦU, nên khi đã nuốt được một con số
    // thì bên trái nó chỉ còn có thể là từ chỉ loại (`Số`, `Lô`, `Tổ`), một từ
    // khóa cấu trúc (`Ngõ`, `Đường`) hoặc ký hiệu lô — không phải một cái tên.
    //
    // `keep` ở dưới lấy mọi token viết hoa, và đó là cố ý: `Tân Thịnh` trong
    // "25/7 Tân Thịnh" là tên khu phố, phải thuộc span. Nhưng một tên người
    // viết hoa y như vậy, nên không có mốc này thì
    // "Nguyễn Hoàng Nghĩa, 25/7 Tân Thịnh, P.12, …" ra một span địa chỉ mở đầu
    // bằng họ tên, và cái tên biến mất khỏi kết quả — cùng với số điện thoại và
    // mã số thuế ở cuối, vì một span nuốt hết thì ba nhãn chỉ còn một.
    let mut past_house_number = false;
    // Token không chồng lấn nhau nên `end` cũng tăng dần: tìm nhị phân được.
    let end_at = doc.words.partition_point(|w| w.end <= from);
    for w in doc.words[..end_at].iter().rev() {
        if w.end < limit {
            break;
        }
        let gap = &doc.text[w.end..next_start];
        // Dấu hai chấm là ranh giới nhãn: "Địa chỉ: 12 Lê Lợi" -> không lấy nhãn.
        if gap.contains('\n') || gap.contains(':') || gap.contains(';') {
            break;
        }
        // Gạch ngang có khoảng trắng hai bên là dấu phân tách trường trong biểu
        // mẫu một dòng ("Họ tên: X - CMND 123 - thường trú Y"), không phải phần
        // của địa chỉ. Gạch trong "38/12-A" thì không có khoảng trắng.
        if gap.contains(" - ") || gap.trim() == "-" && gap.len() > 1 {
            break;
        }
        if !gap
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, ',' | '-' | '/' | '.'))
        {
            break;
        }
        // Số nhà có 1-4 chữ số. Một dãy dài hơn là số giấy tờ hoặc mã đơn, và
        // nó thuộc về recognizer khác.
        if w.has_digit && w.folded.chars().count() > 5 && !is_house_number(w) {
            break;
        }
        // `+84 912 345 678, 12 Lê Lợi`, `15/03/1985, 12 Lê Lợi`: con số của trường trước.
        // Nuốt một phần của nó thì hai span chồng nhau, và cả địa chỉ bị loại.
        let two_numbers = gap.trim().is_empty()
            && !gap.is_empty()
            && doc.text[next_start..].starts_with(|c: char| c.is_ascii_digit());
        if w.has_digit && (two_numbers || ends_another_number(doc, w)) {
            break;
        }
        let structural = is_structural(w);
        // Một dãy số nhà có thể vỡ thành nhiều token ("25/7"), nên `has_digit`
        // cũng đi qua được mốc — nếu không thì "25" bị bỏ lại ngoài span.
        //
        // Một chữ cái đứng riêng cũng đi qua: nó là ký hiệu lô hoặc block
        // ("lô C-07", "block B-12"), mà tokenizer tách khỏi con số vì dấu gạch.
        // Không ai mang tên một ký tự, nên vế này không mở đường cho tên người.
        // `Lã Minh Ý, 12 Lê Lợi`: `Ý` thì là tên.
        let lot_letter = w.folded.chars().count() == 1
            && (w.capitalized || w.all_caps)
            && (w.raw.is_ascii() || w.raw == "Đ");
        if past_house_number && !(w.has_digit || structural || lot_letter || is_left_extra(w)) {
            break;
        }
        // `Trần Thị Lộ, 12 Lê Lợi`: một nhãn cấp rồi dấu phẩy thì không gọi tên cấp nào.
        if past_house_number
            && (structural || is_left_extra(w))
            && !w.has_digit
            && gap.contains(',')
        {
            break;
        }
        // `Dạ Tổ 16, …`: lời đáp, không phải `Dạ Trạch`.
        let answer = matches!(w.raw, "Dạ" | "dạ" | "Vâng")
            && (doc.text[next_start..].starts_with(|c: char| c.is_ascii_digit())
                || first_word_is_structural(doc, next_start));
        if leads_in(w) || answer {
            break;
        }
        let keep = w.has_digit || w.capitalized || w.all_caps || structural || is_left_extra(w);
        if !keep {
            break;
        }
        past_house_number |= w.has_digit;
        first = w.start;
        next_start = w.start;
    }
    first
}

fn first_word_is_structural(doc: &Doc<'_>, at: usize) -> bool {
    let i = doc.words.partition_point(|w| w.start < at);
    doc.words
        .get(i)
        .is_some_and(|w| w.start == at && (is_structural(w) || is_left_extra(w)))
}

/// Các token nằm trọn trong `span`.
///
/// Token không chồng nhau và đã sắp theo vị trí, nên cả hai đầu tìm được bằng
/// `partition_point`: O(log n) thay vì O(n).
///
/// Dùng helper này thay vì `doc.words.iter().filter(...)` là chuyện bắt buộc,
/// không phải tối ưu cho đẹp. Ba hàm dưới đây mỗi hàm chạy **một lần cho mỗi
/// cụm**; quét cả `doc.words` trong đó làm chi phí thành **bậc hai theo độ dài
/// tài liệu**. Bộ đo chất lượng không thấy vì nó đưa vào nhiều mẫu nhỏ — lỗi chỉ
/// hiện khi một tài liệu lớn đi qua `analyze` một lần, và nó đã hiện: 2 MB tụt
/// xuống 0,35 MB/s. Xem `docs/performance.md` và test `scaling.rs`.
fn words_in<'a>(doc: &Doc<'a>, span: &Range<usize>) -> &'a [Word<'a>] {
    let from = doc.words.partition_point(|w| w.start < span.start);
    let rest = &doc.words[from..];
    let n = rest.partition_point(|w| w.end <= span.end);
    &rest[..n]
}

/// Trong `span` có một **giá trị** nào không, hay chỉ toàn từ chỉ cấp?
///
/// "số nhà" nghĩa đúng là hai chữ "số nhà" — không có số nào; "buôn" một mình
/// cũng không là địa chỉ. Một từ chỉ cấp chỉ thành địa chỉ khi nó GÁN NHÃN cho
/// cái gì đó: một con số, hoặc một tên riêng viết hoa.
///
/// Trả về **số** token giá trị, vì ngưỡng khác nhau theo số tín hiệu:
///
/// - Từ hai tín hiệu trở lên (hai cấp): một giá trị là đủ.
/// - Một tín hiệu duy nhất: phải có **hai**. "quận 7" chỉ gồm một cấp và con số
///   của chính cấp đó, quá thô để định danh ai — nhãn vàng không đánh dấu nó.
///   Còn "25 Nguyễn Huệ, Quận 1" có số nhà và tên đường nằm ngoài cấp, nên vẫn
///   là địa chỉ thật dù chỉ có một từ chỉ cấp.
fn value_count(doc: &Doc<'_>, span: Range<usize>, cluster: &[Sig]) -> usize {
    words_in(doc, &span)
        .iter()
        // Bỏ chính các token là tín hiệu: chúng là nhãn, không phải giá trị.
        .filter(|w| !cluster.iter().any(|s| w.start < s.end && s.start < w.end))
        .filter(|w| w.has_digit || w.capitalized || w.all_caps)
        .count()
}

/// Dãy có bị nối bằng liên từ "và" không.
///
/// Địa chỉ thật dùng dấu phẩy để ngăn các cấp; "và" nối hai nơi KHÁC nhau, nên
/// đoạn đó là văn xuôi kể tên nhiều nơi: "Buôn Kô Tam và buôn Ako Dhông". Trong
/// toàn bộ nhãn vàng viết tay không có nhãn ADDRESS nào chứa " và ".
fn joined_by_a_conjunction(doc: &Doc<'_>, span: Range<usize>) -> bool {
    words_in(doc, &span).iter().any(|w| w.folded == "va")
}

/// Cắt phần đuôi là một từ khóa cấp không gán nhãn cho gì.
fn trim_trailing_bare_cue(doc: &Doc<'_>, span: Range<usize>, cluster: &[Sig]) -> usize {
    let Some(last) = cluster
        .iter()
        .rfind(|s| !s.is_unit && s.start >= span.start && s.end <= span.end)
    else {
        return span.end;
    };
    // `P5 Q5`: tín hiệu tự mang con số của nó.
    let labels_something = doc.text[last.start..last.end].ends_with(|c: char| c.is_ascii_digit())
        || !words_in(doc, &(last.end..span.end)).is_empty();
    if labels_something {
        return span.end;
    }
    let trimmed = span.start
        + doc.text[span.start..last.start]
            .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | ';' | '-'))
            .len();
    // `TPHCM nha em, tới đầu ngõ`: chữ ở giữa từng được giữ chỉ vì có `ngõ` đứng sau.
    match cluster.iter().rfind(|s| s.end <= trimmed) {
        Some(before) if before.is_unit => extend_right(doc, before.end).min(trimmed),
        _ => trimmed,
    }
}

fn build(doc: &Doc<'_>, cluster: &[Sig]) -> Option<Finding> {
    let cluster = match cluster {
        [first, rest @ ..] if !rest.is_empty() && opens_inside_a_name(doc, first) => rest,
        _ => cluster,
    };
    let hits = cluster.len();
    let units = cluster.iter().filter(|s| s.is_unit).count();
    let weight: f32 = cluster.iter().map(|s| s.weight).sum::<f32>().min(0.30);

    let raw_start = cluster[0].start;
    let raw_end = cluster[hits - 1].end;
    // Một tín hiệu đơn lẻ chỉ đủ khi có nhãn "địa chỉ"/"thường trú" đi kèm.
    // Cụm toàn tín hiệu yếu (chỉ "tổ", "bản") cũng không đủ.
    // Trừ khi trước nó là số nhà, tên đường, rồi dấu phẩy: `123 Lê Lợi, Quận 1`.
    let mut start = date_named_street(doc, raw_start)
        .unwrap_or_else(|| after_a_date(doc, extend_left(doc, raw_start), raw_start));
    let street = if start == raw_start {
        lowercase_street(doc, raw_start)
    } else {
        lowercase_street(doc, start).or_else(|| opens_with_a_street(doc, start, raw_start))
    }
    // `99 nguyen hue, tp hue`: tín hiệu đầu tiên nằm ngay trong tên đường.
    .or_else(|| {
        let second = cluster.get(1)?.start;
        // `12 duong nguyen trai, quan 1`: hoặc chính là chữ `duong` sau số nhà.
        let cue = doc.folded(cluster[0].start..cluster[0].end);
        (cue == "duong" || doc.text[cluster[0].end..second].trim_end() == ",")
            .then(|| lowercase_street(doc, second))?
            .filter(|at| *at <= start)
    });
    let street =
        street.or_else(|| names_an_alley(doc, cluster).then(|| glued_house_number(doc, start)));
    if let Some(at) = street {
        start = at;
    }
    start = right_after_its_label(doc, start);
    start = grow_left(doc, skip_a_name(doc, start)).min(raw_end);
    // Đo từ đầu địa chỉ, không từ tín hiệu đầu tiên: trong `Quê quán: Phước Sơn, Tuy
    // Phước, Bình Định` chỉ có tên tỉnh là tín hiệu, và nó đứng cách nhãn quá xa.
    let (ctx_boost, which) = doc.ctx.boost(
        Entity::Address,
        start.min(raw_start)..raw_end,
        LEFT_WINDOW,
        RIGHT_WINDOW,
    );
    if (hits < 2 || weight < 0.10) && ctx_boost == 0.0 && street.is_none() {
        return None;
    }

    if ctx_boost == 0.0 && units < hits && is_a_name_in_capitals(doc, start..raw_end) {
        return None;
    }

    let end = extend_right(doc, raw_end);
    if end <= start {
        return None;
    }

    // `tỉnh Cà Mau`: cả một tỉnh thì quá thô để định danh ai, trừ khi có nhãn địa
    // chỉ đứng trước. Từ cấp quận trở xuống thì không: `em ở quận Bình Thạnh` là
    // chỗ ở của một người, và nhãn vàng viết tay có đánh dấu nó.
    if ctx_boost == 0.0
        && hits == 2
        && matches!(
            doc.folded(cluster[0].start..cluster[0].end),
            "tinh" | "thanh pho" | "tp"
        )
        && cluster[1].is_unit
        && cluster[1].start - cluster[0].end <= 1
        && !words_in(doc, &(start..end)).iter().any(|w| w.has_digit)
        && !doc.text[start..end].contains(',')
    {
        return None;
    }

    // `Dự án KĐT Hòa Bình 2`: tên một dự án, không phải chỗ ở.
    if ctx_boost == 0.0
        && hits == 2
        && doc.folded(cluster[0].start..cluster[0].end) == "kdt"
        && start == raw_start
        && !doc.text[start..end].contains(',')
    {
        return None;
    }

    // `chạy tuyến Hà Nội - Lào Cai`, `cao tốc Hà Nội - Hải Phòng`.
    if ctx_boost == 0.0
        && units == 2
        && hits == 2
        && doc.text[start..end].contains(" - ")
        && !words_in(doc, &(start..end)).iter().any(|w| w.has_digit)
        && {
            let before = doc.folded(start.saturating_sub(16)..start);
            let before = before.trim_end();
            ["tuyen", "chang", "chuyen", "cao toc", "bay", "duong sat"]
                .iter()
                .any(|w| before.ends_with(w))
        }
    {
        return None;
    }

    // `4-0 Hải Phòng, Nam Định 4-0 Bình Dương`: kết quả các trận đấu.
    if ctx_boost == 0.0 && units == hits && holds_a_score(&doc.text[start..end].replace(',', "")) {
        return None;
    }

    // `Hà Nội, Nam Định, Thanh Hóa`: kể tên nhiều nơi, không phải chỗ ở của ai.
    if ctx_boost == 0.0
        && units >= 3
        && units == hits
        && !words_in(doc, &(start..end)).iter().any(|w| w.has_digit)
    {
        return None;
    }

    // `UBND tỉnh Đồng Nai`, `Công an xã Tân Hòa`: tên cơ quan, không phải chỗ ở. Có
    // chữ số thì giữ, vì đó có thể là số nhà của trụ sở mà cũng là của người.
    if ctx_boost == 0.0
        && !words_in(doc, &(start..end)).iter().any(|w| w.has_digit)
        && names_an_agency(doc, start, end)
    {
        return None;
    }

    // Từ khóa cấp phải gán nhãn cho một giá trị, và một cấp đơn lẻ thì chưa đủ
    // để định danh ai — xem `value_count`.
    let values = value_count(doc, start..end, cluster);
    let needed = if hits >= 2 { 1 } else { 2 };
    if values < needed && !(units > 0 && hits >= 2) {
        return None;
    }
    // Một dãy nối bằng "và" là văn xuôi kể tên nhiều nơi, không phải địa chỉ.
    if joined_by_a_conjunction(doc, start..end) {
        return None;
    }
    // Từ khóa ở CUỐI span không gán nhãn cho gì cả thì không thuộc span: trong
    // "...Bắc Kạn, số nhà" thì "số nhà" là nhãn của trường SAU, bị cụm hút vào
    // vì chỉ cách hai byte.
    let end = trim_trailing_bare_cue(doc, start..end, cluster);
    if end <= start {
        return None;
    }

    // `cả nước còn 34 tỉnh`: đếm số tỉnh.
    if let [count, level] = words_in(doc, &(start..end))
        && count.has_digit
        && matches!(level.folded, "tinh" | "huyen" | "xa")
    {
        return None;
    }

    let raw = &doc.text[start..end];

    let mut f = Finding::new(
        Entity::Address,
        start..end,
        0.30 + weight + ctx_boost + if street.is_some() { 0.10 } else { 0.0 },
        raw,
        NAME,
    )
    .note(format!(
        "{hits} tín hiệu cấu trúc địa chỉ, {units} tên đơn vị hành chính"
    ));
    if units > 0 {
        f = f
            .add_score(0.08)
            .note("khớp danh mục đơn vị hành chính (gồm cả tên trước và sau sắp xếp 2025)");
    }
    if let Some(k) = which {
        f = f.note(format!("từ khóa ngữ cảnh `{k}`"));
    }
    Some(f)
}

#[cfg(test)]
mod tests {
    use crate::Engine;
    use crate::entity::Entity;

    fn addresses(text: &str) -> Vec<String> {
        Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| f.entity == Entity::Address)
            .map(|f| f.text)
            .collect()
    }

    #[test]
    fn abbreviated_levels_are_cues() {
        // "P.12, Q.Bình Thạnh" là cách viết địa chỉ thường gặp nhất trên đơn
        // hàng. Trước đây chỉ `TP` có trong danh mục, nên bỏ "TP.HCM" đi là cả
        // địa chỉ không còn tín hiệu nào và trượt sạch.
        for t in [
            "25/7 Tân Thịnh, P.12, Q.Bình Thạnh",
            "25/7 Tân Thịnh, P. 12, Q. Bình Thạnh",
            "144B Ngõ 32 Đường Số 7, P. Hòa Thạnh, Q. Tân Phú",
        ] {
            let got = addresses(t);
            assert_eq!(got.len(), 1, "{t:?} -> {got:?}");
            assert!(
                got[0].contains("25/7") || got[0].contains("144B"),
                "{got:?}"
            );
        }
    }

    #[test]
    fn an_abbreviated_level_also_licenses_a_unit_name() {
        // `Q.Vinh`: "Vinh" vừa là tên gọi vừa là thành phố, nên nó chỉ được tính
        // khi có từ chỉ cấp đứng trước. Viết tắt cũng phải là từ chỉ cấp — nếu
        // danh sách cấp tách rời danh mục cue thì ca này âm thầm trượt.
        let got = addresses("Địa chỉ: số 5 đường Lê Lợi, Q.Vinh");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].ends_with("Q.Vinh"), "{got:?}");
    }

    #[test]
    fn prose_right_after_an_address_is_left_out() {
        // Hai cách chẻ cụm khác đều đã đo và hỏng: đòi viết hoa thì chẻ nát địa
        // chỉ gõ thường (F1 dữ liệu sinh 0,930 -> 0,762), đòi có trong từ điển
        // tên thì `đã` với `lên` đều lọt. Hư từ là thứ địa chỉ thật không có.
        let got = addresses("Quê ở bản Sa Pả, xã Tả Phìn, thị xã Sa Pa, Lào Cai đã lên xã");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("bản Sa Pả"), "{got:?}");
        assert!(got[0].ends_with("Lào Cai"), "{got:?}");
    }

    #[test]
    fn an_unaccented_lowercase_address_stays_whole() {
        // Chốt lại một lần tôi làm sai: bản đầu của luật trên đòi token giữa hai
        // cấp phải VIẾT HOA, nên "154/24 duong ha tranh, phuong 10" bị chẻ làm
        // hai và F1 trên dữ liệu sinh tụt 0,930 -> 0,762. Văn bản gõ không dấu
        // viết thường là loại văn bản công cụ này tồn tại để xử lý.
        let got = addresses("dia chi 154/24 duong ha tranh, phuong 10, quan dong da, tp ninh binh");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("154/24"), "{got:?}");
        assert!(got[0].ends_with("ninh binh"), "{got:?}");
    }

    #[test]
    fn a_trailing_cue_from_the_next_field_is_trimmed() {
        let got = addresses("Thường trú tổ 7, phường Đức Xuân, Bắc Kạn, số nhà thì chưa có");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].ends_with("Bắc Kạn"), "{got:?}");
    }

    #[test]
    fn a_development_name_is_not_an_address() {
        // Tôi đã từng thêm cue `khu dân cư` mà không có ca nào đòi, và nó làm
        // "Khu dân cư Hòa Bình 2" thành địa chỉ — vì `Hòa Bình` là tên tỉnh nên
        // đủ hai tín hiệu. "Khu dân cư" có mặt trong tên dự án nhiều hơn trong
        // địa chỉ, nên nó không phải từ khóa địa chỉ.
        assert!(
            addresses("Dự án Khu dân cư Hòa Bình 2 vừa được phê duyệt quy hoạch 1/500.").is_empty(),
            "{:?}",
            addresses("Dự án Khu dân cư Hòa Bình 2 vừa được phê duyệt quy hoạch 1/500.")
        );
    }

    #[test]
    fn a_cue_without_a_value_is_not_an_address() {
        // "số nhà" nghĩa đúng là "số nhà" — không có số nào. "buôn" một mình
        // cũng vậy. Một từ chỉ cấp phải GÁN NHÃN cho cái gì đó mới thành địa chỉ.
        assert!(
            addresses("phần địa chỉ giao hàng bị ghi thiếu số nhà.").is_empty(),
            "{:?}",
            addresses("phần địa chỉ giao hàng bị ghi thiếu số nhà.")
        );
        assert!(addresses("Chị nhận hàng giúp cả buôn, số của chị là 0356 998 112").is_empty());
        assert!(addresses("Đăk Mil và Đăk Song là ba huyện của cùng một tỉnh").is_empty());
        assert!(addresses("Em ở xa nên chỉ xuống trung tâm xã được vào cuối tuần").is_empty());
    }

    #[test]
    fn a_prose_list_of_places_is_not_an_address() {
        // Địa chỉ thật dùng dấu phẩy, không dùng "và": trong toàn bộ nhãn vàng
        // viết tay không có nhãn ADDRESS nào chứa " và ". Một dãy nối bằng "và"
        // là văn xuôi kể tên nhiều nơi.
        assert!(addresses("Huyện Krông Pắk và huyện Krông Búk cách nhau bốn mươi phút").is_empty());
        assert!(addresses("Buôn Kô Tam và buôn Ako Dhông là hai điểm du lịch").is_empty());
    }

    #[test]
    fn finds_full_address() {
        let got = addresses("Địa chỉ: số 12 đường Lê Lợi, phường Bến Nghé, Quận 1, TP Hồ Chí Minh");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("số 12"), "{got:?}");
        assert!(got[0].ends_with("Hồ Chí Minh"), "{got:?}");
    }

    #[test]
    fn label_is_not_part_of_the_span() {
        let got = addresses("Địa chỉ: 25 Nguyễn Huệ, Quận 1");
        assert!(!got[0].contains("Địa chỉ"), "{got:?}");
    }

    #[test]
    fn single_weak_signal_is_ignored() {
        assert!(addresses("Tôi đi bộ trên phố").is_empty());
    }

    #[test]
    fn name_shaped_place_words_need_a_level_cue() {
        // "Xa" (họ) và "Vinh" (tên gọi) không được tự làm tín hiệu địa chỉ.
        assert!(
            addresses("Người gửi: Xa Trong Vinh, 0709177486").is_empty(),
            "{:?}",
            addresses("Người gửi: Xa Trong Vinh, 0709177486")
        );
        // Có từ chỉ cấp hành chính thì tính.
        let got = addresses("Địa chỉ: 12 Lê Lợi, TP Vinh, Nghệ An");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("Vinh"), "{got:?}");
    }

    #[test]
    fn does_not_swallow_neighbouring_fields() {
        // "Xa" (họ) cho một tín hiệu "xã" ở đầu dòng; địa chỉ thật ở cuối dòng.
        let got = addresses(
            "Họ và tên: Xa Thu Hải - CMND 749058642 - thường trú 38/12 duong diep hieu, xa nham duy, quan my tho, ha nam.",
        );
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("38/12"), "{got:?}");
        assert!(!got[0].contains("CMND"), "{got:?}");
    }

    #[test]
    fn does_not_run_past_sentence_end() {
        let got = addresses("Nhà ở xã Tân Hội, huyện Đan Phượng. Hôm Qua Trời Mưa.");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(!got[0].contains("Hôm Qua"), "{got:?}");
    }

    #[test]
    fn the_span_starts_at_the_house_number_not_at_a_name() {
        // Tên người viết hoa y như tên khu phố, nên nới trái không phân biệt
        // được hai thứ ấy bằng dạng viết — nó dừng ở số nhà.
        let got = addresses("Nguyễn Hoàng Nghĩa, 25/7 Tân Thịnh, P.12, Q.Bình Thạnh, TP.HCM");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("25/7"), "{got:?}");
        assert!(got[0].ends_with("TP.HCM"), "{got:?}");
    }

    #[test]
    fn a_lot_letter_still_belongs_to_the_span() {
        // Mốc "dừng ở số nhà" không được cắt mất ký hiệu lô: tokenizer tách `C`
        // khỏi `07` vì dấu gạch, nên nếu một chữ cái đơn không qua được mốc thì
        // span mở đầu bằng `07`.
        let got = addresses("Nơi ở hiện tại lô C-07, Khu đô thị Bình Minh, TP. Thủ Đức");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("C-07"), "{got:?}");
    }

    #[test]
    fn the_span_stops_before_a_document_number() {
        // Nới phải trước đây không chặn dãy số dài, nên một span địa chỉ nuốt cả
        // số điện thoại lẫn mã số thuế đứng sau nó.
        let got = addresses("25/7 Tân Thịnh, P.12, Q.Bình Thạnh, TP.HCM, 0987654321, 8123456789");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(!got[0].contains("0987654321"), "{got:?}");
        assert!(!got[0].contains("8123456789"), "{got:?}");
    }
}
