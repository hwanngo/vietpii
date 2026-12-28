//! Tên người nhận ra vì **cả ô** là một cái tên: ngay sau một nhãn chỉ người
//! (`Người bị kiện:`), sau một từ dẫn (`thuyền trưởng`), hay ở ô liền trước số giấy tờ.
//!
//! Chạy sau [`super::placed_names`], cho những tên mà từ điển không biết hết các chữ:
//! `Cil Víp`, `Chảo Dào Lở`, `than thi diep`. Chỗ đứng càng chắc thì càng ít đòi từ điển.

use super::person::{
    has_apostrophe, label_gap, plain_surname, preceded_by_a_landmark, preceded_by_address_cue,
    two_token_surname,
};
use std::sync::LazyLock;

use super::placed_names::{
    Left, PHRASE_HEADS, Right, WordList, end_of_name, is_rare_surname, right_of,
};
use super::{Doc, Word, floor_boundary};
use crate::data::{
    ADMIN_UNITS, is_viet_syllable, name_token_confidence_folded, surname_confidence_folded,
};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::{fold, nfc_lower};

const SCORE: f32 = 0.50;
const MAX: usize = 6;

/// Nhãn mà giá trị luôn là một người, so ở **cuối** nhãn, đã bỏ dấu.
const LABELS: &[&str] = &[
    "ho ten",
    "ho va ten",
    "dem ten",
    "dem, ten",
    "full name",
    "ho ten be",
    "ho ten bo",
    "ho ten me",
    "ten nguoi me",
    "ten nguoi cha",
    "ten ng me",
    "ten ng cha",
    "ten ca nhan",
    "ten nguoi benh",
    "ten chu xe",
    "ten chu ho",
    "ten nguoi nop thue",
    "bi kien",
    "khoi kien",
    "duoc bao hiem",
    "dc bao hiem",
    "xac minh",
    "thu quy",
    "nguoi benh",
    "vi pham",
    "nguoi khai",
    "nguoi huong",
    "nguoi lay",
    "nguoi nhan",
    "nguoi gui",
    "nguoi duyet",
    "nguoi lap",
    "lap bien ban",
    "porter ban",
    "lay mau",
    "nguoi than",
    "nguoi dieu khien",
    "than dong y",
    "tac gia",
    "cong dan",
    "chu xe",
    "chu ho",
    "chu nuoi",
    "thue dat",
    "ky thuat vien",
    "thuyen truong",
    "bi cao",
    "bi can",
    "bi don",
    "nguyen don",
    "luat su",
    "benh nhan",
    "to khai y te",
    "khan cap",
    "giay phep lai xe",
    "ong/ba",
    "chong",
    "vo",
    "sale",
    "guest",
];
/// Nhãn cũng hay đứng trước tên hàng, tên tệp, tên công ty: phải thấy một cái họ.
const LOOSE_LABELS: &[&str] = &["ten", "khach", "khach hang", "name", "nd", "me", "bo"];

/// Từ dẫn chưa có trong [`super::placed_names`], một hay hai chữ cuối trước tên.
const LEADS: &[&str] = &[
    "thuyền trưởng",
    "người duyệt",
    "công dân",
    "kỹ thuật viên",
    "đứng tên",
    "đăng ký tên",
    "thuộc về",
    "khai sinh",
    "con mình",
    "người nhận",
    "ng nhận",
    "chủ hộ",
    "bị cáo",
    "nhân viên",
    "trên app ghi",
    "thuyền a",
    "gặp a",
    "gặp c",
    "cô dâu",
    "chú rể",
    "thuê bao",
    "cán bộ",
    "liên hệ qua",
    "bàn giao cho",
    "cấp cho",
    "bị hại",
    "phạm nhân",
    "chốt đoàn",
    "đoàn trưởng",
    "bác tài",
    "hành khách",
    "chủ đất",
    "liên hệ",
    "người nhà",
    "tôi là",
    "em là",
    "mình là",
    "cháu là",
    "bé là",
    "tên là",
    "con là",
    "chủ cũ là",
    "stk",
    "tài",
    "đến",
    "của",
    "họ",
    "tên",
];
/// Một từ dẫn: chữ cuối bỏ dấu để dò nhanh, cách viết đủ dấu, cách viết bỏ dấu.
static LEAD_FORMS: LazyLock<Vec<(String, &str, String)>> = LazyLock::new(|| {
    LEADS
        .iter()
        .map(|lead| {
            let plain = fold(lead);
            let last = plain.rsplit(' ').next().unwrap_or_default().to_string();
            (last, *lead, plain)
        })
        .collect()
});
/// Chữ cuối của mọi từ dẫn, của mô-đun này lẫn của [`super::placed_names`].
static LEAD_WORDS: LazyLock<WordList> = LazyLock::new(|| {
    WordList::of(
        LEAD_FORMS
            .iter()
            .map(|(last, ..)| last.clone())
            .chain(super::placed_names::LEAD_WORDS.words().cloned()),
    )
});
/// Từ dẫn mà bỏ dấu, hay ngay cả có dấu, cũng là một từ rất thường: `có`, `chỉ`, `tại`,
/// `châu`. Gõ không dấu thì một mình chúng chưa phải chỗ đứng.
const COMMON_WHEN_PLAIN: &[&str] = &[
    "co", "chi", "chau", "chu", "ba", "ong", "anh", "em", "bac", "di", "cau", "ho", "la", "ten",
    "sinh", "vien", "khach", "cua", "be", "nhan", "cho", "ve", "he", "tai", "den",
];
/// Ngân hàng đứng ngay trước tên chủ tài khoản: `1635 7318 299 - vcb - huynh dang doan`.
pub(super) const BANKS: &[&str] = &[
    "vcb",
    "vietcombank",
    "vietinbank",
    "ctg",
    "bidv",
    "agribank",
    "techcombank",
    "tcb",
    "mb",
    "mbbank",
    "acb",
    "vpbank",
    "tpbank",
    "vib",
    "shb",
    "msb",
    "sacombank",
    "hdbank",
    "hdb",
    "ocb",
    "seabank",
    "scb",
    "eximbank",
    "lpbank",
    "abbank",
    "ncb",
    "pvcombank",
    "bacabank",
    "namabank",
    "kienlongbank",
    "vietabank",
];

/// Chữ mở đầu tên một tổ chức hay một chỗ, không phải tên người.
const NOT_NAMES: &[&str] = &[
    "cong ty",
    "cty",
    "cua hang",
    "ngan hang",
    "benh vien",
    "truong",
    "phong",
    "ban quan",
    "chi nhanh",
    "van phong",
    "nha",
    "quan",
    "khong",
    "chua",
    "hop tac",
    "uy ban",
    "shop",
    "trung tam",
    "cong an",
    "toa an",
    "to chuc",
    "ca nhan",
    "tap the",
    "luu tru",
    "thuong mai",
    "phan thuong",
    "phan mem",
    "tu ngay",
    "tu nam",
    "tu thang",
    "tu nay",
    "van dong",
    "nong thon",
    "thang ke",
    "lai ay",
    "lai nang",
    "chu the",
    "doi lich",
    "lam sang",
    "trong coi",
    "chu nha",
    "chu xe",
    "chu ho",
    "chu nuoi",
    "doan truong",
    "pham nhan",
    "co phan",
    "cao huyet",
    "ly do",
    "du lich",
    "khong co",
    "khong ro",
    "cong suat",
    "tieu chuan",
    "tong cuc",
    "tu hoi",
    "chuong trinh",
    "thi tran",
    "xa nay",
    "ta co",
    "phan doi",
];
/// Chữ mở đầu trường kế tiếp, không bao giờ là chữ trong tên.
const FIELD_WORDS: &[&str] = &[
    "ck", "bks", "ns", "sn", "tel", "pnr", "dt", "sbd", "cccd", "cmnd", "cmt", "gplx", "mst",
    "stk", "sdt", "bhxh", "bhyt", "alo", "ko", "k",
];

/// Xưng hô và từ nối mà bỏ dấu, hay ngay cả có dấu, cũng là một cái họ.
const HEADS_OF_A_CALL: &[&str] = &[
    "ong", "ba", "anh", "chi", "em", "co", "chu", "bac", "chau", "be", "la", "dau", "thay", "cau",
    "di", "ho", "ten", "ma", "me", "bo", "va", "cua", "con",
];
/// Chữ không kết thúc một cái tên khi câu còn nói tiếp.
const NEVER_LAST: &[&str] = &[
    "thi", "co", "da", "la", "ho", "ve", "va", "cho", "di", "se", "dang", "hen", "goi", "em",
];

#[derive(Clone, Copy, PartialEq)]
enum Anchor {
    /// Ngay sau một nhãn chỉ người.
    Label,
    LooseLabel,
    Lead,
    /// Đầu ô, chưa có gì nói về người.
    Cell,
}

/// Họ viết đủ dấu mà gần như không là một từ nào khác.
const UNMISTAKABLE: &[&str] = &[
    "nguyễn", "phạm", "trần", "huỳnh", "trịnh", "đặng", "bùi", "vũ", "võ",
];
/// Từ ghép mở đầu bằng một họ ở trên.
const COMPOUNDS: &[&str] = &[
    "phạm vi",
    "phạm nhân",
    "phạm luật",
    "phạm tội",
    "phạm quy",
    "phạm pháp",
    "phạm trù",
    "phạm lỗi",
    "trần nhà",
    "trần thạch",
    "trần gỗ",
    "trần nhôm",
    "trần gian",
    "trần thế",
    "trần tục",
    "trần tình",
    "trần thuật",
    "trần trụi",
    "trần ai",
    "bùi ngùi",
    "bùi nhùi",
    "vũ trang",
    "vũ khí",
    "vũ trụ",
    "vũ đạo",
    "vũ nữ",
    "vũ lực",
    "vũ công",
    "vũ hội",
    "vũ trường",
    "vũ điệu",
    "vũ phu",
    "vũ đài",
    "võ sinh",
    "võ sĩ",
    "võ thuật",
    "võ sư",
    "võ lâm",
    "võ công",
    "võ đạo",
    "võ đường",
    "võ phục",
    "võ trang",
];

/// Họ gõ thường, đủ dấu, theo sau là những chữ đều có trong từ điển tên.
fn spelled_out(doc: &Doc<'_>, from: usize) -> Option<usize> {
    let w = doc.words;
    let head = &w[from];
    if head.raw.is_ascii()
        || head.name_shaped()
        // Lọc nhanh bằng dạng bỏ dấu, trước khi phải dựng dạng chữ thường.
        || !matches!(
            head.folded,
            "nguyen" | "pham" | "tran" | "huynh" | "trinh" | "dang" | "bui" | "vu" | "vo"
        )
        || !UNMISTAKABLE.contains(&nfc_lower(head.raw).as_str())
    {
        return None;
    }
    let mut to = from + 1;
    while to < w.len()
        && to - from < MAX - 1
        && !w[to].has_digit
        && !w[to].name_shaped()
        && one_space(doc, to)
        && name_token_confidence_folded(w[to].folded, w[to].raw) >= 1.0
    {
        to += 1;
    }
    to = end_of_name(doc, from, to, false);
    let opening = nfc_lower(doc.text.get(head.start..w.get(from + 1)?.end)?);
    (to - from >= 2 && !COMPOUNDS.contains(&opening.as_str())).then_some(to)
}

fn head_is(w: &Word<'_>, want: &str) -> bool {
    nfc_lower(w.raw) == want
}

/// `nữ, phạm ngọc yến về nhất`, `- trịnh toàn: 2 thùng bia`, `em là trần mẫn bên …`.
fn lowercase_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    const TITLES: &[&str] = &[
        "em là",
        "mình là",
        "tôi là",
        "ông",
        "bà",
        "nhân viên",
        "tài xế",
        "chủ xe",
        "bệnh nhân",
        "đơn của anh",
        "đơn của chị",
    ];
    let to = spelled_out(doc, from)?;
    let w = doc.words;
    let (start, end) = (w[from].start, w[to - 1].end);
    if to - from == 2 {
        let lo = floor_boundary(doc.text, start.saturating_sub(24));
        let before = nfc_lower(doc.text[lo..start].trim_end());
        let titled = TITLES.iter().any(|t| ends_with_word(&before, t))
            || from > 0 && super::full_names::follows_a_role(doc, from);
        let item = before.ends_with(['-', '•', '+']) && doc.text[end..].starts_with([':', '(']);
        if !(titled || item) {
            return None;
        }
    }
    // `12 nguyễn thái học`, `ở nguyễn thái học`: tên đường gõ thường.
    if from > 0
        && matches!(&doc.text[w[from - 1].end..start], " " | "/")
        && (w[from - 1].has_digit && w[from - 1].raw.len() > 2
            || matches!(
                nfc_lower(w[from - 1].raw).as_str(),
                "ở" | "tại" | "qua" | "đến" | "sn"
            )
            || w[from - 1].has_digit && !(from > 1 && nfc_lower(w[from - 2].raw) == "kỳ"))
        // `vi phạm giao thông`, `quy phạm nghi lễ`.
        || from > 0
            && head_is(&w[from], "phạm")
            && matches!(w[from - 1].folded, "vi" | "quy" | "sai" | "xam" | "mo" | "toi" | "su")
        || preceded_by_address_cue(doc, &w[from..to]).is_some()
        || preceded_by_a_landmark(doc, &w[from..to])
    {
        return None;
    }
    let f = Finding::new(
        Entity::Person,
        start..end,
        SCORE,
        &doc.text[start..end],
        "person-rules",
    )
    .note("gõ thường nhưng đủ dấu, mở đầu bằng một họ không trùng từ nào khác");
    Some((to, f))
}

pub(super) fn name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    introduced_name_at(doc, from).or_else(|| lowercase_name_at(doc, from))
}

fn introduced_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    if head.has_digit || w.get(from + 1)?.has_digit {
        return None;
    }
    // Giữa câu mà chữ trước không phải từ dẫn thì không có chỗ đứng nào cả. Xét trước hết,
    // vì gần như mọi từ của văn xuôi dừng ở đây.
    if from > 0
        && !w[from - 1].has_digit
        && matches!(&doc.text[w[from - 1].end..head.start], " " | "\u{a0}")
        && !LEAD_WORDS.may_hold(w[from - 1].folded)
    {
        return None;
    }
    if !is_letters(head) {
        return None;
    }
    // `A-rất Víp`: họ viết tách bằng gạch nối.
    let hyphen = head.folded == "a" && &doc.text[head.end..w[from + 1].start] == "-";
    let katu = hyphen || head.raw == "A" && w[from + 1].raw != "A";
    if !hyphen && !one_space(doc, from + 1) {
        return None;
    }
    let surname = katu && matches!(w[from + 1].folded, "rat" | "lang" | "ting")
        || surname_confidence_folded(head.folded, head.raw) >= 0.5
        || two_token_surname(w, from);
    let rare = !surname && is_rare_surname(head);
    // `Y Krai Ênuôl`, nhưng không phải `sinh viên y khoa`.
    let y = head.folded == "y"
        && matches!(head.raw, "y" | "Y")
        && (head.raw == "Y" && !w[from + 1].all_caps || !is_viet_syllable(w[from + 1].folded));
    let marker = has_apostrophe(head)
        || y
        || w[from + 1].folded == "a" && w.get(from + 2).is_some_and(|x| !x.has_digit);
    let known = surname || rare || marker;
    // Chữ đầu không phải họ thì chỉ còn chỗ đứng sau một nhãn, tức sau `:`, `=` hay ` - `.
    if !known
        && (from == 0 || !doc.text[w[from - 1].end..head.start].contains([':', '=', '-', '–']))
    {
        return None;
    }
    let near = floor_boundary(doc.text, head.start.saturating_sub(60))
        ..floor_boundary(doc.text, doc.text.len().min(head.end + 60));
    let plain = doc.text[near].is_ascii();
    let anchor = anchor_of(doc, from, plain)?;
    if !known && anchor != Anchor::Label {
        return None;
    }

    // Xưng hô không bao giờ là chữ đầu của tên ở đây, dù `Ông` cũng là một họ hiếm.
    if matches!(
        head.folded,
        "ong" | "ba" | "anh" | "em" | "chi" | "co" | "bac" | "be" | "la"
    ) {
        return None;
    }
    // `Kính gửi: Ông Đặng Gia Chiến`, `chau be la khong manh sang`: tên bắt đầu ở chữ sau.
    // `hồ bá tuấn`: viết đủ dấu thì đã rõ là một cái họ.
    let spelled_head =
        !head.raw.is_ascii() && surname_confidence_folded(head.folded, head.raw) >= 1.0;
    if HEADS_OF_A_CALL.contains(&head.folded)
        && !spelled_head
        && (surname_confidence_folded(w[from + 1].folded, w[from + 1].raw) >= 0.5
            || is_rare_surname(&w[from + 1])
            || HEADS_OF_A_CALL.contains(&w[from + 1].folded))
    {
        return None;
    }

    let shouted = head.all_caps
        && from > 0
        && w[from - 1].all_caps
        && matches!(anchor, Anchor::Lead)
        && one_space(doc, from);
    let cased = head.name_shaped() && !shouted;

    // Sau một nhãn thì cả ô là tên. Ở chỗ khác, chữ hoa cho biết tên dừng ở đâu; gõ thường
    // thì chỉ còn từ điển.
    let by_shape = cased || matches!(anchor, Anchor::Label | Anchor::LooseLabel);
    let read = |by_shape: bool| {
        let longest = if by_shape { MAX + 1 } else { MAX - 1 };
        let mut to = from + 1;
        while to < w.len()
            && to - from < longest
            && !w[to].has_digit
            && is_letters(&w[to])
            && !FIELD_WORDS.contains(&w[to].folded)
            // `LÒ VĂN HẶC BỊ NGÃ`: sang vị ngữ.
            && !(to - from >= 3 && matches!(w[to].raw, "BỊ" | "ĐÃ" | "ĐANG" | "ĐƯỢC"))
            && !opens_a_paper_label(w, to)
            && w[to].name_shaped() == head.name_shaped()
            // `Lưu Đăng Khanh GPLX 380…`: chữ viết tắt mở đầu trường sau.
            && (head.all_caps || hyphen || !cased || !w[to].all_caps || w[to].raw.chars().count() < 2)
            && (one_space(doc, to) || hyphen && to == from + 1)
            && (by_shape
                || name_token_confidence_folded(w[to].folded, w[to].raw) >= 0.5
                || is_rare_surname(&w[to])
                || has_apostrophe(&w[to])
                || to == from + 1 && two_token_surname(w, from)
                // `h'wơn kđoh`: chữ không phải âm tiết tiếng Việt thì không phải từ của câu.
                || has_apostrophe(head) && !is_viet_syllable(w[to].folded)
                // Sau `thị`, `văn` luôn còn một chữ nữa: `hồ thị hrê`, `vì văn pâng`.
                || to - from >= 2 && is_middle_marker(&w[to - 1]))
        {
            to += 1;
        }
        end_of_name(doc, from, to, plain)
    };
    let mut to = read(by_shape);
    if by_shape && !cased && (to - from > MAX || side(doc, to) == Right::Word) {
        to = read(false);
    } else if !by_shape && known {
        // Ô khép kín ngay sau tên thì chữ cuối không cần có trong từ điển: `trần mận,`.
        let whole = read(true);
        if whole == to + 1 && side(doc, whole) != Right::Word {
            to = whole;
        }
    }
    if to - from > MAX {
        return None;
    }
    if !cased {
        // `nguoi chung kien do vinh chuong vo duc cuong dua di`: hai tên liền nhau.
        if let Some(k) = (from + 3..to).find(|&k| to - k >= 2 && plain_surname(w, k)) {
            to = k;
        }
        to = trims_a_connective(doc, from, to);
    }
    let (len, right) = (to - from, side(doc, to));
    if len < 2 {
        return None;
    }
    let run = &w[from..to];
    let span = head.start..run[len - 1].end;
    let folded = &doc.norm.text()[head.nstart..run[len - 1].nend];
    let opening = format!("{} {}", head.folded, run[1].folded);
    if ADMIN_UNITS.contains(folded)
        || PHRASE_HEADS.contains(&opening.as_str()) && nfc_lower(head.raw) != "má"
        || is_middle_marker(&run[1])
            && w.get(from + 2).is_some_and(|x| {
                matches!(x.folded, "truong" | "phan" | "gia" | "tran" | "hieu" | "phong" | "ban" | "hoa" | "minh")
                    && right == Right::Word
            })
        || NOT_NAMES
            .iter()
            .any(|n| opening == *n || head.folded == *n && !surname && !rare)
        // `gặp Hoàng Anh Gia Lai trên sân`: tên đội bóng mang tên tỉnh ở cuối.
        || len >= 4
            && anchor == Anchor::Lead
            && ADMIN_UNITS.contains(&doc.norm.text()[run[len - 2].nstart..run[len - 1].nend])
        // `công ty cổ phần song long`.
        || super::person::opens_with_a_common_word(run)
        || head.folded == "phan" && from > 0 && w[from - 1].folded == "co"
        || preceded_by_address_cue(doc, run).is_some()
    {
        return None;
    }
    let in_dict = run
        .iter()
        .filter(|x| name_token_confidence_folded(x.folded, x.raw) >= 0.5 || is_rare_surname(x))
        .count();
    let reads = |x: &Word<'_>| is_viet_syllable(x.folded) || !x.raw.is_ascii() || has_apostrophe(x);
    let syllables = if known {
        !is_viet_syllable(head.folded) || run[1..].iter().any(reads)
    } else {
        run.iter().all(reads)
    };
    let papers = matches!(right, Right::Papers | Right::Record);
    let apostrophe = run.iter().any(has_apostrophe);
    let foreign = known && run[1..].iter().any(|x| !is_viet_syllable(x.folded));
    // Ở đầu ô thì một năm hay một số lượng chưa nói lên điều gì: `Mexico (2007)`, `ca mắc mới
    // 5808`. Phải là số giấy tờ, hoặc tên của trường giấy tờ.
    let counted = from > 0 && w[from - 1].has_digit && one_space(doc, from);
    let recorded = right == Right::Papers
        || right == Right::Record
            && !counted
            && w.get(to)
                .is_some_and(|n| !n.has_digit && !doc.text[..n.start].ends_with('/'));
    let closed = right != Right::Word;
    let all = in_dict == len;
    // Họ viết đủ dấu, nên không phải một từ thường gõ thiếu dấu.
    let spelled = surname && !head.raw.is_ascii();
    let before = from.checked_sub(1).map_or("", |i| w[i].folded);
    // `co kha nang vo no`, `tai Dong Duong`: không dấu thì từ dẫn cũng là một từ thường.
    if plain
        && anchor == Anchor::Lead
        && COMMON_WHEN_PLAIN.contains(&before)
        && !(papers || marker || PLAIN_ANYWHERE.contains(&head.folded) && len >= 3 && all)
    {
        return None;
    }
    // `hồi kết của chế độ quân chủ`, `đồng minh của Hoa Kỳ`.
    if before == "cua" && !papers {
        return None;
    }
    // `đến`, `tại` đứng trước một nơi thường hơn một người.
    if before == "den" && (!papers || rare || opens_a_paper_label(w, to))
        // `| tài lâm thanh tiến | gplx …`: ô ghi tài xế.
        || before == "tai" && !(papers && doc.text[..w[from - 1].start].trim_end().ends_with('|'))
    {
        return None;
    }
    // `trong họ đào kim nương`: họ thực vật, dòng họ. Trên vé máy bay thì viết hoa.
    if before == "ho" && anchor == Anchor::Lead && !cased {
        return None;
    }
    // `thuộc về Hoa Kỳ`.
    if matches!(before, "ve" | "ho") && len < 3 && !papers {
        return None;
    }

    let enough = match anchor {
        Anchor::Label if cased => closed && (known || syllables && len >= 2),
        Anchor::Label => closed && known && (len >= 3 || all || spelled) && syllables,
        Anchor::LooseLabel => {
            closed && known && syllables && (cased || !rare || papers) && (len >= 3 || all)
        }
        Anchor::Lead if cased => {
            let called = w.get(to).is_some_and(|n| nfc_lower(n.raw) == "ơi");
            known && syllables && (closed || len >= 3 || !rare || called)
        }
        // Gõ thường: không có gì ngoài từ điển để nói chữ nào thuộc về tên.
        Anchor::Lead if papers => known && (len >= 3 || all && !rare || spelled || foreign),
        Anchor::Lead => {
            known
                && (len >= 3
                    && (all || marker || closed || is_middle_marker(&run[1]))
                    && (closed || !rare || is_middle_marker(&run[1]) && !plain)
                    || closed && spelled
                    || apostrophe)
        }
        Anchor::Cell if apostrophe && closed => true,
        Anchor::Cell if cased => {
            known && recorded && (syllables || right == Right::Papers && !head.raw.is_ascii())
        }
        Anchor::Cell => {
            known && recorded && syllables && (all && (len >= 3 || surname) || marker || spelled)
        }
    };
    enough.then(|| {
        let f = Finding::new(
            Entity::Person,
            span.clone(),
            SCORE,
            &doc.text[span],
            "person-rules",
        )
        .note("cả ô là một cái tên, sau nhãn chỉ người hoặc ngay trước số giấy tờ");
        (to, f)
    })
}

/// Họ mà ngay cả khi bỏ dấu cũng ít khi là một từ khác.
const PLAIN_ANYWHERE: &[&str] = &[
    "nguyen", "tran", "pham", "hoang", "huynh", "le", "bui", "trinh",
];

fn is_middle_marker(w: &Word<'_>) -> bool {
    matches!(w.folded, "thi" | "van") && matches!(w.raw.len(), 3..=5)
}

/// `hộ chiếu`, `căn cước`, `chứng minh` bắt đầu ở từ `i`.
fn opens_a_paper_label(w: &[Word<'_>], i: usize) -> bool {
    w.get(i + 1).is_some_and(|next| {
        matches!(
            (w[i].folded, next.folded),
            ("ho", "chieu" | "khau") | ("can", "cuoc") | ("chung", "minh") | ("noi", "dung")
        ) && (w[i].raw.is_ascii()
            || matches!(nfc_lower(w[i].raw).as_str(), "hộ" | "căn" | "chứng" | "nội"))
    })
}

/// `thuyen a phan sy hoi thi alo`, `HUA GIA TUONG LUU CO HEN`: bỏ từ nối ở cuối.
pub(super) fn trims_a_connective(doc: &Doc<'_>, from: usize, mut to: usize) -> usize {
    while to - from > 2
        && side(doc, to) == Right::Word
        && NEVER_LAST.contains(&doc.words[to - 1].folded)
    {
        to -= 1;
    }
    to
}

pub(super) fn closes(doc: &Doc<'_>, to: usize) -> Right {
    side(doc, to)
}

/// Như [`right_of`], thêm những cách khép ô chỉ có ở đây.
fn side(doc: &Doc<'_>, to: usize) -> Right {
    let end = doc.words[to - 1].end;
    let rest = &doc.text[end..];
    let digits_at = |t: &str| {
        t.trim_start_matches([' ', '(', '+', '-', ':', ','])
            .bytes()
            .take(12)
            .filter(u8::is_ascii_digit)
            .count()
            >= 6
    };
    // `trần hà (bếp) 0847435253`, `le minh cam na (ms.)`.
    if let Some(note) = rest.strip_prefix(" (")
        && let Some(close) = note.bytes().take(20).position(|b| b == b')')
        && !note[..close].contains('\n')
    {
        let title = fold(&note[..close]);
        if matches!(title.trim_end_matches('.'), "ms" | "mr" | "mrs")
            || digits_at(&note[close + 1..])
        {
            return Right::Papers;
        }
    }
    let next = rest.trim_start_matches([' ', ',', ';', '|', '\t']);
    let gap = rest.len() - next.len();
    if (1..=4).contains(&gap) {
        let b = next.as_bytes();
        // `DONG DAN, C9836423`, và `kiều văn dân 192.168.0.192`.
        let passport = b.len() >= 8
            && b[0].is_ascii_alphabetic()
            && b[1..8].iter().all(u8::is_ascii_digit)
            && b.get(8).is_none_or(|c| !c.is_ascii_alphanumeric());
        let address = next
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .next()
            .is_some_and(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok());
        // `tang bao phat, 16/5/01`: cả một ngày đứng sát tên.
        let date = b.first().is_some_and(u8::is_ascii_digit)
            && !next.starts_with("0 ")
            && gap == 2
            && super::numeric::plain_date(next).is_some_and(|(len, _)| len > 5);
        if passport || address || date {
            return Right::Papers;
        }
    }
    if gap > 0 && to < doc.words.len() && opens_a_paper_label(doc.words, to) {
        return Right::Papers;
    }
    // `Chang A Páo, 1981, 066 081 535 373`: năm sinh rồi mới tới số giấy tờ.
    if (2..=4).contains(&gap)
        && matches!(next.as_bytes(), [b'1', b'9', b'0'..=b'9', b'0'..=b'9', b, ..] | [b'2', b'0', b'0'..=b'9', b'0'..=b'9', b, ..] if matches!(b, b',' | b';' | b'|' | b'\t'))
        && next[5..]
            .trim_start()
            .bytes()
            .take(16)
            .filter(u8::is_ascii_digit)
            .count()
            >= 9
    {
        return Right::Papers;
    }
    // `anh nguyễn khoát số cũ 0876…`, `nhan vien vu minh ma 478`, `guest … card no 5454`.
    if gap == 1
        && let Some([a, b, ..]) = doc.words.get(to..)
        && (a.folded == "so" && matches!(b.folded, "cu" | "moi" | "dien")
            || a.folded == "ma" && b.has_digit
            || a.folded == "card" && b.folded == "no")
    {
        return Right::Papers;
    }
    let right = right_of(doc, to);
    // Khoảng trống rộng là ranh giới cột.
    if right == Right::Word && rest.starts_with("  ") {
        return Right::Boundary;
    }
    right
}

fn is_letters(w: &Word<'_>) -> bool {
    w.raw
        .chars()
        .all(|c| c.is_alphabetic() || matches!(c, '\'' | '\u{2019}' | '\u{306}'))
}

fn one_space(doc: &Doc<'_>, i: usize) -> bool {
    matches!(
        &doc.text[doc.words[i - 1].end..doc.words[i].start],
        " " | "\u{a0}"
    )
}

fn ends_with_word(text: &str, word: &str) -> bool {
    text.as_bytes().last() == word.as_bytes().last()
        && text
            .strip_suffix(word)
            .is_some_and(|rest| !rest.ends_with(char::is_alphanumeric))
}

fn anchor_of(doc: &Doc<'_>, from: usize, plain: bool) -> Option<Anchor> {
    let start = doc.words[from].start;
    if from == 0 {
        return Some(Anchor::Cell);
    }
    let prev = &doc.words[from - 1];
    let gap = &doc.text[prev.end..start];
    if matches!(gap, " - " | " – ") && BANKS.contains(&prev.folded) {
        return Some(Anchor::Label);
    }
    if gap == ". "
        && matches!(
            prev.folded,
            "mr" | "ms" | "mrs" | "ts" | "ths" | "pgs" | "gs" | "bs"
        )
    {
        return Some(Anchor::Lead);
    }
    // `pc-kd07 trà mạnh hòa 192.168.10.23`, `1/ nguyễn văn a, cccd …`.
    if prev.has_digit && matches!(gap, " " | "/ ") {
        return Some(Anchor::Cell);
    }
    if gap.contains([':', '=']) && !gap.contains('\n') {
        let lo = floor_boundary(doc.text, doc.words[from - 1].end.saturating_sub(40));
        let label = doc.folded(lo..doc.words[from - 1].end);
        let label = label.rsplit('\n').next().unwrap_or(label);
        if label_gap(doc, start).is_some()
            || LABELS.iter().any(|l| ends_with_word(label, l))
            || super::full_names::ends_with_a_role(label)
        {
            return Some(Anchor::Label);
        }
        // `Email nội bộ: …`: không phải `Bố:`.
        if prev.folded == "bo" && !matches!(nfc_lower(prev.raw).as_str(), "bo" | "bố") {
            return None;
        }
        return LOOSE_LABELS
            .iter()
            .any(|l| ends_with_word(label, l))
            .then_some(Anchor::LooseLabel);
    }
    if matches!(gap, " " | "\u{a0}" | " (") {
        if super::placed_names::left_of(doc, from, plain) == Some(Left::Introduced)
            && (!matches!(doc.words[from - 1].folded, "la" | "cua" | "ho" | "em")
                || doc.words[from].name_shaped()
                    && !doc.words[from].all_caps
                    && matches!(doc.words[from - 1].folded, "ho" | "em"))
        {
            return Some(Anchor::Lead);
        }
        let mut leads = LEAD_FORMS
            .iter()
            .filter(|(last, ..)| last == prev.folded)
            .peekable();
        leads.peek()?;
        let lo = floor_boundary(doc.text, start.saturating_sub(24));
        let before = nfc_lower(doc.text[lo..start].trim_end_matches([' ', '(', '\u{a0}']));
        return leads
            .any(|(_, lead, bare)| {
                ends_with_word(&before, lead) || plain && ends_with_word(&before, bare)
            })
            .then_some(Anchor::Lead);
    }
    (gap.contains(['\n', '|', '\t', ';', ',', '(', '-', '–', '.', '"'])).then_some(Anchor::Cell)
}
