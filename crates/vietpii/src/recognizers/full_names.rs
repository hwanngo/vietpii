//! Họ tên đủ ba, bốn chữ gõ **chữ thường**, có dấu hay không.
//!
//! [`super::placed_names`] và [`super::anchored_names`] nhận tên gõ thường nhờ một danh sách
//! từ dẫn ngắn. Người ta gọi nhau bằng nghề, chức vụ, quan hệ, và danh sách ấy không bao giờ
//! đủ: `bạn trịnh yến vui`, `thủ kho nguyễn phan hồng hiếu`, `cử tri hoàng thế tân`. Ở đây
//! có hai đường:
//!
//! - họ rất quen, chữ đệm và tên gọi đều đúng vai trong từ điển thì hình dạng đã đủ;
//! - họ nào cũng được, khi đứng sau một chữ chỉ người ([`ROLES`]) hay một lời gọi
//!   ([`CALLS`]).

use super::anchored_names::{closes, trims_a_connective};
use super::person::{preceded_by_a_landmark, preceded_by_address_cue};
use super::placed_names::{
    Left, Right, WordList, end_of_name, left_of, opens_a_phrase, opens_a_predicate, reads,
};
use super::{Doc, Word, floor_boundary};
use crate::data::{ADMIN_UNITS, is_given_name, is_middle_name};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::fold;
use std::sync::LazyLock;

const SCORE: f32 = 0.45;
const MAX: usize = 4;

/// Quan hệ, nghề nghiệp, chức vụ, vai trong hồ sơ: ngay sau chúng là tên người.
pub(super) const ROLES: &[&str] = &[
    // Xưng hô một chữ gõ không dấu thì quá mơ hồ (`co`, `chi`), nhưng hai chữ thì rõ.
    "của ông",
    "của bà",
    "của anh",
    "của chị",
    "của cô",
    "hộ ông",
    "hộ bà",
    "nhà ông",
    "nhà bà",
    "nhà anh",
    "nhà chị",
    "nhà cô",
    "nhà chú",
    "nhà bạn",
    "và ông",
    "và bà",
    "là ông",
    "là bà",
    "chào anh",
    "chào chị",
    "gửi ông",
    "gửi bà",
    "gửi anh",
    "gửi chị",
    "đất ông",
    "đất bà",
    "hụi ông",
    "hụi bà",
    "chủ đất",
    "bác tài",
    "đón bé",
    "người dùng",
    "người phụ trách",
    "bộ thuế",
    "cô dâu",
    "chú rể",
    "ts",
    "ths",
    "pgs",
    "gs",
    "anh",
    "chị",
    "em",
    "cô",
    "chú",
    "bác",
    "dì",
    "dượng",
    "cậu",
    "mợ",
    "thím",
    "ông",
    "bà",
    "cụ",
    "bé",
    "cháu",
    "thầy",
    "sư thầy",
    "cha",
    "bố",
    "mẹ",
    "vợ",
    "chồng",
    "con gái",
    "con trai",
    "con dâu",
    "con rể",
    "con nuôi",
    "em gái",
    "em trai",
    "em họ",
    "chị gái",
    "chị họ",
    "chị dâu",
    "anh trai",
    "anh họ",
    "anh rể",
    "bố vợ",
    "mẹ vợ",
    "bố chồng",
    "mẹ chồng",
    "ông nội",
    "bà nội",
    "ông ngoại",
    "bà ngoại",
    "cháu nội",
    "cháu ngoại",
    "trưởng nam",
    "bạn",
    "bạn trai",
    "bạn gái",
    "bạn học",
    "cùng phòng",
    "cùng lớp",
    "hàng xóm",
    "đồng nghiệp",
    "sếp",
    "giám đốc",
    "trưởng phòng",
    "phó phòng",
    "nhân viên",
    "chuyên viên",
    "cộng tác viên",
    "kế toán",
    "kế toán trưởng",
    "thủ quỹ",
    "thủ kho",
    "bảo vệ",
    "lễ tân",
    "thư ký",
    "trợ lý",
    "quản lý",
    "quản đốc",
    "giám sát",
    "thu ngân",
    "đầu bếp",
    "bếp trưởng",
    "phục vụ",
    "giúp việc",
    "chủ quán",
    "chủ shop",
    "chủ nhà",
    "chủ trọ",
    "chủ xe",
    "chủ thẻ",
    "thẻ chính",
    "thẻ phụ",
    "chủ tài khoản",
    "chủ hộ",
    "chủ đất",
    "chủ nợ",
    "chủ tịch",
    "chủ nhiệm",
    "bí thư",
    "cán bộ",
    "địa chính",
    "bác sĩ",
    "bác sỹ",
    "bs",
    "y tá",
    "điều dưỡng",
    "hộ lý",
    "dược sĩ",
    "bệnh nhân",
    "người bệnh",
    "sản phụ",
    "nạn nhân",
    "nghi phạm",
    "bị can",
    "bị cáo",
    "đối tượng",
    "nguyên đơn",
    "bị đơn",
    "đương sự",
    "luật sư",
    "thẩm phán",
    "công chứng viên",
    "điều tra viên",
    "nhân chứng",
    "làm chứng",
    "người liên hệ",
    "người nhận",
    "người gửi",
    "người mua",
    "người bán",
    "người thuê",
    "bảo lãnh",
    "người lập",
    "người duyệt",
    "người kiểm",
    "kiểm tra",
    "phụ trách",
    "đại diện",
    "ủy quyền",
    "thụ hưởng",
    "người yêu cầu",
    "người trông coi",
    "người đón tiếp",
    "lao động",
    "công nhân",
    "kỹ sư",
    "kỹ thuật viên",
    "kỹ thuật",
    "thợ",
    "thợ điện",
    "thợ nước",
    "thợ hồ",
    "tài xế",
    "lái xe",
    "phụ xe",
    "shipper",
    "khách",
    "khách hàng",
    "khách thuê",
    "hành khách",
    "học sinh",
    "sinh viên",
    "học viên",
    "thí sinh",
    "phụ huynh",
    "giáo viên",
    "cô giáo",
    "thầy giáo",
    "giảng viên",
    "gia sư",
    "hiệu trưởng",
    "hiệu phó",
    "lớp trưởng",
    "lớp phó",
    "tổ trưởng",
    "tổ phó",
    "đội trưởng",
    "nhóm trưởng",
    "trưởng nhóm",
    "trưởng ban",
    "trưởng thôn",
    "trưởng ấp",
    "ca sĩ",
    "diễn viên",
    "nghệ sĩ",
    "đạo diễn",
    "tác giả",
    "nhà báo",
    "phóng viên",
    "cầu thủ",
    "huấn luyện viên",
    "vận động viên",
    "phi công",
    "tiếp viên",
    "thuyền viên",
    "đồng chí",
    "đ/c",
    "trung sĩ",
    "thượng sĩ",
    "thiếu úy",
    "trung úy",
    "thượng úy",
    "đại úy",
    "thiếu tá",
    "trung tá",
    "thượng tá",
    "đại tá",
    "chiến sĩ",
    "liệt sĩ",
    "thương binh",
    "cử tri",
    "đại biểu",
    "hội viên",
    "thành viên",
    "tổ viên",
    "xã viên",
    "đoàn viên",
    "đảng viên",
    "ứng viên",
    "môi giới",
    "đại lý",
    "cư dân",
    "người nhà",
    "người thân",
    "thân nhân",
    "người mẹ",
    "người cha",
    "osin",
    "vú em",
    "mẹ nuôi",
    "bố nuôi",
    "mẹ kế",
    "cha dượng",
    "hs",
    "sv",
    "hv",
    "gv",
    "nv",
    "kh",
    "bn",
    "tx",
    "ctk",
    "mr",
    "mrs",
    "ms",
    "tên",
    "c",
    "a",
    "tên là",
    "tôi tên",
    "tôi là",
    "em tên",
    "mình tên",
    "con tên",
    "cháu tên",
    "họ tên",
    "và tên",
    "tên con",
    "tên tôi",
    "đứng tên",
    "trên thẻ",
];
/// Lời gọi, việc làm với một người. Sau chúng cũng hay là việc khác, nên chỉ nhận khi cả ba
/// chữ đều đúng vai.
const CALLS: &[&str] = &[
    "tên là",
    "tôi là",
    "em là",
    "mình là",
    "cháu là",
    "con là",
    "gặp",
    "gọi cho",
    "liên hệ",
    "nhờ",
    "gửi",
    "gửi cho",
    "chuyển cho",
    "giao cho",
    "đưa cho",
    "trả cho",
    "cảm ơn",
    "chào",
    "kính gửi",
    "thân gửi",
    "dear",
    "chúc mừng",
    "ký bởi",
    "duyệt bởi",
    "thay mặt",
    "chung với",
    "cùng với",
    "là",
    "của",
    "do",
    "và",
    "với",
    "cho",
    "biết",
    "người",
    "đứng tên",
    "con",
];

/// Họ mà gõ thường, bỏ dấu, theo sau là chữ đệm và tên gọi thì gần như chỉ là tên người.
const PLAIN_HEADS: &[&str] = &["nguyen", "tran", "pham", "huynh", "bui", "hoang", "le"];
/// Gõ không dấu thì các từ dẫn một chữ khác trùng quá nhiều từ thường (`con`, `co`, `chi`).
const CLEAR_WHEN_PLAIN: &[&str] = &["anh", "khach", "thay", "shipper", "sep", "bs", "kh", "c"];
/// Xưng hô và từ nối cũng là một cái họ, nhưng ở đây tên bắt đầu ở chữ sau.
const NEVER_HEADS: &[&str] = &[
    "ong", "ba", "anh", "em", "chi", "co", "bac", "be", "thay", "cau", "me", "bo", "va", "cua",
    "con", "la", "dau", "di", "su", "khong", "vien", "tieu",
];
/// Hai chữ đầu là một từ ghép, dù chữ nào cũng có trong từ điển tên.
const COMPOUNDS: &[&str] = &[
    "hoang thanh",
    "trinh trong",
    "trinh dien",
    "hoang gia",
    "hoang cung",
    "hoang de",
    "hoang hon",
    "hoang toc",
    "hoang phai",
    "hoang viet",
    "hoang hau",
    "hoang tu",
    "vuong quoc",
    "vuong trieu",
    "do dai",
    "doan quoc",
    "doan cong",
    "doan the",
    "doan vien",
    "luu viet",
    "luu thong",
    "luu truc",
    "luu truyen",
    "duong tu",
    "duong truc",
    "duong dai",
    "le tan",
    "le hoi",
    "le nghi",
    "le tet",
    "le truong",
    "tran tuc",
    "tran the",
    "tran thuat",
    "tran trong",
    "truong thanh",
    "truong ton",
    "dang cong",
    "dang vien",
    "dang bo",
    "dang uy",
    "phan tu",
    "phan hoa",
    "phan dan",
    "phan phoi",
    "do thi",
    "ho tich",
    "ho gia",
    "ho phuong",
    "ho tay",
    "dao tao",
    "dao dien",
    "pham loi",
    "pham trong",
    "tran nha",
    "tran thuy",
];
const ACCENTED_HEADS: &[&str] = &[
    "hoàng", "lê", "đỗ", "ngô", "đinh", "đoàn", "trương", "lưu", "tạ", "phan", "dương", "đào",
    "trịnh",
];
/// Chữ đứng trước làm cho `họ` thành phần sau của một từ khác, hoặc cho biết đây là một chỗ.
const NOT_BEFORE: &[&str] = &[
    "o", "tai", "qua", "den", "tren", "duoi", "gan", "goc", "cau", "phu", "vi", "quy", "xam",
    "duong", "pho", "ngo", "hem", "truong", "thcs", "thpt", "trieu", "nha", "vua", "ca", "giai",
    "chuong", "cong", "quan", "p", "q", "tu", "ve", "san", "cho", "ben", "tac", "thuc", "my",
    "duoc", "che", "van", "kim", "an", "ty", "ti", "ngay", "tien", "dai", "nghi", "lien", "tap",
    "bao", "quay", "khoi", "phim", "tuong", "tuyen", "phuong", "xa", "thon", "chua", "benh", "mat",
    "sai", "ho",
];

/// Có trong từ điển tên, nhưng ở vị trí thứ tư giữa câu thì thường là chữ mở đầu phần sau:
/// `tran huy oanh | que phuong bac lieu`, `nguyen minh ninh | thoi gian dong`.
const OPENS_THE_REST: &[&str] = &[
    "que", "nha", "thoi", "tai", "toi", "dai", "tu", "ta", "dung", "bang", "dong", "tiep", "chinh",
    "phien", "thong",
];

struct Phrase {
    last: &'static str,
    /// `last` đã bỏ dấu, để loại nhanh.
    folded: String,
    first: Option<&'static str>,
}

/// Xếp theo `folded`, để [`ends_with`] tìm nhị phân.
fn phrases(list: &[&'static str]) -> Vec<Phrase> {
    let mut phrases: Vec<Phrase> = list
        .iter()
        .map(|p| {
            let mut words = p.rsplitn(2, ' ');
            let last = words.next().unwrap_or(p);
            Phrase {
                last,
                folded: fold(last),
                first: words.next(),
            }
        })
        .collect();
    phrases.sort_by(|a, b| a.folded.cmp(&b.folded));
    phrases
}

static ROLE_PHRASES: LazyLock<Vec<Phrase>> = LazyLock::new(|| phrases(ROLES));
static CALL_PHRASES: LazyLock<Vec<Phrase>> = LazyLock::new(|| phrases(CALLS));
static LEAD_WORDS: LazyLock<WordList> = LazyLock::new(|| {
    WordList::of(
        ROLES
            .iter()
            .chain(CALLS)
            .filter_map(|p| p.rsplit(' ').next().map(fold)),
    )
});
/// Mọi chữ có thể mở đầu một cái tên ở đây. Hầu hết các từ dừng lại ở phép thử này.
static ANY_HEAD: LazyLock<WordList> = LazyLock::new(|| {
    WordList::of(
        crate::data::SURNAMES
            .iter()
            .map(|s| fold(s))
            .filter(|s| !NEVER_HEADS.contains(&s.as_str())),
    )
});
static HEADS: LazyLock<WordList> =
    LazyLock::new(|| WordList::of(PLAIN_HEADS.iter().chain(ACCENTED_HEADS).map(|h| fold(h))));

#[derive(Clone, Copy, PartialEq)]
enum Lead {
    Role,
    Call,
    Nothing,
}

/// Nhãn `label` (đã bỏ dấu) kết thúc bằng một vai viết từ hai chữ trở lên: `tai xe`,
/// `chu the`. Một chữ như `con`, `ban` thì chưa đủ làm nhãn.
pub(super) fn ends_with_a_role(label: &str) -> bool {
    static FOLDED: LazyLock<Vec<String>> = LazyLock::new(|| {
        ROLES
            .iter()
            .filter(|r| r.contains(' '))
            .map(|r| fold(r))
            .collect()
    });
    FOLDED.iter().any(|r| {
        label
            .strip_suffix(r.as_str())
            .is_some_and(|rest| !rest.ends_with(char::is_alphanumeric))
    })
}

/// Từ ngay trước từ `from` là một chữ chỉ người, viết đủ dấu.
pub(super) fn follows_a_role(doc: &Doc<'_>, from: usize) -> bool {
    LEAD_WORDS.may_hold(doc.words[from - 1].folded)
        && &doc.text[doc.words[from - 1].end..doc.words[from].start] == " "
        && ends_with(doc, from - 1, &ROLE_PHRASES, false)
}

fn ends_with(doc: &Doc<'_>, i: usize, list: &[Phrase], plain: bool) -> bool {
    let w = doc.words;
    let from = list.partition_point(|p| p.folded.as_str() < w[i].folded);
    let same = list[from..].iter().take_while(|p| p.folded == w[i].folded);
    { same }.any(|p| {
        reads(&w[i], p.last, plain)
            && p.first.is_none_or(|first| {
                // Nhãn nhiều hơn hai chữ thì hai chữ cuối đã đủ riêng.
                let first = first.rsplit(' ').next().unwrap_or(first);
                i > 0 && reads(&w[i - 1], first, plain)
            })
    })
}

pub(super) fn name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    // `HOM QUA TOI NHA CO DIEP LAN NGUYEN O SO 18`, `HỨA MỸ LAM ĐI THĂM CON`: cả câu viết hoa
    // thì chữ hoa không nói gì, đọc như gõ thường.
    let shouted = head.all_caps
        && (from > 0 && w[from - 1].all_caps && &doc.text[w[from - 1].end..head.start] == " "
            || (from + 1..=from + MAX).all(|k| {
                w.get(k)
                    .is_some_and(|x| x.all_caps && &doc.text[w[k - 1].end..x.start] == " ")
            }));
    let same_case = |x: &Word<'_>| {
        if shouted {
            x.all_caps
        } else {
            !x.name_shaped()
        }
    };
    if head.has_digit
        || !same_case(head)
        || !(2..=6).contains(&head.folded.len())
        || !ANY_HEAD.may_hold(head.folded)
        || NEVER_HEADS.contains(&head.folded)
    {
        return None;
    }
    let gap = from
        .checked_sub(1)
        .map_or("\n", |i| &doc.text[w[i].end..head.start]);
    let near_words = matches!(gap, " " | "\u{a0}" | ": " | ":")
        || gap == ". "
            && from > 0
            && matches!(w[from - 1].folded, "ts" | "ths" | "pgs" | "gs" | "bs");
    let could_lead = near_words && from > 0 && LEAD_WORDS.may_hold(w[from - 1].folded);
    if !could_lead && !HEADS.may_hold(head.folded) {
        return None;
    }
    let near = floor_boundary(doc.text, head.start.saturating_sub(60))
        ..floor_boundary(doc.text, doc.text.len().min(head.end + 60));
    // `hôm qua khách tran my linh có tới`: câu đủ dấu mà ba chữ liền nhau không chữ nào có dấu.
    let bare = |i: usize| w.get(i).is_some_and(|x| x.raw.is_ascii());
    let all_plain = doc.text[near].is_ascii();
    let mixed = !all_plain && (from..from + 3).all(bare);
    let plain = all_plain || mixed;
    let bar = if plain { 0.5 } else { 1.0 };
    if head.surname_confidence() < bar {
        return None;
    }

    let mut to = from + 1;
    while to < w.len()
        && to - from < MAX
        && !w[to].has_digit
        && same_case(&w[to])
        && &doc.text[w[to - 1].end..w[to].start] == " "
        && (!mixed || w[to].raw.is_ascii())
        && w[to].name_confidence() >= bar
    {
        to += 1;
    }
    to = end_of_name(doc, from, to, plain);
    to = trims_a_connective(doc, from, to);
    // `nguyen van hung co toi`, `tran my linh da ky`: chữ cuối không phải tên gọi.
    while to - from > 3
        && (!is_given_name(w[to - 1].folded)
            || closes(doc, to) == Right::Word && OPENS_THE_REST.contains(&w[to - 1].folded))
    {
        to -= 1;
    }
    let len = to - from;
    let run = &w[from..to];
    let closed =
        closes(doc, to) != Right::Word || plain && opens_a_predicate(doc, to) || mixed && !bare(to);
    let typical = len >= 3
        && run[1..len - 1]
            .iter()
            .all(|x| is_middle_name(x.folded) || is_given_name(x.folded))
        && is_middle_name(run[1].folded)
        && is_given_name(run[len - 1].folded);

    let lead = if !could_lead {
        Lead::Nothing
    } else if ends_with(doc, from - 1, &ROLE_PHRASES, plain) {
        Lead::Role
    } else if ends_with(doc, from - 1, &CALL_PHRASES, plain) {
        Lead::Call
    } else {
        Lead::Nothing
    };
    let known_head = if plain {
        PLAIN_HEADS.contains(&head.folded)
    } else {
        ACCENTED_HEADS.iter().any(|h| reads(head, h, false))
    };
    // Bỏ dấu rồi thì chỉ một cụm hai chữ như `thu kho`, `tai xe` còn rõ là nói về người.
    let clear = !plain
        || CLEAR_WHEN_PLAIN.contains(&w[from.max(1) - 1].folded)
        || from >= 2
            && ROLE_PHRASES.iter().any(|p| {
                p.first.is_some_and(|first| {
                    let first = first.rsplit(' ').next().unwrap_or(first);
                    reads(&w[from - 1], p.last, true) && reads(&w[from - 2], first, true)
                })
            });
    let enough = match lead {
        _ if plain && !known_head => {
            // `toi ten la duong quoc trung`: sau `tên` chỉ có thể là tên.
            let naming = from >= 2
                && [&w[from - 1], &w[from - 2]]
                    .iter()
                    .any(|x| x.folded == "ten");
            lead == Lead::Role && typical && clear && (closed || naming || run[1].folded == "thi")
        }
        Lead::Role if plain && !clear => typical && stands_alone(doc, from, gap, plain),
        Lead::Call if plain => typical,
        Lead::Role => {
            len >= 3 && (typical || closed || known_head)
                || len == 2 && closed && known_head && is_given_name(run[1].folded)
        }
        Lead::Call => typical || len >= 3 && closed && known_head,
        Lead::Nothing => typical && known_head && stands_alone(doc, from, gap, plain),
    };
    if !enough {
        return None;
    }
    let folded = &doc.norm.text()[head.nstart..run[len - 1].nend];
    let opening = format!("{} {}", head.folded, run[1].folded);
    if ADMIN_UNITS.contains(folded)
        || opens_a_phrase(head.folded, run[1].folded)
        || COMPOUNDS.contains(&opening.as_str())
        || run[1].folded == "phu" && run.get(2).is_some_and(|x| x.folded == "lieu")
        // `ban nguyen minh duc`: gõ không dấu thì `bạn` giống `bản`, nhưng không bản làng nào
        // mang đủ họ tên một người.
        || preceded_by_address_cue(doc, run).is_some()
            // Tương tự `lop truong tran my linh`: vai ấy viết hai chữ, không phải `trường`.
            && !(lead == Lead::Role
                && typical
                && matches!(w[from - 1].folded, "ban" | "truong"))
        || preceded_by_a_landmark(doc, run)
    {
        return None;
    }
    let span = head.start..run[len - 1].end;
    let f = Finding::new(
        Entity::Person,
        span.clone(),
        SCORE,
        &doc.text[span],
        "person-rules",
    )
    .note(match lead {
        Lead::Nothing => "gõ thường, đủ họ, đệm và tên đúng vai trong từ điển",
        _ => "gõ thường, đứng ngay sau một chữ chỉ người",
    });
    Some((to, f))
}

/// Không có từ dẫn: loại những chỗ mà cùng ba chữ ấy là tên đường, tên trường, hay nửa sau
/// của một từ khác.
fn stands_alone(doc: &Doc<'_>, from: usize, gap: &str, plain: bool) -> bool {
    let Some(prev) = from.checked_sub(1).map(|i| &doc.words[i]) else {
        return true;
    };
    if !matches!(gap, " " | "\u{a0}" | "/") {
        return true;
    }
    if prev.has_digit {
        // `p2 phan viet lam` là giường, phòng; `154 nguyen van linh` là số nhà.
        return prev.raw.starts_with(|c: char| c.is_alphabetic())
            || left_of(doc, from, plain) == Some(Left::Field);
    }
    !NOT_BEFORE.contains(&prev.folded)
}

#[cfg(test)]
mod tests {
    use crate::{Engine, Entity};

    fn people(text: &str) -> Vec<String> {
        Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| f.entity == Entity::Person)
            .map(|f| f.text)
            .collect()
    }

    #[test]
    fn a_role_word_introduces_a_lowercase_name() {
        for (text, name) in [
            (
                "con ở tạm nhà bạn trịnh yến ngọc ở quận 3",
                "trịnh yến ngọc",
            ),
            (
                "thu kho nguyen phan hong hieu ky nhan 12 thung",
                "nguyen phan hong hieu",
            ),
            (
                "cử tri hoàng thế tân đề nghị nâng cấp đường",
                "hoàng thế tân",
            ),
            (
                "chuc mung ban nguyen kim nhi da trung tuyen",
                "nguyen kim nhi",
            ),
        ] {
            assert_eq!(people(text), [name], "{text}");
        }
    }

    #[test]
    fn a_typical_full_name_needs_no_role_word() {
        assert_eq!(
            people("nguyen thien bach 6.320.000 vnd"),
            ["nguyen thien bach"]
        );
        assert_eq!(people("p2 pham viet lam vao luc 19 gio"), ["pham viet lam"]);
    }

    #[test]
    fn streets_schools_and_plain_words_stay_out() {
        for text in [
            "xe chay qua tran quoc thao roi re phai",
            "truong nguyen van troi khai giang",
            "nguyen nhan chinh la do troi mua",
            "phu huynh hoc sinh lop 3 di hop",
            "pham vi cong viec thay doi",
        ] {
            assert!(people(text).is_empty(), "{text}: {:?}", people(text));
        }
    }
}
