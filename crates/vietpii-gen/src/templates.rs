//! Mẫu câu theo tình huống thật.
//!
//! Chỗ cần điền viết trong ngoặc nhọn. Tên viết HOA là thực thể PII và sẽ được
//! gán nhãn; những chỗ còn lại (`{AMOUNT}`, `{ORDER}`, `{DATE}`, `{MISC}`,
//! `{BANK}`, `{ID_BAD}`) là **nhiễu có chủ ý**: chúng không được gán nhãn, nên
//! mọi lần engine báo chúng là PII đều bị tính là báo thừa. Không có nhiễu thì
//! precision đo được là vô nghĩa.

/// Một nhóm mẫu theo tình huống.
pub struct Scenario {
    /// Tên tình huống, xuất hiện trong kết quả để phân tích theo nhóm.
    pub name: &'static str,
    /// Các mẫu câu.
    pub templates: &'static [&'static str],
}

/// Toàn bộ tình huống.
pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "chat",
        templates: &[
            "anh ơi em là {PERSON}, sdt em {PHONE} nhé anh",
            "cho mình xin số của {PERSON} với, mình gọi {PHONE} ko được",
            "ok e gửi stk {BANK} {BANK_ACCOUNT} chủ tk {PERSON} nha",
            "địa chỉ giao hàng: {ADDRESS}, gọi trước 15p nhé {PHONE}",
            "đơn {ORDER} tổng {AMOUNT} ạ, ship tới {ADDRESS}",
            "số cccd của em là {NATIONAL_ID} ạ",
            "xe của anh biển {PLATE}, anh đợi ở cổng",
            "mail em là {EMAIL} ạ, anh gửi hợp đồng qua đó giúp em",
            "{PERSON} ơi {DATE} họp lúc mấy giờ",
            "mã đơn {ORDER}, ngày {DATE}, {MISC} sản phẩm",
        ],
    },
    Scenario {
        name: "email",
        templates: &[
            "Kính gửi anh/chị {PERSON},\n\nTôi là {PERSON}, hiện công tác tại địa chỉ {ADDRESS}. Mọi liên hệ xin gửi về {EMAIL} hoặc {PHONE}.\n\nTrân trọng.",
            "Chào {PERSON},\n\nĐơn hàng {ORDER} ngày {DATE} trị giá {AMOUNT} đã được giao tới {ADDRESS}. Chi tiết xem tại {URL}.\n\nCảm ơn bạn.",
            "Thân gửi {PERSON},\nHồ sơ của bạn (CCCD {NATIONAL_ID}, MST {PERSONAL_TAX}) đã được tiếp nhận ngày {DATE}.\nLiên hệ: {LANDLINE} hoặc {EMAIL}.",
            "Kính gửi Quý khách {PERSON},\nSố tài khoản {BANK} của Quý khách là {BANK_ACCOUNT}. Thẻ {BANK_CARD} sẽ hết hạn vào {DATE}.",
            "Bệnh nhân {PERSON}, thẻ BHYT {HEALTH_INSURANCE}, mã số BHXH {SOCIAL_INSURANCE}, vào viện {DATE}.",
            "Đề nghị cơ quan BHXH đối chiếu mã số BHXH {SOCIAL_INSURANCE} của ông/bà {PERSON}.",
            // GPLX dài đúng bằng CCCD, nên mẫu nào cũng phải có từ khóa — bộ
            // nhận cố tình đòi vậy, và mẫu không có từ khóa thì mãi không khớp.
            "Giấy phép lái xe số {DRIVER_LICENSE} hạng B2 do Sở GTVT cấp cho {PERSON}.",
            "Tài xế {PERSON}, GPLX {DRIVER_LICENSE}, điện thoại {PHONE}.",
            "Biên bản: ông {PERSON} xuất trình bằng lái {DRIVER_LICENSE} và CCCD {NATIONAL_ID}.",
            // Ngày sinh cũng vậy: ngày tháng không có từ khóa thì không phải PII.
            "Hồ sơ nhân sự: {PERSON}, ngày sinh {DATE_OF_BIRTH}, CCCD {NATIONAL_ID}.",
            "Bệnh nhân {PERSON} sinh ngày {DATE_OF_BIRTH}, thẻ BHYT {HEALTH_INSURANCE}.",
            "Kính gửi {PERSON}, ngày sinh {DATE_OF_BIRTH}, địa chỉ {ADDRESS}.",
            // IMEI và MAC tự đứng được, không cần từ khóa.
            "Thiết bị {DEVICE_ID} của khách {PERSON} đã kích hoạt ngày {DATE}.",
            "Log: IMEI {DEVICE_ID}, số điện thoại {PHONE}, email {EMAIL}.",
            "Router nội bộ {DEVICE_ID} cấp cho máy của {PERSON}.",
            "Hồ sơ nhân sự: {PERSON}, CCCD {NATIONAL_ID}, số thẻ bảo hiểm y tế {HEALTH_INSURANCE}, SĐT {PHONE}.",
            "ck {AMOUNT} vien phi cho benh nhan {PERSON} the bhyt {HEALTH_INSURANCE}",
        ],
    },
    Scenario {
        name: "ho_so_y_te",
        templates: &[
            "Bệnh nhân: {PERSON}\nNgày sinh: {DATE_OF_BIRTH}\nSố CCCD: {NATIONAL_ID}\nĐịa chỉ: {ADDRESS}\nSĐT: {PHONE}\nSố hồ sơ: {MISC}",
            "Họ và tên: {PERSON} - CMND {OLD_ID} - thường trú {ADDRESS}. Người liên hệ: {PERSON}, {PHONE}.",
            "Bệnh nhân {PERSON}, {AGE} tuổi, vào viện {DATE}, chi phí {AMOUNT}, bảo hiểm thanh toán {AMOUNT}.",
        ],
    },
    Scenario {
        name: "don_hang",
        templates: &[
            "Mã đơn: {ORDER}\nNgười nhận: {PERSON}\nSĐT: {PHONE}\nĐịa chỉ: {ADDRESS}\nTổng tiền: {AMOUNT}",
            "Đơn {ORDER} - {MISC} món - {AMOUNT} - giao {ADDRESS} - liên hệ {PHONE}",
            "Khách hàng {PERSON} ({EMAIL}) đặt {MISC} sản phẩm ngày {DATE}, thanh toán bằng thẻ {BANK_CARD}.",
            "Xuất hóa đơn cho công ty, MST {COMPANY_TAX}, địa chỉ {ADDRESS}, người đại diện {PERSON}.",
            "Hồ sơ cũ: mã số thuế cá nhân {TAX_OLD} (cấp trước 01/7/2025), người nộp thuế {PERSON}, đơn {ORDER}.",
        ],
    },
    Scenario {
        name: "hop_dong",
        templates: &[
            "BÊN A: {PERSON}\nSố định danh cá nhân: {NATIONAL_ID}, cấp ngày {DATE}\nĐịa chỉ thường trú: {ADDRESS}\nĐiện thoại: {PHONE}",
            "BÊN B: Công ty TNHH Thương mại {COMPANY_NAME}\nMã số thuế: {COMPANY_TAX}\nĐịa chỉ: {ADDRESS}\nĐại diện: {PERSON}, hộ chiếu {PASSPORT}",
            "Hai bên thống nhất giá trị hợp đồng là {AMOUNT}, thanh toán vào tài khoản {BANK_ACCOUNT} tại {BANK}.",
            "Căn cứ Quyết định số {MISC}, hợp đồng số {ORDER} ký ngày {DATE} giữa {PERSON} và {PERSON}.",
        ],
    },
    Scenario {
        name: "crm",
        templates: &[
            "[{DATE}] Gọi cho {PERSON} ({PHONE}) - quan tâm gói {MISC}, hẹn gặp tại {ADDRESS}.",
            "Lead: {PERSON} | {EMAIL} | {PHONE} | nguồn: {URL} | giá trị dự kiến {AMOUNT}",
            "Ghi chú: khách {PERSON} đổi biển xe sang {PLATE}, cập nhật lại hồ sơ {ORDER}.",
            "Khách {PERSON} khiếu nại đơn {ORDER}, đã hoàn {AMOUNT} về tk {BANK_ACCOUNT}.",
        ],
    },
    Scenario {
        name: "bieu_mau",
        templates: &[
            "Họ và tên: {PERSON}\nNgày sinh: {DATE_OF_BIRTH}\nSố CCCD/CMND: {NATIONAL_ID}\nNơi cấp: {MISC}\nHộ chiếu: {PASSPORT}\nĐiện thoại: {PHONE}\nEmail: {EMAIL}\nĐịa chỉ: {ADDRESS}",
            "Tên chủ xe: {PERSON}\nBiển kiểm soát: {PLATE}\nĐịa chỉ: {ADDRESS}\nSố CCCD: {NATIONAL_ID}",
            "Người gửi: {PERSON}, {PHONE}\nNgười nhận: {PERSON}, {PHONE}\nĐịa chỉ nhận: {ADDRESS}\nCước: {AMOUNT}",
        ],
    },
    Scenario {
        name: "log_he_thong",
        templates: &[
            "{DATE} user={EMAIL} ip={IP} action=login status=ok version={MISC}",
            "ERROR {DATE} request_id={ORDER} ip={IP} phone={PHONE} msg=timeout",
            "Audit: {PERSON} truy cập hồ sơ {ORDER} từ {IP} lúc {DATE}.",
            // Toạ độ không cần từ khóa — khoảng giá trị đã đủ — nên một mẫu
            // cố tình không có chữ nào nói đây là vị trí.
            "{DATE} driver={PERSON} lat={GEO_LAT} lon={GEO_LON} speed={MISC}",
            "GPS {DATE}: {GEO_LAT}, {GEO_LON} — thiết bị {DEVICE_ID}",
            "Chuyến {ORDER} kết thúc tại {GEO_LAT}, {GEO_LON}, tài xế {PERSON} {PHONE}.",
        ],
    },
    // Giá trị đứng sát một con số khác mà không có dấu ngăn: tin nhắn đặt hàng và bảng
    // chép từ Excel đều viết thế. Đo riêng vì lỗi ở đây là lọt cả giá trị.
    Scenario {
        name: "so_dung_canh_nhau",
        templates: &[
            "{PERSON} {PHONE} {AGE} cái áo size M",
            "sđt {PHONE} {AMOUNT} ship chiều nay",
            "gọi {PHONE} 9h30 nhé, hoặc {PHONE}",
            "{PERSON}\t{PHONE}\t{DATE}\t{AMOUNT}",
            "stk {BANK_ACCOUNT} {BANK} {PERSON} {AMOUNT}",
            "Hotline {LANDLINE} - {PHONE}, gặp {PERSON}",
            "Bệnh nhân {PERSON} sinh ngày {DATE_OF_BIRTH} {AGE} tuổi, SĐT {PHONE}",
            "BKS {PLATE} {PHONE} gửi xe ngày {DATE}",
            "{AGE} xe {PLATE} và {PLATE} đậu sai chỗ",
            "CCCD {NATIONAL_ID} {DATE} {PERSON}",
        ],
    },
    Scenario {
        name: "nhieu_khong_pii",
        templates: &[
            "Quý {MISC}\t{AMOUNT}\t{AMOUNT}\t{AMOUNT}",
            "{AMOUNT} {AMOUNT} {AMOUNT}",
            "Tổng doanh thu tháng {MISC} đạt {AMOUNT}, tăng {MISC}% so với cùng kỳ.",
            "Đơn hàng {ORDER} ngày {DATE} gồm {MISC} sản phẩm, trị giá {AMOUNT}.",
            "Theo Quyết định số {MISC}, mức phí là {AMOUNT} kể từ ngày {DATE}.",
            "Phiên bản {MISC} phát hành ngày {DATE}, tải tại {URL}.",
            "Số lượng: {MISC}. Đơn giá: {AMOUNT}. Thành tiền: {AMOUNT}.",
            "Mã sản phẩm {MISC}, số lô {ORDER}, hạn dùng {DATE}.",
        ],
    },
    Scenario {
        name: "so_sai_cau_truc",
        templates: &[
            "Mã tham chiếu nội bộ {ID_BAD} ngày {DATE}.",
            "Số phiếu {ID_BAD}, tổng {AMOUNT}.",
            "Mã vận đơn {ID_BAD} đã bàn giao cho đối tác.",
        ],
    },
];

/// Tổng số mẫu.
pub fn template_count() -> usize {
    SCENARIOS.iter().map(|s| s.templates.len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_asks_for_about_thirty_templates() {
        assert!(template_count() >= 30, "chỉ có {} mẫu", template_count());
    }

    /// `docs/evaluation.md` nói ra hai con số này, và cái cũ đã từng trôi: tài
    /// liệu ghi 47 mẫu trong khi code đã lên 58, suốt một thời gian không ai
    /// thấy, vì hàng rào duy nhất là `>= 30` ở trên. Thêm hay bớt một mẫu là
    /// việc bình thường — nhưng khi làm, hãy sửa cả `docs/evaluation.md` rồi
    /// sửa con số ở đây.
    #[test]
    fn counts_match_the_numbers_in_docs() {
        assert_eq!(
            (SCENARIOS.len(), template_count()),
            (11, 73),
            "số tình huống hoặc số mẫu đã đổi — cập nhật `docs/evaluation.md` \
             rồi sửa con số trong test này"
        );
    }

    #[test]
    fn every_placeholder_is_known() {
        const KNOWN: &[&str] = &[
            "PERSON",
            "PHONE",
            "LANDLINE",
            "NATIONAL_ID",
            "PERSONAL_TAX",
            "OLD_ID",
            "PASSPORT",
            "COMPANY_TAX",
            "COMPANY_NAME",
            "TAX_OLD",
            "EMAIL",
            "URL",
            "IP",
            "BANK_CARD",
            "BANK_ACCOUNT",
            "SOCIAL_INSURANCE",
            "HEALTH_INSURANCE",
            "DRIVER_LICENSE",
            "DATE_OF_BIRTH",
            "DEVICE_ID",
            "AGE",
            "PLATE",
            "ADDRESS",
            "GEO_LAT",
            "GEO_LON",
            "AMOUNT",
            "ORDER",
            "DATE",
            "MISC",
            "BANK",
            "ID_BAD",
        ];
        for s in SCENARIOS {
            for t in s.templates {
                let mut rest = *t;
                while let Some(i) = rest.find('{') {
                    let j = rest[i..].find('}').expect("ngoặc nhọn phải đóng") + i;
                    let name = &rest[i + 1..j];
                    assert!(
                        KNOWN.contains(&name),
                        "`{name}` trong mẫu `{t}` chưa được định nghĩa"
                    );
                    rest = &rest[j + 1..];
                }
            }
        }
    }

    #[test]
    fn distractor_only_scenarios_exist() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        assert!(names.contains(&"nhieu_khong_pii"));
        assert!(names.contains(&"so_sai_cau_truc"));
    }
}
