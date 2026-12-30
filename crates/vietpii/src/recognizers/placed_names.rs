//! Tên người nhận ra nhờ **chỗ đứng**: sau từ dẫn (`khách`, `tài xế`), hay ở đầu một ô mà
//! ô kế tiếp là số giấy tờ, số điện thoại, ngày sinh.
//!
//! Dành cho hai nhóm mà [`super::person`] bỏ qua vì hình dạng chưa đủ làm bằng chứng: tên gõ
//! thường, và tên mang một họ trùng từ thường (`Đồng`, `Quản`, `Công`, `Văn`). Tên đường và
//! tên tỉnh cũng có hình dạng ấy, nên không có chỗ đứng thì không nhận.

use super::person::{MAX_TOKENS, plain_surname, preceded_by_address_cue, score_run};
use super::{Doc, Word, floor_boundary};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::{accented_key, fold, folds_to, has_accented_key};
use std::sync::LazyLock;

const RARE_SCORE: f32 = 0.50;

/// Từ đứng ngay trước một tên người.
const INTRODUCERS: &[&str] = &[
    "tên", "là", "bà", "ông", "em", "anh", "chị", "cô", "chú", "bác", "dì", "cậu", "khách", "của",
    "gặp", "bé", "hộ", "cháu", "gvcn", "user", "kh", "bn", "guest", "mr", "mrs", "ms", "thợ",
];
/// Như trên, nhưng chữ cuối đứng một mình thì chưa đủ (`xe`, `nhà`, `chính`).
const INTRODUCING_PAIRS: &[(&str, &str)] = &[
    ("tài", "xế"),
    ("lái", "xe"),
    ("chủ", "xe"),
    ("chủ", "nhà"),
    ("thẻ", "chính"),
    ("thẻ", "phụ"),
    ("chủ", "hụi"),
    ("chủ", "nuôi"),
    ("người", "lái"),
    ("người", "nhận"),
    ("người", "gửi"),
    ("người", "khai"),
    ("luật", "sư"),
    ("bác", "sĩ"),
    ("bệnh", "nhân"),
    ("nạn", "nhân"),
    ("học", "sinh"),
    ("thí", "sinh"),
    ("sinh", "viên"),
    ("hành", "khách"),
    ("định", "viên"),
    ("giao", "viên"),
    ("giáo", "viên"),
    ("nhân", "viên"),
    ("địa", "chính"),
    ("ruột", "thịt"),
    ("em", "ruột"),
    ("anh", "ruột"),
    ("chị", "ruột"),
    ("ông", "nội"),
    ("bà", "nội"),
    ("ông", "ngoại"),
    ("bà", "ngoại"),
    ("tham", "chiếu"),
    ("chứng", "kiến"),
    ("liên", "hệ"),
    ("bỏ", "xa"),
    ("trưởng", "thôn"),
    ("điều", "dưỡng"),
    ("bị", "cáo"),
    ("bị", "can"),
    ("nguyên", "đơn"),
    ("bị", "đơn"),
    ("con", "gái"),
    ("con", "trai"),
    ("gia", "sư"),
    ("cọc", "cho"),
    ("bưu", "tá"),
    ("họ", "tên"),
];
/// Tên trường đứng ngay sau ô tên.
const NEXT_FIELDS: &[&str] = &[
    "nữ", "nu", "sn", "ns", "sđt", "sdt", "đt", "dt", "cccd", "cmnd", "cmt", "mst", "gplx", "stk",
    "sbd", "bhxh", "bhyt", "tel", "dob",
];
/// Hai chữ đầu là một cụm quen, dù từng chữ đều có trong từ điển tên.
const PHRASE_HEADS: &[&str] = &[
    "dang ky",
    "truong phong",
    "truong ban",
    "truong hop",
    "truong hoc",
    "dinh danh",
    "dinh vi",
    "dinh ky",
    "ma dinh",
    "cong chung",
    "to truong",
    "pham nhan",
    "ta thanh",
    "ban an",
    "son bao",
    "tong tien",
    "dinh dang",
    "dinh co",
    "ho dan",
    "duong dan",
    "le phi",
    "ma so",
    "ma bao",
    "ma nha",
    "ma hang",
    "ma khach",
    "ho chieu",
    "ho so",
    "ho kinh",
    "ho khau",
    "han su",
    "lien he",
    "vi tri",
    "to khai",
    "cong ty",
    "cong an",
    "cong nhan",
    "cong tac",
    "cong trinh",
    "cong doan",
    "van phong",
    "van ban",
    "van tai",
    "van don",
    "van hanh",
    "quan ly",
    "quan tri",
    "quang cao",
    "ban giao",
    "ban hang",
    "ban than",
    "dong y",
    "dong phuc",
    "dong hoc",
    "dong ho",
    "dong nai",
    "dong thap",
    "lai xe",
    "luu y",
    "phan anh",
    "phan quyen",
    "phan cong",
    "ong ba",
    "cao dang",
    "cao hon",
    "tu van",
    "tra loi",
    "tra lai",
    "vo chong",
    "do di",
    "do la",
    "duong day",
    "ba con",
    "ma thi",
    "mai em",
    "nguyen nhan",
    "hinh nhu",
    "can cu",
    "trang thai",
    "giao hang",
    "giao dich",
    "hang hoa",
    "thi truong",
    "chi phi",
];

/// Một từ trong các danh sách trên, tính sẵn dạng bỏ dấu để so mà không cấp phát.
struct Term {
    folded: String,
    key: String,
}

fn term(word: &str) -> Term {
    Term {
        folded: fold(word),
        key: accented_key(word),
    }
}

impl Term {
    fn is(&self, word: &Word<'_>, plain: bool) -> bool {
        self.folded == word.folded
            && (plain && word.raw.is_ascii() || has_accented_key(word.raw, &self.key))
    }
}

static LEADS: LazyLock<Vec<Term>> = LazyLock::new(|| INTRODUCERS.iter().map(|w| term(w)).collect());
static LEAD_PAIRS: LazyLock<Vec<(Term, Term)>> = LazyLock::new(|| {
    INTRODUCING_PAIRS
        .iter()
        .map(|(a, b)| (term(a), term(b)))
        .collect()
});
static FIELDS: LazyLock<Vec<Term>> =
    LazyLock::new(|| NEXT_FIELDS.iter().map(|w| term(w)).collect());
/// Sắp theo dạng bỏ dấu.
static RARE: LazyLock<Vec<Term>> = LazyLock::new(|| {
    let mut rare: Vec<Term> = crate::data::ambiguous_surnames().map(term).collect();
    rare.sort_by(|a, b| a.folded.cmp(&b.folded));
    rare
});

static RARE_WORDS: LazyLock<WordList> =
    LazyLock::new(|| WordList::of(RARE.iter().map(|t| t.folded.clone())));

/// Hai chữ cái đầu và độ dài của các từ trong một danh sách. Hỏi trước, để phần lớn từ
/// thường ra về mà không phải tra từ điển.
pub(super) struct Shapes([u32; 26 * 8]);

impl Shapes {
    fn slot(word: &str) -> Option<(usize, u32)> {
        match word.as_bytes() {
            [a @ b'a'..=b'z', b @ b'a'..=b'z', ..] => Some((
                usize::from(a - b'a') * 8 + word.len().min(7),
                1 << (b - b'a'),
            )),
            _ => None,
        }
    }

    pub(super) fn of<'a>(words: impl Iterator<Item = &'a str>) -> Self {
        let mut shapes = [0; 26 * 8];
        for (slot, bit) in words.filter_map(Self::slot) {
            shapes[slot] |= bit;
        }
        Self(shapes)
    }

    pub(super) fn fits(&self, word: &str) -> bool {
        Self::slot(word).is_some_and(|(slot, bit)| self.0[slot] & bit != 0)
    }
}

/// Một danh sách từ đã bỏ dấu, và một bảng bit để loại nhanh từ không có trong đó.
pub(super) struct WordList {
    bits: [u64; 128],
    words: Vec<String>,
}

impl WordList {
    pub(super) fn of(words: impl Iterator<Item = String>) -> Self {
        let words: Vec<String> = words.collect();
        let mut bits = [0; 128];
        for word in &words {
            let (slot, bit) = Self::slot(word);
            bits[slot] |= bit;
        }
        Self { bits, words }
    }

    fn slot(word: &str) -> (usize, u64) {
        let key = word.bytes().fold(0u64, |key, b| {
            (key ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let at = key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 51;
        ((at >> 6) as usize, 1 << (at & 63))
    }

    pub(super) fn words(&self) -> impl Iterator<Item = &String> {
        self.words.iter()
    }

    /// `false` là chắc chắn không có. `true` thì vẫn phải so chữ.
    pub(super) fn may_hold(&self, folded: &str) -> bool {
        let (slot, bit) = Self::slot(folded);
        self.bits[slot] & bit != 0
    }
}

static SURNAME_SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    Shapes::of(
        crate::data::SURNAMES
            .iter()
            .map(|s| &**s)
            .chain(RARE.iter().map(|t| &*t.folded)),
    )
});
/// Chữ cuối của mọi từ dẫn.
pub(super) static LEAD_WORDS: LazyLock<WordList> = LazyLock::new(|| {
    WordList::of(
        LEADS
            .iter()
            .chain(LEAD_PAIRS.iter().map(|(_, t)| t))
            .map(|t| t.folded.clone()),
    )
});

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Left {
    Introduced,
    Field,
    /// `Họ tên:` hay đầu dòng.
    Opening,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Right {
    /// Một số dài như số giấy tờ hay số điện thoại, hoặc một ngày.
    Papers,
    /// Số ngắn hơn, hay tên của trường kế tiếp.
    Record,
    Boundary,
    Word,
}

pub(super) fn add(doc: &Doc<'_>, first: usize, out: &mut Vec<Finding>) {
    let known = first..out.len();
    let (surnames, leads) = (&*SURNAME_SHAPES, &*LEAD_WORDS);
    let mut from = 0;
    while from < doc.words.len() {
        let next = from + 1;
        // Giữa câu mà chữ trước không phải từ dẫn thì không có chỗ đứng nào cả. Gần như mọi
        // từ của văn xuôi là thế, nên hỏi một lần cho cả các luật cần chỗ đứng. Danh sách
        // từ dẫn của `anchored_names` gồm cả danh sách ở đây.
        let adrift = from > 0 && {
            let prev = &doc.words[from - 1];
            !prev.has_digit
                && &doc.text[prev.end..doc.words[from].start] == " "
                && !super::anchored_names::LEAD_WORDS.may_hold(prev.folded)
        };
        let placed = |at: &dyn Fn() -> Option<(usize, Finding)>| (!adrift).then(at).flatten();
        let found = royal_name_at(doc, from)
            .or_else(|| placed(&|| name_at(doc, from, surnames, leads)))
            .or_else(|| placed(&|| super::anchored_names::introduced_name_at(doc, from)))
            .or_else(|| super::anchored_names::lowercase_name_at(doc, from))
            .or_else(|| super::full_names::name_at(doc, from))
            .or_else(|| placed(&|| cell_name_at(doc, from)))
            .or_else(|| woman_name_at(doc, from))
            .or_else(|| told_name_at(doc, from))
            .or_else(|| sibling_name_at(doc, from));
        from = match found {
            Some((to, finding)) => {
                // Đã có một kết quả bao trọn chỗ này thì thôi.
                let covered = out[known.clone()]
                    .iter()
                    .skip(out[known.clone()].partition_point(|f| f.end < finding.end))
                    .take(2)
                    .any(|f| {
                        f.start <= finding.start
                            && f.score >= crate::DEFAULT_THRESHOLD
                            && f.entity == Entity::Person
                    });
                if !covered {
                    out.push(finding);
                }
                to
            }
            None => next,
        };
    }
}

/// `Công Tằng Tôn Nữ Tú Lành`, `công huyền tôn nữ minh na`: bốn chữ đầu tự chúng đã đủ.
fn royal_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    if w[from].folded != "cong"
        || !matches!(w.get(from + 1)?.folded, "tang" | "huyen")
        || w.get(from + 2)?.folded != "ton"
        || w.get(from + 3)?.folded != "nu"
    {
        return None;
    }
    let mut to = from + 4;
    while to < w.len()
        && to - from < 7
        && !w[to].has_digit
        && one_space_between(doc, to)
        && w[to].name_shaped() == w[from].name_shaped()
        && (w[to].name_confidence() >= 0.5
            || to - from == 5 && w[to].name_shaped() && crate::data::is_viet_syllable(w[to].folded))
        // `công tằng tôn nữ trúc thương nguyễn nghi`: sang tên người khác.
        && !(to - from >= 5
            && plain_surname(w, to)
            && w.get(to + 1).is_some_and(|x| {
                one_space_between(doc, to + 1) && x.name_shaped() == w[to].name_shaped()
            }))
    {
        to += 1;
    }
    let to = end_of_name(doc, from, to, false);
    (to - from >= 5).then(|| (to, whole_name(doc, from, to, "họ tước của hoàng tộc")))
}

fn whole_name(doc: &Doc<'_>, from: usize, to: usize, note: &str) -> Finding {
    let span = doc.words[from].start..doc.words[to - 1].end;
    Finding::new(
        Entity::Person,
        span.clone(),
        RARE_SCORE,
        &doc.text[span],
        "person-rules",
    )
    .note(note.to_string())
}

/// `phrase` là đúng hai chữ `a b`.
pub(super) fn is_pair(phrase: &str, a: &str, b: &str) -> bool {
    phrase.len() == a.len() + 1 + b.len()
        && phrase
            .strip_prefix(a)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|rest| rest == b)
}

/// Hai chữ đầu, đã bỏ dấu, là một cụm trong [`PHRASE_HEADS`].
pub(super) fn opens_a_phrase(first: &str, second: &str) -> bool {
    PHRASE_HEADS.iter().any(|p| is_pair(p, first, second))
}

/// Hai chữ đầu là một cụm quen, xét trên chữ trần.
pub(crate) fn opens_with_a_common_pair(first: &str, second: &str) -> bool {
    opens_a_phrase(&fold(first), &fold(second))
}

/// `khai sinh cho em gái Phương Thảo Nguyên`: sau một từ chỉ người thân, ba bốn chữ viết hoa đều hay
/// dùng để đặt tên, dù chữ đầu không phải một cái họ quen.
fn sibling_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    if !w[from].name_shaped()
        || from < 2
        || !matches!(w[from - 1].folded, "gai" | "trai" | "ruot" | "re" | "dau")
        || !matches!(w[from - 2].folded, "em" | "con" | "anh" | "chi" | "chau")
        || !one_space_between(doc, from)
    {
        return None;
    }
    let mut to = from + 1;
    while to < w.len()
        && to - from < 5
        && w[to].name_shaped()
        && !w[to].has_digit
        && one_space_between(doc, to)
    {
        to += 1;
    }
    let run = &w[from..to];
    ((3..=4).contains(&run.len())
        && run.iter().all(|x| x.name_confidence() >= 0.5)
        && crate::data::is_given_name(run[run.len() - 1].folded))
    .then(|| (to, whole_name(doc, from, to, "đứng sau từ chỉ người thân")))
}

/// `em trai ten dang khoi vi`, `em la vo nhat minh thu,`: gõ không dấu, đứng sau lời xưng tên. Họ
/// nào cũng trùng một từ thường, nên phải đủ họ, đệm, tên và đúng vai cả ba.
fn told_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    const SPEAKERS: &[&str] = &["em", "toi", "minh", "chau", "con", "anh", "chi"];
    /// Xưng hô và từ trao nhận: cũng trùng từ thường, nên sau tên phải hết ý.
    const CALLS: &[&str] = &[
        "anh", "chi", "bs", "ong", "ba", "bac", "chu", "khach", "cho", "sep", "cua",
    ];
    /// `anh van dang lam`, `cho cao hon`: họ mà gõ không dấu là chữ của câu.
    const COMMON_HEADS: &[&str] = &[
        "chi", "anh", "em", "van", "co", "da", "dang", "ho", "cao", "ma", "chu", "do", "ta", "thi",
        "ong", "ba", "con", "di", "se", "tu", "ve", "cong", "la", "y", "khong", "cho",
    ];
    /// Tiếng đệm cuối câu.
    const PARTICLES: &[&str] = &[
        "a", "nhe", "nha", "nhen", "oi", "voi", "nua", "ah", "nho", "di",
    ];
    let w = doc.words;
    let head = &w[from];
    if head.has_digit || head.name_shaped() || !head.raw.is_ascii() {
        return None;
    }
    let prev = &w[from.checked_sub(1)?];
    let named = prev.raw == "ten";
    let told = prev.raw == "la"
        && from > 1
        && (SPEAKERS.contains(&w[from - 2].raw) || w[from - 2].raw == "ten");
    let called = CALLS.contains(&prev.raw);
    if !(named || told || called)
        || called && COMMON_HEADS.contains(&head.raw)
        || head.raw == "la"
        || !one_space_between(doc, from)
    {
        return None;
    }
    let double = super::person::two_token_surname(w, from);
    if !double && head.surname_confidence() < 0.5 && !is_rare_surname(head) {
        return None;
    }
    let mut to = from + 1;
    while to < w.len()
        && to - from < MAX_TOKENS
        && !w[to].has_digit
        && !w[to].name_shaped()
        && w[to].raw.is_ascii()
        && one_space_between(doc, to)
        && (w[to].name_confidence() >= 0.5 || double && to == from + 1)
    {
        to += 1;
    }
    let to = end_of_name(doc, from, to, true);
    let to = to
        - usize::from(
            to - from > 3
                && !double
                && (w[to - 1].raw == "em" || PARTICLES.contains(&w[to - 1].raw)),
        );
    let len = to - from;
    let run = &w[from..to];
    if len < 3
        || super::anchored_names::closes(doc, to) == Right::Word
            && !(named && len <= 4)
            && !w.get(to).is_some_and(|x| PARTICLES.contains(&x.raw))
            && !opens_a_predicate(doc, to)
        // Sau `ten` thì một trong hai vai là đủ.
        || {
            let given = crate::data::is_given_name(run[len - 1].folded);
            let middle = double || crate::data::is_middle_name(run[1].folded);
            !(given && middle || named && (given || middle))
        }
        || opens_a_phrase(head.folded, run[1].folded)
        || super::person::opens_with_a_common_word(run)
        || run
            .windows(2)
            .any(|p| opens_with_a_common_pair(p[0].folded, p[1].folded))
        // Phân hữu cơ, chứ `phan huu` một mình thì thường là họ và đệm.
        || run[0].folded == "phan" && run[1].folded == "huu" && run[2].folded == "co"
        || preceded_by_address_cue(doc, run).is_some()
    {
        return None;
    }
    Some((
        to,
        whole_name(doc, from, to, "gõ không dấu, đứng sau lời xưng tên"),
    ))
}

/// `cao thi ut hien`, `toi ten giap thi ngoc ly`: gõ không dấu, sau họ là `thi`. Đủ bốn chữ thì
/// hiếm khi là gì khác, ba chữ thì phải đứng ngay sau `ten`.
fn woman_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    if w.get(from + 1)?.raw != "thi"
        || head.has_digit
        || head.name_shaped()
        || !head.raw.is_ascii()
        || !(head.surname_confidence() >= 0.5 || is_rare_surname(head))
    {
        return None;
    }
    let mut to = from + 2;
    while to < w.len()
        && to - from < 4
        && !w[to].has_digit
        && !w[to].name_shaped()
        && w[to].raw.is_ascii()
        && one_space_between(doc, to)
        && w[to].name_confidence() >= 0.5
    {
        to += 1;
    }
    let to = end_of_name(doc, from, to, true);
    let named = from > 0 && w[from - 1].folded == "ten";
    let len = to - from;
    // `huy 1 ma thi lam sao`, `dat o tai do thi thoi han`: phải hết tên ở đó, hoặc sang vị ngữ.
    let ends = super::anchored_names::closes(doc, to) != Right::Word
        || opens_a_predicate(doc, to)
        // `ck cho ngo thi bich hang 500k`.
        || w.get(to).is_some_and(|x| x.has_digit);
    if !one_space_between(doc, from + 1)
        || !named && (!ends || matches!(head.folded, "ma" | "do" | "ky"))
        || len < if named { 3 } else { 4 }
        || !crate::data::is_given_name(w[to - 1].folded)
        || preceded_by_address_cue(doc, &w[from..to]).is_some()
    {
        return None;
    }
    Some((
        to,
        whole_name(doc, from, to, "gõ không dấu, có `thi` sau họ"),
    ))
}

/// `- cao thị hà: chưa có`, `| lý trung huy | kỹ thuật |`, `Quản Trúc Ân⏎MST …`: cả ô hay cả mục
/// là đủ họ, đệm, tên, chữ nào cũng đúng vai trong từ điển.
fn cell_name_at(doc: &Doc<'_>, from: usize) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    if head.has_digit || head.all_caps || !(2..=6).contains(&head.folded.len()) {
        return None;
    }
    let before = match from.checked_sub(1) {
        None => "\n",
        Some(i) => &doc.text[w[i].end..head.start],
    };
    let item = before.contains(['\n', '|', '\t'])
        || from > 0 && w[from - 1].has_digit && matches!(before, ") " | "/ " | ". " | ": " | " – ");
    if !item {
        return None;
    }
    // `- hồng ngọc mai: 3 bó`: họ hiếm mà gõ thường thì giống tên hoa, tên hàng.
    let surname = head.surname_confidence() >= 1.0;
    if !(surname && head.name_shaped()) && is_rare_surname(head) != head.name_shaped()
        || !surname && !head.name_shaped()
    {
        return None;
    }
    let mut to = from + 1;
    while to < w.len()
        && to - from < MAX_TOKENS
        && !w[to].has_digit
        && !w[to].all_caps
        && w[to].name_shaped() == head.name_shaped()
        && one_space_between(doc, to)
        && w[to].name_confidence() >= 1.0
    {
        to += 1;
    }
    let len = to - from;
    let rest = &doc.text[w[to - 1].end..];
    let closed = rest.is_empty()
        || ["\n", "\r", ":", " |", "|", "\t", " (", " - ", " – "]
            .iter()
            .any(|c| rest.starts_with(c))
        // `Lục Quốc Tín, 127, thôn …`, `Đồng Anh Quyền 0522160389`.
        || w.get(to).is_some_and(|x| {
            x.has_digit && matches!(&doc.text[w[to - 1].end..x.start], " " | ", ")
        });
    let run = &w[from..to];
    let accented = run.iter().filter(|x| !x.raw.is_ascii()).count();
    if len < 3
        || !closed
        // Chữ không dấu thì từ điển nào cũng khớp.
        || accented == 0
        || !crate::data::is_middle_name(run[1].folded)
        || !crate::data::is_given_name(run[len - 1].folded)
        || opens_a_phrase(head.folded, run[1].folded)
        || super::person::opens_with_a_common_word(run)
        || preceded_by_address_cue(doc, run).is_some()
        || crate::data::ADMIN_UNITS.contains(&doc.norm.text()[head.nstart..run[len - 1].nend])
    {
        return None;
    }
    Some((to, whole_name(doc, from, to, "cả ô là họ, đệm và tên")))
}

fn name_at(
    doc: &Doc<'_>,
    from: usize,
    surnames: &Shapes,
    leads: &WordList,
) -> Option<(usize, Finding)> {
    let w = doc.words;
    let head = &w[from];
    if head.has_digit || !(2..=6).contains(&head.folded.len()) || !surnames.fits(head.folded) {
        return None;
    }
    // Tên cần ít nhất hai chữ liền nhau.
    let next = w.get(from + 1)?;
    if next.has_digit || !one_space_between(doc, from + 1) {
        return None;
    }
    // Giữa câu mà chữ trước không phải từ dẫn thì không có chỗ đứng nào cả.
    if from > 0
        && !doc.words[from - 1].has_digit
        && matches!(&doc.text[doc.words[from - 1].end..head.start], " ")
        && !leads.may_hold(doc.words[from - 1].folded)
    {
        return None;
    }
    if next.name_confidence() < 0.5 {
        return None;
    }
    // Trong câu viết hoa toàn bộ, chữ hoa cũng không chỉ ra chỗ tên bắt đầu.
    let shouted =
        head.all_caps && from > 0 && doc.words[from - 1].all_caps && one_space_between(doc, from);
    let lower = !head.name_shaped() || shouted;
    let common = plain_surname(w, from);
    let surname = common || head.surname_confidence() >= 0.5;
    let rare = !surname && is_rare_surname(head);
    // Tên viết hoa mang họ quen thuộc là việc của `person`.
    if !rare && (!surname || !lower) {
        return None;
    }
    // Văn bản quanh đó không có dấu nào thì `tran` mới được đọc là `trần`.
    let near = floor_boundary(doc.text, head.start.saturating_sub(60))
        ..floor_boundary(doc.text, doc.text.len().min(head.end + 60));
    let plain_text = doc.text[near].is_ascii();
    let bar = if plain_text { 0.5 } else { 1.0 };
    let left = left_of(doc, from, plain_text)?;
    // `lien he ba pham bich loan`: tên bắt đầu sau từ dẫn, dù `ba` cũng có trong từ điển.
    if leads.may_hold(head.folded)
        && LEADS.iter().any(|t| t.is(head, plain_text))
        && w.get(from + 1)
            .is_some_and(|n| n.surname_confidence() >= 0.5)
    {
        return None;
    }
    if !plain_text
        && head.raw.is_ascii()
        && (rare || head.surname_confidence() < 1.0)
        && !RARE
            .iter()
            .any(|t| t.folded == head.folded && has_accented_key(head.raw, &t.key))
    {
        return None;
    }
    // `Công Tằng Tôn Nữ Tú Lành`, `Công Huyền Tôn Nữ Minh Na`: họ tước của hoàng tộc.
    let royal = head.folded == "cong"
        && w.get(from + 1)
            .is_some_and(|n| matches!(n.folded, "tang" | "huyen"));
    let longest = if royal { MAX_TOKENS + 2 } else { MAX_TOKENS };
    let mut to = from + 1;
    while to < w.len()
        && to - from < longest
        && !w[to].has_digit
        && w[to].name_shaped() == head.name_shaped()
        && one_space_between(doc, to)
        && w[to].name_confidence() >= bar
    {
        to += 1;
    }
    to = end_of_name(doc, from, to, plain_text);
    // Chữ cuối ngoài từ điển, khi sau nó hết ô: `nguyễn thị nhưr,`.
    if to - from >= 2
        && to < w.len()
        && to - from < longest
        && !w[to].has_digit
        && w[to].name_shaped() == head.name_shaped()
        && one_space_between(doc, to)
        && (plain_text || !w[to].raw.is_ascii())
        && crate::data::is_viet_syllable(w[to].folded)
        && matches!(right_of(doc, to + 1), Right::Record | Right::Papers)
    {
        to += 1;
    }
    to = end_of_name(doc, from, to, plain_text);
    let (len, right) = (to - from, right_of(doc, to));
    // `cố định` gõ không dấu.
    if plain_text && head.folded == "dinh" && from > 0 && w[from - 1].folded == "co" {
        return None;
    }
    if (plain_text || rare) && opens_a_phrase(head.folded, next.folded) {
        return None;
    }
    let sure = !plain_text && !rare;
    let written = !plain_text && !lower;
    let enough = match (left, right) {
        // Không dấu và viết thường thì `ho dan`, `la tinh` cũng qua được, nên phải có số.
        _ if plain_text && lower && !common => right == Right::Papers && len >= 3,
        (Left::Introduced, Right::Papers | Right::Record) => {
            len >= 3 || len == 2 && (common || !plain_text)
        }
        (Left::Introduced, Right::Boundary) => len >= 3 || len == 2 && written,
        (Left::Introduced, Right::Word) => len >= 3 && (common || sure || written),
        (_, Right::Papers | Right::Record) => len >= 3 || len == 2 && common,
        (Left::Opening, Right::Boundary) => {
            len >= 3 && common && !plain_text
                || written && super::person::label_gap(doc, head.start).is_some()
        }
        _ => false,
    };
    if !enough || !rare && len < 2 {
        return None;
    }
    let run = &w[from..to];
    let mut finding = if rare {
        if preceded_by_address_cue(doc, run).is_some() {
            return None;
        }
        let span = head.start..w[to - 1].end;
        Finding::new(
            Entity::Person,
            span.clone(),
            RARE_SCORE,
            &doc.text[span],
            "person-rules",
        )
    } else {
        let mut f = score_run(doc, run).filter(|f| f.entity == Entity::Person)?;
        f.score = (f.score - 0.10).clamp(0.0, 1.0);
        f
    };
    finding = finding.note("đứng ở chỗ của một tên người: sau từ dẫn hoặc trước ô giấy tờ");
    Some((to, finding))
}

/// Bỏ chữ của trường kế tiếp dính ở đuôi: `bùi hà diệu hường sinh 9/4/2025`.
pub(super) fn end_of_name(doc: &Doc<'_>, from: usize, to: usize, plain: bool) -> usize {
    let w = doc.words;
    let mut to = stops_at_a_verb(doc, from, to);
    while to - from > 2 {
        let last = &w[to - 1];
        let next = w.get(to).filter(|_| one_space_between(doc, to));
        let number = next.is_some_and(|n| n.has_digit);
        let follows = |list: &[&str]| next.is_some_and(|n| list.iter().any(|t| reads(n, t, true)));
        let last_is = |list: &[&str], plain| list.iter().any(|t| reads(last, t, plain));
        let field = last_is(&["sinh"], plain) && (number || follows(&["năm", "ngày"]))
            || last_is(&["năm", "nữ"], plain) && number
            || last_is(&["nam", "nữ", "năm"], plain) && follows(&["sinh"])
            || last_is(&["số"], plain)
                && next.is_some_and(|n| FIELDS.iter().any(|f| f.is(n, true)))
            || last_is(&["mã"], plain) && follows(&["số"])
            // `nguyễn phú khoát từ trần`.
            || last_is(&["trần"], false) && to - from > 3 && reads(&w[to - 2], "từ", false)
            // `chủ hụi võ kim phấn kỳ 9`.
            || last_is(&["kỳ"], plain) && next.is_some_and(|n| n.has_digit && n.raw.len() <= 2)
            || last_is(&["từ", "về", "cho", "là", "ở"], false) && next.is_some() && !number
            // `nd: thao thi say chuyen tien`.
            || last_is(&["tiền", "khoản"], true) && to - from > 3 && reads(&w[to - 2], "chuyển", true)
            || last_is(&["chuyển"], true) && follows(&["tiền", "khoản"])
            // `mình là trần phương hòa từ công ty`.
            || last_is(&["công"], plain) && follows(&["ty"]);
        if !field {
            break;
        }
        to -= 1;
    }
    to
}

/// Chữ mở đầu phần vị ngữ khi gõ không dấu. Chúng đều có trong từ điển tên (`Cơ`, `Đa`, `Tới`),
/// nhưng ở vị trí thứ tư trở đi mà còn chữ theo sau thì hầu như không phải tên.
const VERBS: &[&str] = &[
    "co", "toi", "da", "den", "se", "di", "ve", "ra", "vao", "lay", "goi", "bi", "duoc", "muon",
    "vua", "gui", "hen", "xin", "noi", "chuyen", "khong", "chua", "cho", "la", "o", "voi", "va",
    "cua", "dat", "nop", "tung", "sap",
];
/// Chữ hay là tên thật thì phải đi với đúng chữ sau nó mới là động từ.
const VERB_PAIRS: &[(&str, &[&str])] = &[
    (
        "bao",
        &[
            "mat", "cho", "tin", "gia", "hong", "sai", "la", "da", "lai", "rang",
        ],
    ),
    (
        "dang",
        &[
            "o", "lam", "di", "can", "cho", "giu", "muon", "ky", "co", "no",
        ],
    ),
    (
        "nhan",
        &[
            "hang", "tien", "duoc", "giu", "luong", "qua", "so", "luc", "lai", "phong",
        ],
    ),
    (
        "lam",
        &["viec", "do", "hong", "o", "thu", "giup", "mat", "don", "ca"],
    ),
    ("ky", &["nhan", "ten", "hop", "duyet", "xac"]),
    ("tra", &["tien", "hang", "lai", "no", "phong"]),
    ("yeu", &["cau"]),
    ("tranh", &["chap"]),
    ("phai", &["ko", "khong", "k", "hong"]),
    ("dung", &["ko", "khong", "k", "chua"]),
    ("thue", &["bao"]),
    ("tai", &["so", "to", "thon", "nha"]),
    ("sinh", &["nam", "ngay"]),
    ("de", &["nghi", "xuat", "lai", "quen"]),
    ("thanh", &["toan"]),
    ("mat", &["giay", "the", "vi", "xe", "tien"]),
    (
        "moi",
        &["den", "toi", "goi", "gui", "vao", "chuyen", "nhan", "ve"],
    ),
];

/// Từ `i` mở đầu phần vị ngữ của một câu gõ không dấu: `nguyen van hung | co toi kho`.
pub(super) fn opens_a_predicate(doc: &Doc<'_>, i: usize) -> bool {
    let w = doc.words;
    let (Some(word), Some(next)) = (w.get(i), w.get(i + 1)) else {
        return false;
    };
    word.raw.is_ascii()
        && next.raw.is_ascii()
        && one_space_between(doc, i)
        && one_space_between(doc, i + 1)
        && (VERBS.contains(&word.folded) && !next.has_digit
            || VERB_PAIRS
                .iter()
                .any(|(a, b)| *a == word.folded && b.contains(&next.folded)))
}

fn stops_at_a_verb(doc: &Doc<'_>, from: usize, to: usize) -> usize {
    if to - from <= 3 || !doc.words[from..from + 3].iter().all(|w| w.raw.is_ascii()) {
        return to;
    }
    (from + 3..to)
        .find(|&k| opens_a_predicate(doc, k))
        .unwrap_or(to)
}

pub(super) fn is_rare_surname(w: &Word<'_>) -> bool {
    if let Some(known) = w.rare.get() {
        return known;
    }
    let found = RARE_WORDS.may_hold(w.folded)
        && RARE[RARE.partition_point(|t| t.folded.as_str() < w.folded)..]
            .iter()
            .take_while(|t| t.folded == w.folded)
            .any(|t| t.is(w, true));
    w.rare.set(Some(found));
    found
}

fn one_space_between(doc: &Doc<'_>, i: usize) -> bool {
    matches!(
        &doc.text[doc.words[i - 1].end..doc.words[i].start],
        " " | "\u{a0}"
    )
}

/// `word` là `want`, hay là cách viết không dấu của nó khi `plain`.
pub(super) fn reads(word: &Word<'_>, want: &str, plain: bool) -> bool {
    folds_to(want, word.folded)
        && (plain && word.raw.is_ascii() || has_accented_key(word.raw, &accented_key(want)))
}

pub(super) fn left_of(doc: &Doc<'_>, i: usize, plain_text: bool) -> Option<Left> {
    let w = doc.words;
    let start = w[i].start;
    if i == 0 {
        return doc.text[..start].trim().is_empty().then_some(Left::Opening);
    }
    let prev = &w[i - 1];
    let gap = &doc.text[prev.end..start];
    if matches!(gap, " " | "\u{a0}") {
        // `1 lê thị thùy thanh`: số thứ tự ở đầu dòng.
        if prev.has_digit {
            let before = &doc.text.as_bytes()[..prev.start];
            let first = matches!(before.last(), None | Some(b'\n'));
            return (first && prev.raw.len() <= 3).then_some(Left::Field);
        }
        if !LEAD_WORDS.may_hold(prev.folded) {
            return None;
        }
        if LEADS.iter().any(|t| t.is(prev, plain_text)) {
            return Some(Left::Introduced);
        }
        return (i >= 2
            && one_space_between(doc, i - 1)
            && LEAD_PAIRS
                .iter()
                .any(|(a, b)| b.is(prev, plain_text) && a.is(&w[i - 2], plain_text)))
        .then_some(Left::Introduced);
    }
    if gap.contains('\n') {
        return Some(Left::Opening);
    }
    if gap.contains([':', '=']) {
        return Some(Left::Opening);
    }
    gap.contains([',', ';', '|', '\t', '-', '–', '—', '(', '.'])
        .then_some(Left::Field)
}

pub(super) fn right_of(doc: &Doc<'_>, to: usize) -> Right {
    /// Ngắn hơn thì là số lượng hay số nhà, không phải số giấy tờ.
    const DIGITS: usize = 4;
    let w = doc.words;
    let end = w[to - 1].end;
    let Some(next) = w.get(to) else {
        return Right::Boundary;
    };
    let gap = &doc.text[end..next.start];
    let spaced = gap.chars().all(|c| matches!(c, ' ' | '\u{a0}'));
    if gap.len() <= 6 && !gap.contains(['\n', '.']) {
        let digits = doc.text[next.start..]
            .bytes()
            .take(20)
            .take_while(|b| b.is_ascii_digit() || matches!(b, b'.' | b'/' | b'-' | b' '))
            .filter(u8::is_ascii_digit)
            .count();
        // Số có dấu chấm phần nghìn là số tiền: `tổng tiền 1.930.500`.
        if digits >= DIGITS && !(gap.contains(':') || is_an_amount(&doc.text[next.start..])) {
            return if digits >= 6 {
                Right::Papers
            } else {
                Right::Record
            };
        }
        if FIELDS.iter().any(|f| f.is(next, true))
            || reads(next, "sinh", true)
                && w.get(to + 1).is_some_and(|n| {
                    n.has_digit || ["năm", "ngày"].iter().any(|t| reads(n, t, true))
                })
            || !spaced && (reads(next, "nam", true) || reads(next, "nữ", true))
            // `quách mạnh triều, 48 tuổi`, `số tk`, `mã số`, `chuyển tiền`.
            || next.has_digit && w.get(to + 1).is_some_and(|n| reads(n, "tuổi", true))
            || w.get(to + 1).is_some_and(|n| {
                (reads(next, "số", true) || reads(next, "mã", true))
                    && (FIELDS.iter().any(|f| f.is(n, true))
                        || ["tk", "số", "định", "đăng"].iter().any(|t| reads(n, t, true)))
                    || reads(next, "chuyển", true)
                        && ["tiền", "khoản"].iter().any(|t| reads(n, t, true))
            })
        {
            return Right::Record;
        }
    }
    if spaced { Right::Word } else { Right::Boundary }
}

fn is_an_amount(text: &str) -> bool {
    let number: &str = &text[..text
        .bytes()
        .take(20)
        .take_while(|b| b.is_ascii_digit() || matches!(b, b'.' | b','))
        .count()];
    let mut groups = number.trim_end_matches(['.', ',']).split(['.', ',']);
    let head = groups.next().unwrap_or("");
    let rest: Vec<&str> = groups.collect();
    let after = &text[number.len()..];
    !head.starts_with('0') && !rest.is_empty() && rest.iter().all(|g| g.len() == 3)
        || ["đ", "d ", "k", "tr", " đ", " dong", " VND", "VND"]
            .iter()
            .any(|u| after.starts_with(u))
}
