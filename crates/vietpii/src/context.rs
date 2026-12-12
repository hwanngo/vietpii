//! Tìm từ khóa ngữ cảnh trong một lượt quét.
//!
//! Nhiều thực thể tiếng Việt không có checksum (số định danh, số tài khoản), nên
//! ngữ cảnh quyết định độ tin cậy: "0123456789" một mình là vô nghĩa, nhưng
//! "STK 0123456789" thì gần như chắc chắn là số tài khoản.
//!
//! Dùng Aho-Corasick để quét hàng trăm từ khóa trong một lượt trên bản đã bỏ dấu,
//! nên "CCCD", "cccd", "Căn cước" và "can cuoc" đều khớp.

use crate::entity::Entity;
use crate::normalize::Normalized;
use aho_corasick::{AhoCorasick, MatchKind};
use std::sync::LazyLock;

/// Một từ khóa ngữ cảnh: văn bản đã bỏ dấu, thực thể nó gợi ý, và trọng số.
pub(crate) struct Keyword {
    pub text: &'static str,
    pub entity: Entity,
    pub weight: f32,
}

macro_rules! kw {
    ($entity:ident, $weight:expr, [$($t:literal),* $(,)?]) => {
        &[ $( Keyword { text: $t, entity: Entity::$entity, weight: $weight } ),* ]
    };
}

/// Bảng từ khóa. Văn bản phải viết ở dạng **đã bỏ dấu, chữ thường**.
pub(crate) static KEYWORDS: LazyLock<Vec<&'static Keyword>> = LazyLock::new(|| {
    let groups: &[&[Keyword]] = &[
        kw!(
            NationalId,
            0.40,
            [
                "cccd",
                "cmnd/cccd",
                "can cuoc cong dan",
                "can cuoc",
                "the can cuoc",
                "so dinh danh ca nhan",
                "so dinh danh",
                "dinh danh ca nhan",
                "so cccd",
                "ma so cccd",
                "giay to tuy than",
                "so the",
                "vneid",
            ]
        ),
        kw!(
            PersonalTaxId,
            0.40,
            [
                "mst",
                "ma so thue",
                "ma so thue ca nhan",
                "ma so thue cua",
                "thue tncn",
                "nguoi phu thuoc",
            ]
        ),
        kw!(
            CompanyTaxId,
            0.35,
            [
                "ma so thue doanh nghiep",
                "mst cong ty",
                "giay chung nhan dang ky doanh nghiep",
                "ma so doanh nghiep",
                "dkkd",
            ]
        ),
        // Ngữ cảnh doanh nghiệp: dùng để phân biệt MST 10 số của doanh nghiệp
        // với MST cá nhân, vì bản thân từ "MST" không nói đó là của ai.
        kw!(
            CompanyTaxId,
            0.30,
            [
                "cong ty",
                "cty",
                "doanh nghiep",
                "tnhh",
                "co phan",
                "xuat hoa don",
                "hoa don",
                "ben b",
                "chi nhanh",
                "to chuc",
                "don vi",
            ]
        ),
        kw!(
            OldIdCard,
            0.45,
            [
                "cmnd",
                "cmt",
                "chung minh nhan dan",
                "chung minh thu",
                "so cmnd",
                "giay cmnd",
            ]
        ),
        kw!(
            Passport,
            0.45,
            ["ho chieu", "passport", "so ho chieu", "hc so",]
        ),
        kw!(
            Phone,
            0.30,
            [
                "dien thoai",
                "so dien thoai",
                "sdt",
                "so dt",
                "dt",
                "mobile",
                "di dong",
                "hotline",
                "lien he",
                "zalo",
                "goi cho",
                "fax",
                "so lien lac",
                "tel",
            ]
        ),
        // "thẻ" đứng một mình đã là tín hiệu, nhưng yếu: sau khi bỏ dấu nó
        // trùng với "thế", và với "the" trong văn bản lẫn tiếng Anh.
        kw!(BankCard, 0.25, ["the"]),
        kw!(
            BankCard,
            0.40,
            [
                "the tin dung",
                "the ghi no",
                "so the",
                "the atm",
                "the visa",
                "visa",
                "mastercard",
                "jcb",
                "napas",
                "the ngan hang",
                "the thanh toan",
            ]
        ),
        kw!(
            DriverLicense,
            0.55,
            [
                "gplx",
                "so gplx",
                "giay phep lai xe",
                "so giay phep lai xe",
                "bang lai",
                "bang lai xe",
                "so bang lai",
                "giay phep lai xe so",
                "gplx so",
            ]
        ),
        kw!(
            DateOfBirth,
            0.50,
            [
                "ngay sinh",
                "sinh ngay",
                "ngay thang nam sinh",
                "nam sinh",
                "sinh nam",
                "dob",
                "date of birth",
                "ngay/thang/nam sinh",
                "sinh nhat",
            ]
        ),
        kw!(
            DeviceId,
            0.40,
            [
                "imei",
                "so imei",
                "dia chi mac",
                "mac address",
                "ma thiet bi",
                "device id",
                "dinh danh thiet bi",
                "so may",
            ]
        ),
        kw!(
            SocialInsurance,
            0.50,
            [
                "bhxh",
                "so bhxh",
                "ma so bhxh",
                "so so bhxh",
                "so so bao hiem",
                "bao hiem xa hoi",
                "ma so bao hiem xa hoi",
                "so bao hiem xa hoi",
            ]
        ),
        kw!(
            HealthInsurance,
            0.50,
            [
                "bhyt",
                "the bhyt",
                "so the bhyt",
                "ma the bhyt",
                "bao hiem y te",
                "the bao hiem y te",
                "so the bao hiem y te",
                "the bao hiem",
            ]
        ),
        kw!(
            BankAccount,
            0.45,
            [
                "stk",
                "so tai khoan",
                "tai khoan",
                "tk",
                "so tk",
                "chu tai khoan",
                "vietcombank",
                "vietinbank",
                "techcombank",
                "bidv",
                "agribank",
                "mbbank",
                "mb bank",
                "acb",
                "vpbank",
                "tpbank",
                "sacombank",
                "vib",
                "shb",
                "hdbank",
                "ocb",
                "msb",
                "seabank",
                "eximbank",
                "lpbank",
                "bac a bank",
                "nam a bank",
                "pvcombank",
                "abbank",
                "cake",
                "timo",
                "momo",
                "vnpay",
                "zalopay",
                "chuyen khoan",
                "so hieu tai khoan",
            ]
        ),
        kw!(
            LicensePlate,
            0.35,
            [
                "bien so",
                "bien kiem soat",
                "bks",
                "bien so xe",
                "xe bien so",
                "dang ky xe",
                "chu xe",
                "oto",
                "o to",
                "xe may",
            ]
        ),
        kw!(
            Person,
            0.35,
            [
                "ho va ten",
                "ho ten",
                "ten khach hang",
                "ten nguoi",
                "ten:",
                "nguoi ky",
                "ben a",
                "ben b",
                "benh nhan",
                "khach hang",
                "nhan vien",
                "hoc sinh",
                "sinh vien",
                "chu ho",
                "nguoi dai dien",
                "kinh gui",
                "than gui",
                "nguoi nhan",
                "nguoi gui",
                "ky ten",
                "day la",
                "toi la",
                "em la",
                "minh la",
                // Danh sách từng có đủ các dạng với "là" nhưng thiếu hẳn dạng
                // với "tên", dù "em tên Ksor Hniu" là cách tự giới thiệu rất
                // thường gặp. Thiếu chúng thì sau khi hạ điểm nền của nhánh
                // "không có họ dẫn đầu", mỗi câu như vậy thành một ca bỏ sót.
                "toi ten",
                "em ten",
                "minh ten",
                "ten toi",
                "ten em",
                "ten minh",
                "ho va ten:",
            ]
        ),
        // Từ xưng hô: trọng số thấp vì nhiều từ trùng với từ thường
        // ("anh" cũng là tên Ánh). `boost` bỏ qua từ khóa nằm trong lòng span
        // nên một cái tên không tự khuếch đại chính nó.
        kw!(
            Person,
            0.15,
            [
                "anh", "chi", "ong", "ba", "co", "chu", "bac", "thay", "chau", "ngai", "quy ong",
                "quy ba", "ms", "mr", "mrs",
            ]
        ),
        kw!(
            Address,
            0.35,
            [
                "dia chi",
                "dc",
                "thuong tru",
                "tam tru",
                "noi o",
                "noi sinh",
                "que quan",
                "nguyen quan",
                "giao den",
                "giao hang",
                "nhan hang",
                "noi cap",
            ]
        ),
        kw!(Email, 0.20, ["email", "thu dien tu", "mail", "e-mail"]),
        kw!(IpAddress, 0.20, ["dia chi ip", "ip", "ipv4", "may chu"]),
    ];
    groups.iter().flat_map(|g| g.iter()).collect()
});

static AC: LazyLock<AhoCorasick> = LazyLock::new(|| {
    AhoCorasick::builder()
        .match_kind(MatchKind::Standard) // cho phép khớp chồng lấn
        .build(KEYWORDS.iter().map(|k| k.text))
        .expect("bảng từ khóa dựng được")
});

/// Một lần từ khóa xuất hiện. Vị trí đã được ánh xạ về **văn bản gốc**, để mọi
/// recognizer dùng chung một hệ toạ độ.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit {
    pub keyword: u32,
    pub start: usize,
    pub end: usize,
}

/// Bảng từ khóa đã tìm thấy trong một văn bản, sắp theo vị trí.
#[derive(Debug, Default)]
pub(crate) struct Context {
    hits: Vec<Hit>,
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

impl Context {
    /// Quét toàn bộ từ khóa trên chuỗi đã chuẩn hóa.
    pub fn scan(norm: &Normalized) -> Self {
        let text = norm.text().as_bytes();
        let mut hits: Vec<Hit> = AC
            .find_overlapping_iter(norm.text())
            .filter(|m| {
                // Biên từ: không khớp giữa lòng một từ dài hơn. Từ khóa kết thúc
                // bằng dấu (`ten:`) thì không cần kiểm tra biên phải.
                let left_ok = m.start() == 0 || !is_word_byte(text[m.start() - 1]);
                let last = text[m.end() - 1];
                let right_ok =
                    !is_word_byte(last) || m.end() == text.len() || !is_word_byte(text[m.end()]);
                left_ok && right_ok
            })
            .map(|m| {
                let span = norm.to_original(m.start()..m.end());
                Hit {
                    keyword: m.pattern().as_u32(),
                    start: span.start,
                    end: span.end,
                }
            })
            .collect();
        hits.sort_unstable_by_key(|h| (h.start, h.end));
        Self { hits }
    }

    /// Điểm cộng lớn nhất cho `entity` từ các từ khóa nằm trong cửa sổ quanh span.
    ///
    /// `span` tính trên văn bản gốc. Cửa sổ bên trái rộng hơn bên phải vì
    /// tiếng Việt hầu như luôn đặt nhãn trước giá trị ("CCCD: 001...").
    ///
    /// Trọng số **giảm theo khoảng cách**: từ khóa dán liền giá trị được tính
    /// đủ điểm, từ khóa ở mép cửa sổ chỉ còn một nửa. Không có phần này thì
    /// `"CCCD 0703..., MST 0562..."` bị gán sai: cả hai số đều nhận đủ điểm từ
    /// cả hai từ khóa, và nhãn thắng là nhãn may mắn chứ không phải nhãn gần.
    ///
    /// Từ khóa đứng **sau** giá trị chỉ được tính 60%: tiếng Việt đặt nhãn
    /// trước giá trị, nên một từ khóa ở sau thường là nhãn của giá trị kế tiếp.
    pub fn boost(
        &self,
        entity: Entity,
        span: std::ops::Range<usize>,
        left: usize,
        right: usize,
    ) -> (f32, Option<&'static str>) {
        let lo = span.start.saturating_sub(left);
        let hi = span.end + right;
        let mut best = 0.0f32;
        let mut which = None;
        // `hits` đã sắp theo `start`. Nhảy thẳng tới cửa sổ bằng tìm nhị phân:
        // quét từ đầu danh sách cho mỗi ứng viên là `O(hit × ứng viên)`, và một
        // file 2 MB có hàng chục nghìn của cả hai.
        let from = self.hits.partition_point(|h| h.start < lo);
        for h in &self.hits[from..] {
            if h.start > hi {
                break;
            }
            if h.end > hi {
                continue;
            }
            // Từ khóa nằm trong lòng span thì không tính (ví dụ "tk" trong một dãy chữ).
            if h.start >= span.start && h.end <= span.end {
                continue;
            }
            let k = KEYWORDS[h.keyword as usize];
            if k.entity != entity {
                continue;
            }
            let (gap, window) = if h.end <= span.start {
                (span.start - h.end, left)
            } else if h.start >= span.end {
                (h.start - span.end, right)
            } else {
                (0, left)
            };
            let mut decay = if window == 0 {
                1.0
            } else {
                1.0 - 0.5 * (gap as f32 / window as f32).min(1.0)
            };
            if h.start >= span.end {
                decay *= 0.6;
            }
            let w = k.weight * decay;
            if w > best {
                best = w;
                which = Some(k.text);
            }
        }
        (best, which)
    }

    /// Số hit từ khóa đã tìm thấy. Dùng để đo hiệu năng.
    #[cfg(test)]
    pub fn hit_count(&self) -> usize {
        self.hits.len()
    }

    /// Có từ khóa của `entity` ngay trước span không (trong `left` byte).
    pub fn has_before(&self, entity: Entity, span: std::ops::Range<usize>, left: usize) -> bool {
        let lo = span.start.saturating_sub(left);
        let from = self.hits.partition_point(|h| h.start < lo);
        self.hits[from..]
            .iter()
            .take_while(|h| h.start < span.start)
            .any(|h| h.end <= span.start && KEYWORDS[h.keyword as usize].entity == entity)
    }

    /// Mọi lần xuất hiện của từ khóa thuộc `entity`.
    #[cfg(test)]
    pub fn hits_for(&self, entity: Entity) -> impl Iterator<Item = &Hit> {
        self.hits
            .iter()
            .filter(move |h| KEYWORDS[h.keyword as usize].entity == entity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::Normalized;

    #[test]
    fn finds_keyword_without_diacritics() {
        let original = "Căn cước công dân số 001199012345";
        let n = Normalized::new(original);
        let ctx = Context::scan(&n);
        let span = original.find("001199012345").unwrap();
        let (boost, which) = ctx.boost(Entity::NationalId, span..span + 12, 40, 10);
        assert!(boost > 0.0, "phải thấy từ khóa 'can cuoc cong dan'");
        assert!(which.unwrap().contains("can cuoc"));
    }

    #[test]
    fn respects_word_boundaries() {
        // "dt" không được khớp trong "ddt" hay "dtx"
        let n = Normalized::new("mada dtx 0912345678");
        let ctx = Context::scan(&n);
        assert_eq!(ctx.hits_for(Entity::Phone).count(), 0);
        let n2 = Normalized::new("DT 0912345678");
        let ctx2 = Context::scan(&n2);
        assert_eq!(ctx2.hits_for(Entity::Phone).count(), 1);
    }

    #[test]
    fn keyword_outside_window_does_not_boost() {
        let filler = "x".repeat(300);
        let original = format!("CCCD {filler} 001199012345");
        let n = Normalized::new(&original);
        let ctx = Context::scan(&n);
        let span = original.find("001199012345").unwrap();
        let (boost, _) = ctx.boost(Entity::NationalId, span..span + 12, 40, 10);
        assert_eq!(boost, 0.0);
    }

    #[test]
    fn nearer_keyword_wins() {
        let original = "Hồ sơ (CCCD 070302554870, MST 056213244521) đã nhận";
        let n = Normalized::new(original);
        let ctx = Context::scan(&n);

        let id_at = original.find("070302554870").unwrap();
        let tax_at = original.find("056213244521").unwrap();

        // Với số thứ nhất, CCCD gần hơn MST.
        let (id_boost, _) = ctx.boost(Entity::NationalId, id_at..id_at + 12, 56, 24);
        let (tax_boost, _) = ctx.boost(Entity::PersonalTaxId, id_at..id_at + 12, 56, 24);
        assert!(
            id_boost > tax_boost,
            "CCCD {id_boost} phải thắng MST {tax_boost}"
        );

        // Với số thứ hai, MST dán liền nên phải thắng CCCD ở xa.
        let (id_boost2, _) = ctx.boost(Entity::NationalId, tax_at..tax_at + 12, 56, 24);
        let (tax_boost2, _) = ctx.boost(Entity::PersonalTaxId, tax_at..tax_at + 12, 56, 24);
        assert!(
            tax_boost2 > id_boost2,
            "MST {tax_boost2} phải thắng CCCD {id_boost2}"
        );
    }

    #[test]
    fn adjacent_keyword_gets_full_weight() {
        let original = "CCCD 001199012345";
        let n = Normalized::new(original);
        let ctx = Context::scan(&n);
        let at = original.find("001199012345").unwrap();
        let (b, _) = ctx.boost(Entity::NationalId, at..at + 12, 56, 24);
        assert!(b > 0.39, "từ khóa dán liền phải gần đủ 0.40, nhận {b}");
    }

    #[test]
    fn colon_keywords_match() {
        let n = Normalized::new("Tên: Nguyễn Văn A");
        let ctx = Context::scan(&n);
        assert!(ctx.hits_for(Entity::Person).count() >= 1);
    }
}
