//! Tên người nhận ra vì **cả ô** là một cái tên: ngay sau một nhãn chỉ người
//! (`Người bị kiện:`), sau một từ dẫn (`thuyền trưởng`), hay ở ô liền trước số giấy tờ.
//!
//! Chạy sau [`super::placed_names`], cho những tên mà từ điển không biết hết các chữ:
//! `Cil Víp`, `Chảo Dào Lở`, `than thi diep`. Chỗ đứng càng chắc thì càng ít đòi từ điển.

use super::person::{
    has_apostrophe, label_gap, plain_surname, preceded_by_address_cue, two_token_surname,
};
use std::sync::LazyLock;

use super::placed_names::{
    Left, PHRASE_HEADS, Right, Shapes, end_of_name, is_rare_surname, right_of,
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
    "liên hệ",
    "người nhà",
    "tôi là",
    "em là",
    "mình là",
    "cháu là",
    "bé là",
    "stk",
    "của",
    "họ",
    "tên",
];
/// Lọc nhanh chữ cuối của mọi từ dẫn, của mô-đun này lẫn của [`super::placed_names`].
static LEAD_SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    let last: Vec<String> = LEADS
        .iter()
        .filter_map(|l| l.split(' ').next_back())
        .map(fold)
        .collect();
    let own = Shapes::of(last.iter().map(String::as_str));
    own.and(&super::placed_names::LEAD_SHAPES)
});
/// Từ dẫn mà bỏ dấu, hay ngay cả có dấu, cũng là một từ rất thường: `có`, `chỉ`, `tại`,
/// `châu`. Gõ không dấu thì một mình chúng chưa phải chỗ đứng.
const COMMON_WHEN_PLAIN: &[&str] = &[
    "co", "chi", "chau", "chu", "ba", "ong", "anh", "em", "bac", "di", "cau", "ho", "la", "ten",
    "sinh", "vien", "khach", "cua", "be", "nhan", "cho", "ve", "he",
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

pub(super) fn name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    if head.has_digit || !is_letters(head) || w.get(from + 1)?.has_digit {
        return None;
    }
    // Giữa câu mà chữ trước không phải từ dẫn thì không có chỗ đứng nào cả. Xét trước hết,
    // vì gần như mọi từ của văn xuôi dừng ở đây.
    if from > 0
        && !w[from - 1].has_digit
        && matches!(&doc.text[w[from - 1].end..head.start], " " | "\u{a0}")
        // `gặp a …`, `thuyền a …`: chữ một ký tự không có dạng để lọc.
        && w[from - 1].folded.len() > 1
        && !LEAD_SHAPES.fits(w[from - 1].folded)
    {
        return None;
    }
    // `A-rất Víp`: họ viết tách bằng gạch nối.
    let hyphen = head.folded == "a" && &doc.text[head.end..w[from + 1].start] == "-";
    if !hyphen && !one_space(doc, from + 1) {
        return None;
    }
    let surname = hyphen && matches!(w[from + 1].folded, "rat" | "lang" | "ting")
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
    if (HEADS_OF_A_CALL.contains(&head.folded))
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
            && !opens_a_paper_label(w, to)
            && w[to].name_shaped() == head.name_shaped()
            // `Lưu Đăng Khanh GPLX 380…`: chữ viết tắt mở đầu trường sau.
            && (head.all_caps || !cased || !w[to].all_caps || w[to].raw.chars().count() < 2)
            && (one_space(doc, to) || hyphen && to == from + 1)
            && (by_shape
                || name_token_confidence_folded(w[to].folded, w[to].raw) >= 0.5
                || is_rare_surname(&w[to])
                || has_apostrophe(&w[to])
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
        // `thuyen a phan sy hoi thi alo`, `HUA GIA TUONG LUU CO HEN`.
        while to - from > 2
            && side(doc, to) == Right::Word
            && NEVER_LAST.contains(&w[to - 1].folded)
        {
            to -= 1;
        }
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
        Anchor::Lead if cased => known && syllables && (closed || len >= 3 || !rare),
        // Gõ thường: không có gì ngoài từ điển để nói chữ nào thuộc về tên.
        Anchor::Lead if papers => known && (len >= 3 || all && !rare || spelled),
        Anchor::Lead => {
            known
                && (len >= 3
                    && (all || marker || closed || is_middle_marker(&run[1]))
                    && (closed || !rare || is_middle_marker(&run[1]) && !plain)
                    || closed && spelled)
        }
        Anchor::Cell if cased => known && recorded && syllables,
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
        if passport || address {
            return Right::Papers;
        }
    }
    if gap > 0 && to < doc.words.len() && opens_a_paper_label(doc.words, to) {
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
    text.strip_suffix(word)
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
    if gap == ". " && matches!(prev.folded, "mr" | "ms" | "mrs") {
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
        if label_gap(doc, start).is_some() || LABELS.iter().any(|l| ends_with_word(label, l)) {
            return Some(Anchor::Label);
        }
        return LOOSE_LABELS
            .iter()
            .any(|l| ends_with_word(label, l))
            .then_some(Anchor::LooseLabel);
    }
    if matches!(gap, " " | "\u{a0}" | " (") {
        if super::placed_names::left_of(doc, from, plain) == Some(Left::Introduced)
            && !matches!(doc.words[from - 1].folded, "la" | "cua" | "ho" | "em")
        {
            return Some(Anchor::Lead);
        }
        let lo = floor_boundary(doc.text, start.saturating_sub(24));
        let before = nfc_lower(doc.text[lo..start].trim_end_matches([' ', '(', '\u{a0}']));
        return LEADS
            .iter()
            .any(|l| ends_with_word(&before, l) || plain && ends_with_word(&before, &fold(l)))
            .then_some(Anchor::Lead);
    }
    (gap.contains(['\n', '|', '\t', ';', ',', '(', '-', '–', '.', '"'])).then_some(Anchor::Cell)
}
