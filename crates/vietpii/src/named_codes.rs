//! Mười chữ số có nhãn quá chung để tự nói mình là gì: `MST` trơn, và `mã số`.
//!
//! **`MST`** không nói mã ấy của ai, và mã doanh nghiệp thì không che. Nên ở đây cần đủ:
//! nhãn sát ngay trước số (hoặc tên cột của bảng), dấu hiệu của một người, không có chữ chỉ
//! tổ chức quanh đó, và số bắt đầu bằng 8. Điều cuối chỉ là thói quen cấp mã, không có văn
//! bản nào xác nhận, nên nó chỉ dùng để loại bớt chứ không tự làm bằng chứng.
//!
//! **`mã số`** đứng sau tên một người là mã BHXH khi phần trên của văn bản nói về bảo hiểm.

use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::fold;
use crate::recognizers::{DigitRun, Doc, floor_boundary, header_names};

/// Ngang điểm một giấy tờ được nâng nhờ đồng hiện diện.
const SCORE: f32 = 0.43;
/// Tầm nhìn về bên trái, theo byte.
const REACH: usize = 120;
/// Tầm tìm chủ đề của văn bản phía trên, theo byte.
const TOPIC_REACH: usize = 600;
const LABELS: &[&str] = &["mst", "ma so thue", "tax code", "tax id", "\"tin"];
/// Chữ đệm giữa nhãn và số: `mst em 8…`, `mã số thuế cũ 8…`, `mst của tác giả 8…`.
const FILLERS: &[&str] = &[
    "em", "toi", "minh", "anh", "chi", "cu", "moi", "la", "so", "cua", "tac", "gia", "ban", "con",
    "nay",
];
/// Chữ ngay sau số cho biết bản ghi là của một người.
const PERSONAL_FIELDS: &[&str] = &["ngay sinh", "cmnd", "cccd", "can cuoc", "individual"];
const INSURANCE_TOPICS: &[&str] = &[
    "bhxh",
    "bhyt",
    "bao hiem xa hoi",
    "bao hiem y te",
    "chot so",
    "tro cap",
    "luong huu",
    "thai san",
    "bao hiem mot lan",
    "bao tang",
    "bao giam",
    "vssid",
    "that nghiep",
];
const HOUSEHOLDS: &[&str] = &["ho kinh doanh", "hkd"];
const ORGANISATIONS: &[&str] = &[
    "cong ty",
    "cty",
    "tnhh",
    "doanh nghiep",
    "dntn",
    "tap doan",
    "chi nhanh",
    "van phong",
    "hop tac xa",
    "cua hang",
    "ho kinh doanh",
    "hkd",
    "ngan hang",
    "co quan",
    "don vi",
    "to chuc",
    "truong",
    "benh vien",
    "ben ban",
    "ben mua",
    "company",
    "co., ltd",
    "jsc",
];

pub(crate) fn add(
    doc: &Doc<'_>,
    runs: &[DigitRun<'_>],
    found: &mut Vec<Finding>,
    threshold: impl Fn(Entity) -> Option<f32>,
) {
    let wanted = |e: Entity| threshold(e).is_some_and(|bar| bar <= SCORE);
    let (tax, insurance) = (
        wanted(Entity::PersonalTaxId),
        wanted(Entity::SocialInsurance),
    );
    let mut new = Vec::new();
    for run in runs {
        if run.digits.len() != 10 || run.raw.len() > 13 {
            continue;
        }
        let next = found.partition_point(|f| f.end <= run.start);
        let taken = found.get(next).filter(|f| f.start < run.end);
        let entity = if tax
            && run.digits.starts_with('8')
            && is_a_personal_tax_code(doc, run, found, next)
        {
            Entity::PersonalTaxId
        } else if insurance
            && (taken.is_none() && is_an_insurance_code(doc, run, found, next)
                || is_a_vssid_login(doc, run))
        {
            Entity::SocialInsurance
        } else {
            continue;
        };
        let finding = Finding::new(entity, run.start..run.end, SCORE, run.raw, "named-code")
            .note("nhãn không nói rõ, nhưng nó thuộc về một người trong cùng bản ghi");
        match taken {
            None => new.push(finding),
            // `mst: 8504369961` rồi `bhxh: …`: nhãn sát số thắng nhãn ở xa.
            Some(f)
                if (f.start, f.end) == (run.start, run.end)
                    && matches!(f.entity, Entity::BankAccount | Entity::SocialInsurance) =>
            {
                let score = f.score;
                found[next] = finding;
                found[next].score = score;
            }
            Some(_) => {}
        }
    }
    if wanted(Entity::Passport) {
        new.extend(renewed_passports(doc, found));
    }
    if !new.is_empty() {
        found.append(&mut new);
        found.sort_by_key(|f| (f.start, f.end));
    }
    follow_the_neighbours(doc, runs, found, wanted);
}

/// Những số chỉ đọc được nhờ một số khác đã nhận ra, kể cả ở lượt trên.
fn follow_the_neighbours(
    doc: &Doc<'_>,
    runs: &[DigitRun<'_>],
    found: &mut Vec<Finding>,
    wanted: impl Fn(Entity) -> bool,
) {
    let mut new = Vec::new();
    for run in runs.iter().filter(|r| (7..=16).contains(&r.digits.len())) {
        let start = passport_letter_before(doc, run).unwrap_or(run.start);
        let (entity, note) = if start < run.start {
            (
                Entity::Passport,
                "chữ cái và bảy chữ số, ở chỗ đang nói về hộ chiếu",
            )
        } else if let Some(entity) = corrects_an_earlier_one(doc, run, found) {
            (entity, "bản đúng của một số cùng loại vừa nêu")
        } else if is_the_account_cell(doc, run, found) {
            (
                Entity::BankAccount,
                "ô giữa số giấy tờ của một người và số tiền trả cho người ấy",
            )
        } else {
            continue;
        };
        if wanted(entity) && free(found, run).is_some() {
            new.push(
                Finding::new(
                    entity,
                    start..run.end,
                    SCORE,
                    &doc.text[start..run.end],
                    "named-code",
                )
                .note(note),
            );
        }
    }
    if !new.is_empty() {
        found.append(&mut new);
        found.sort_by_key(|f| (f.start, f.end));
    }
}

/// `hộ chiếu do bị rách: số cũ Q 1787166`, `Tờ khai nhập cảnh: PHAN LINH | Q3619817`: chỗ bắt
/// đầu của chữ cái.
fn passport_letter_before(doc: &Doc<'_>, run: &DigitRun<'_>) -> Option<usize> {
    if run.digits.len() != 7 || run.raw.len() != 7 {
        return None;
    }
    let head = doc.text[..run.start]
        .strip_suffix(' ')
        .unwrap_or(&doc.text[..run.start]);
    let letter = head.chars().next_back().filter(char::is_ascii_alphabetic)?;
    let at = head.len() - 1;
    if head[..at].ends_with(|c: char| c.is_alphanumeric())
        || doc.text[run.end..].starts_with(|c: char| c.is_alphanumeric())
    {
        return None;
    }
    let from = floor_boundary(doc.text, at.saturating_sub(REACH));
    let left = doc.folded(from..at);
    let topic = ["ho chieu", "passport", "nhap canh"];
    (topic.iter().any(|t| left.contains(t))
        && (letter.is_ascii_uppercase() || left.trim_end_matches([' ', ':']).ends_with(topic[0])))
    .then_some(at)
}

fn free(found: &[Finding], run: &DigitRun<'_>) -> Option<usize> {
    let next = found.partition_point(|f| f.end <= run.start);
    found
        .get(next)
        .is_none_or(|f| f.start >= run.end)
        .then_some(next)
}

/// `đều đang là 3718400039. Bạn Điền phải là 4278208663`: số thứ hai cùng loại, cùng độ dài.
fn corrects_an_earlier_one(doc: &Doc<'_>, run: &DigitRun<'_>, found: &[Finding]) -> Option<Entity> {
    if !(8..=16).contains(&run.digits.len()) {
        return None;
    }
    let from = floor_boundary(doc.text, run.start.saturating_sub(16));
    let left = doc.folded(from..run.start).trim_end_matches([' ', ':']);
    if !["phai la", "dung la", "sua thanh", "doi thanh", "sua lai la"]
        .iter()
        .any(|l| left.ends_with(l))
    {
        return None;
    }
    let next = free(found, run)?;
    found[..next]
        .iter()
        .rev()
        .take_while(|f| run.start - f.end <= 2 * REACH)
        .find(|f| {
            matches!(
                f.entity,
                Entity::SocialInsurance
                    | Entity::PersonalTaxId
                    | Entity::BankAccount
                    | Entity::DriverLicense
            )
        })
        .filter(|f| f.text.bytes().filter(u8::is_ascii_digit).count() == run.digits.len())
        .map(|f| f.entity)
}

/// `NGUYỄN PHÚ YÊN | MST 8447273467 | 0184043040902 | 4.479.000đ`: bảng trả tiền không có tên cột.
fn is_the_account_cell(doc: &Doc<'_>, run: &DigitRun<'_>, found: &[Finding]) -> bool {
    if !(9..=16).contains(&run.digits.len()) || run.raw.contains(['.', '-']) {
        return false;
    }
    let right = doc.text[run.end..].trim_start_matches(' ');
    let Some(amount) = right.strip_prefix('|') else {
        return false;
    };
    let amount = amount.trim_start_matches(' ');
    let digits = amount
        .bytes()
        .take_while(|b| b.is_ascii_digit() || matches!(b, b'.' | b','))
        .count();
    let unit = fold(&amount[digits..].chars().take(5).collect::<String>());
    let unit = unit.trim_start();
    if digits < 5 || !(unit.starts_with('d') || unit.starts_with("vnd")) {
        return false;
    }
    let Some(next) = free(found, run) else {
        return false;
    };
    let line = line_before(doc, run);
    found[..next].last().is_some_and(|f| {
        f.start >= line
            && matches!(f.entity, Entity::PersonalTaxId | Entity::NationalId)
            && doc.text[f.end..run.start].trim() == "|"
    }) && a_person_since(found, next, line)
}

/// Phần đứng trước `run` trên cùng dòng, trong tầm [`REACH`].
fn line_before(doc: &Doc<'_>, run: &DigitRun<'_>) -> usize {
    let from = floor_boundary(doc.text, run.start.saturating_sub(REACH));
    doc.text[from..run.start]
        .rfind('\n')
        .map_or(from, |i| from + i + 1)
}

/// `số cũ K5525210, số mới Q9605749`: đã nhận ra một số hộ chiếu, số kia cùng dạng.
fn renewed_passports(doc: &Doc<'_>, found: &[Finding]) -> Vec<Finding> {
    /// Hai số cách nhau không quá chừng này byte.
    const APART: usize = 60;
    let shape = |s: &str| {
        let b = s.as_bytes();
        b.len() == 8 && b[0].is_ascii_alphabetic() && b[1..].iter().all(u8::is_ascii_digit)
    };
    let mut out: Vec<Finding> = Vec::new();
    for f in found
        .iter()
        .filter(|f| f.entity == Entity::Passport && shape(&f.text))
    {
        let lo = doc.words.partition_point(|w| w.end + APART < f.start);
        for w in doc.words[lo..]
            .iter()
            .take_while(|w| w.start <= f.end + APART)
            .filter(|w| shape(w.raw))
        {
            let before = doc.folded(line_start(doc, w.start)..w.start);
            let before = before.trim_end_matches([' ', ':']);
            if (before.ends_with(" moi") || before.ends_with(" cu"))
                && !found
                    .get(found.partition_point(|g| g.end <= w.start))
                    .is_some_and(|g| g.start < w.end)
                && !out.iter().any(|g| g.start < w.end && w.start < g.end)
            {
                out.push(
                    Finding::new(Entity::Passport, w.start..w.end, SCORE, w.raw, "named-code")
                        .note("số cũ hoặc số mới của một hộ chiếu đã nhận ra ở cạnh"),
                );
            }
        }
    }
    out
}

/// Đầu dòng, trong tầm mười sáu byte bên trái `at`.
fn line_start(doc: &Doc<'_>, at: usize) -> usize {
    let from = floor_boundary(doc.text, at.saturating_sub(16));
    doc.text[from..at]
        .rfind('\n')
        .map_or(from, |i| from + i + 1)
}

fn a_person_since(found: &[Finding], next: usize, from: usize) -> bool {
    found[..next]
        .iter()
        .rev()
        .take_while(|f| f.start >= from)
        .any(|f| f.entity == Entity::Person)
}

fn is_a_personal_tax_code(
    doc: &Doc<'_>,
    run: &DigitRun<'_>,
    found: &[Finding],
    next: usize,
) -> bool {
    let line = line_before(doc, run);
    let left = doc.folded(line..run.start).replace('_', " ");
    let of_an_organisation = |text: &str| ORGANISATIONS.iter().any(|o| text.contains(o));
    // Hộ kinh doanh mang tên chủ hộ thì mã số thuế là của chính người đó.
    let household = found[..next]
        .iter()
        .rev()
        .take_while(|f| f.start >= line)
        .any(|f| {
            let before = doc.folded(line..f.start).trim_end();
            f.entity == Entity::Person && HOUSEHOLDS.iter().any(|h| before.ends_with(h))
        });
    let left = if household {
        HOUSEHOLDS.iter().fold(left, |l, h| l.replace(h, ""))
    } else {
        left
    };
    let label = left.trim_end_matches(|c: char| !c.is_alphanumeric());
    // `<Seller>Công ty …</Seller><Buyer><Name>Phí Minh Thật</Name><Tax>8678597155`.
    if label.ends_with("<tax")
        && found[..next].last().is_some_and(|f| {
            f.entity == Entity::Person
                && f.start >= line
                && doc.text[f.end..run.start].starts_with("</")
                && run.start - f.end <= 24
        })
    {
        return true;
    }
    if of_an_organisation(&left) {
        return false;
    }
    // `2 mã số thuế: mã 8310598497 theo CMND cũ và mã …`.
    let again = || {
        [" ma", " cai", " so", " la", " va"]
            .iter()
            .find_map(|w| label.strip_suffix(w))
            .filter(|rest| LABELS.iter().any(|l| rest.contains(l)))
    };
    let above = {
        let from = floor_boundary(doc.text, line.saturating_sub(REACH));
        doc.folded(from..line)
    };
    if !of_an_organisation(above) && says_tax_code(doc, run, label) {
        return true;
    }
    let Some(before) = LABELS
        .iter()
        .find_map(|l| label.strip_suffix(l))
        .or_else(again)
    else {
        return a_person_since(found, next, line)
            && (header_names(doc, Entity::PersonalTaxId, run.start..run.end)
                || listed_under_a_label(doc, run, found, next, line));
    };
    let to = floor_boundary(doc.text, doc.text.len().min(run.end + 40));
    let right = doc.folded(run.end..to);
    let right = right.split('\n').next().unwrap_or(right);
    // `em có 2 mst là 83… và 84…`, `tra mst 83… ra tên Nguyễn Văn An`.
    let own = ["em co ", "minh co ", "toi co "]
        .iter()
        .any(|w| before.contains(w));
    let named_after = !of_an_organisation(right)
        && found[next..]
            .iter()
            .take_while(|f| f.start < run.end + right.len().min(40))
            .any(|f| f.entity == Entity::Person);
    if a_person_since(found, next, line)
        || own
        || named_after
        || PERSONAL_FIELDS.iter().any(|w| right.contains(w))
        // Đã được nhận là số tài khoản hay mã BHXH vì một nhãn ở xa hơn.
        || found.get(next).is_some_and(|f| f.start == run.start)
    {
        return true;
    }
    // `Nguyễn Vũ Bích Đào⏎MST: 8296516644`: dòng ngay trên là một cái tên.
    if before.contains(char::is_alphanumeric) || line == 0 {
        return false;
    }
    let above = floor_boundary(doc.text, line.saturating_sub(REACH));
    let above = doc.text[above..line - 1]
        .rfind('\n')
        .map_or(above, |i| above + i + 1);
    let name_only = found[..next]
        .iter()
        .rev()
        .take_while(|f| f.start >= above)
        .any(|f| f.entity == Entity::Person && doc.text[f.end..line].trim().is_empty());
    name_only && !of_an_organisation(doc.folded(above..line))
}

/// Nhãn mã số thuế đứng sát số và tự nói mã ấy của một người: `mst em 8…`, `8… là mst của
/// tôi`, `quyết toán thuế cho 8…`. `MST 8…` trơn thì không nói của ai, nên không đủ.
fn says_tax_code(doc: &Doc<'_>, run: &DigitRun<'_>, label: &str) -> bool {
    const OWNERS: &[&str] = &[
        "em", "toi", "minh", "anh", "chi", "con", "tac", "ban", "nhan",
    ];
    let owned = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|w| OWNERS.contains(&w))
    };
    if ["pit", "etax bang", "quyet toan thue cho"].iter().any(|l| {
        label
            .strip_suffix(l)
            .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric()))
    }) {
        return true;
    }
    let after_label = LABELS[..2]
        .iter()
        .filter_map(|l| label.rfind(l).map(|at| &label[at + l.len()..]))
        .min_by_key(|rest| rest.len());
    if after_label.is_some_and(|rest| {
        owned(rest)
            && rest
                .split(|c: char| !c.is_alphanumeric())
                .all(|w| w.is_empty() || FILLERS.contains(&w))
    }) {
        return true;
    }
    let to = floor_boundary(doc.text, doc.text.len().min(run.end + 40));
    let right = doc
        .folded(run.end..to)
        .trim_start_matches([' ', '(', '-', ',']);
    let right = right.strip_prefix("la ").unwrap_or(right);
    LABELS[..2]
        .iter()
        .filter_map(|l| right.strip_prefix(l))
        // `8312345678, MST 0101243150`: nhãn ấy đã có số của nó.
        .any(|rest| {
            let near: String = rest.chars().take(16).collect();
            owned(&near) && !near.bytes().any(|b| b.is_ascii_digit())
        })
}

/// `Kiểm tra mã số thuế, báo lại nếu sai:⏎- Nguyễn Tố Nhàn: 8347835049⏎- …`: nhãn nằm ở dòng
/// dẫn, mỗi dòng dưới chỉ có tên và số.
fn listed_under_a_label(
    doc: &Doc<'_>,
    run: &DigitRun<'_>,
    found: &[Finding],
    next: usize,
    line: usize,
) -> bool {
    let beside = found[..next].last().is_some_and(|f| {
        f.entity == Entity::Person
            && f.start >= line
            && (!doc.text[f.end..run.start].contains(char::is_alphanumeric)
                // `- Lê Trần Tuyết Phượng: hệ thống đang ghi 8379630502`.
                || run.start - f.end <= 40
                    && doc.text[f.end..].starts_with(':')
                    && [" ghi", " la", " bao"].iter().any(|l| {
                        doc.folded(f.end..run.start).trim_end().ends_with(l)
                    }))
    });
    if !beside {
        return false;
    }
    let from = floor_boundary(doc.text, line.saturating_sub(TOPIC_REACH));
    // Dòng dẫn là dòng gần nhất không mang một dãy số dài.
    doc.folded(from..line)
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty() && l.bytes().filter(u8::is_ascii_digit).count() < 8)
        .is_some_and(|l| {
            (LABELS[..2].iter().any(|t| l.contains(t)) || l.contains("tncn"))
                && !ORGANISATIONS.iter().any(|o| l.contains(o))
        })
}

/// `tài khoản VssID 7912345678`: tên đăng nhập của ứng dụng ấy là mã số BHXH.
fn is_a_vssid_login(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    doc.folded(line_before(doc, run)..run.start)
        .trim_end_matches([' ', ':'])
        .ends_with("vssid")
}

/// `Thu BHYT hộ gia đình⏎+ Chu Minh Vĩ, mã số 7083773058`.
fn is_an_insurance_code(doc: &Doc<'_>, run: &DigitRun<'_>, found: &[Finding], next: usize) -> bool {
    let line = line_before(doc, run);
    let left = doc.folded(line..run.start);
    if asked_for_earlier(left) && a_person_since(found, next, line)
        || in_the_cell_after_a_birth_year(doc, run, found, next, line)
    {
        return true;
    }
    let about = |text: &str| INSURANCE_TOPICS.iter().any(|t| text.contains(t));
    // `chốt sổ cho Nguyễn Văn An (7912345678)`.
    if left.contains("chot so")
        && found[..next].last().is_some_and(|f| {
            f.entity == Entity::Person
                && f.start >= line
                && doc.text[f.end..run.start].trim() == "("
        })
    {
        return true;
    }
    let label = left.trim_end_matches([' ', ':']);
    // `số sổ 7912345678 đóng BHXH từ 2010`.
    let from = floor_boundary(doc.text, line.saturating_sub(TOPIC_REACH));
    let above = doc.folded(from..line);
    // `SỔ BẢO HIỂM XÃ HỘI⏎Họ và tên: …⏎Mã số: 7912345678`.
    if matches!(label.trim_start_matches([' ', '-', '*']), "ma so" | "so so")
        && ["so bao hiem", "so bhxh", "bao hiem xa hoi viet nam"]
            .iter()
            .any(|t| above.contains(t))
    {
        return true;
    }
    if label.ends_with("so so") {
        let to = floor_boundary(doc.text, doc.text.len().min(run.end + 40));
        let right = doc.folded(run.end..to);
        return about(left) || about(right) || right.trim_start().starts_with("dong tu ");
    }
    let Some(before) = label
        .strip_suffix("ma so")
        .or_else(|| label.strip_suffix("ma"))
        .or_else(|| label.strip_suffix("ma em"))
    else {
        return false;
    };
    // `rút bảo hiểm một lần, mã số 7912345678`: chủ đề nằm ngay trên dòng ấy.
    if before.ends_with([' ', ',', '-']) && about(before) {
        return true;
    }
    let Some(person) = found[..next]
        .last()
        .filter(|f| f.entity == Entity::Person && f.start >= line)
    else {
        return false;
    };
    // Chỉ có dấu ngăn giữa tên và nhãn.
    if doc.folded(person.end..run.start).contains(char::is_numeric)
        || !before.ends_with([' ', '-', ',', '|'])
        || doc
            .folded(person.end..run.start)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .count()
            != 2
    {
        return false;
    }
    let from = floor_boundary(doc.text, line.saturating_sub(TOPIC_REACH));
    let topic = doc.folded(from..line);
    INSURANCE_TOPICS.iter().any(|t| topic.contains(t))
}

/// `tra giùm mã BHXH của Lê Phương Vui, năm sinh 1998, hình như là 5837221552`: giữa nhãn và
/// số không có số nào khác dài hơn một năm.
fn asked_for_earlier(left: &str) -> bool {
    ["ma bhxh", "ma so bhxh", "so bhxh", "so so bhxh"]
        .iter()
        .filter_map(|l| left.rfind(l).map(|at| &left[at + l.len()..]))
        .any(|rest| rest.bytes().filter(u8::is_ascii_digit).count() <= 4 && !rest.contains("sdt"))
}

/// `Lại Thiện; 1953; 3497148402` dưới một tiêu đề nói về trợ cấp hay bảo hiểm.
fn in_the_cell_after_a_birth_year(
    doc: &Doc<'_>,
    run: &DigitRun<'_>,
    found: &[Finding],
    next: usize,
    line: usize,
) -> bool {
    let Some(year) = found[..next]
        .last()
        .filter(|f| f.entity == Entity::DateOfBirth && f.start >= line)
    else {
        return false;
    };
    if !matches!(
        doc.text[year.end..run.start].trim(),
        "" | ";" | "," | "|" | "-"
    ) {
        return false;
    }
    let from = floor_boundary(doc.text, line.saturating_sub(TOPIC_REACH));
    let topic = doc.folded(from..line);
    INSURANCE_TOPICS.iter().any(|t| topic.contains(t))
}
