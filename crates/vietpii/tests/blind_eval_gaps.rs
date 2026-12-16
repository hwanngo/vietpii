//! Những chỗ một bộ dữ liệu viết **mù** phát hiện ra.
//!
//! Mọi số chất lượng trước 12/2026 đều có chung một điểm yếu: bộ sinh dữ liệu và
//! bộ nhận dạng ở cùng một kho, do cùng một người viết, nên chúng chia nhau một
//! mô hình tư duy. Bộ dữ liệu ở mục 26 của `docs/verification.md` do một agent
//! viết mà không được đọc `crates/`, và nó tìm ra ba thiếu sót dưới đây.
//!
//! Mỗi test ở đây từng **đỏ**. Giữ chúng lại để không ai vá ngược.

use vietpii::{Engine, Entity};

fn values_of(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

// ---------------------------------------------------------------------------
// 1. Họ thiếu trong từ điển
// ---------------------------------------------------------------------------

#[test]
fn rare_surnames_are_recognized() {
    for (text, want) in [
        (
            "Đề nghị thanh toán chi phí công tác cho Ngụy Tấn Phác theo quy định.",
            "Ngụy Tấn Phác",
        ),
        (
            "Người được ủy quyền là Mạch Tuấn Hữu, thay mặt chủ hàng làm thủ tục.",
            "Mạch Tuấn Hữu",
        ),
        (
            "Danh sách tiêm chủng đợt bốn gồm Vi Minh Đạt và hai người khác.",
            "Vi Minh Đạt",
        ),
    ] {
        assert!(
            values_of(text, Entity::Person).iter().any(|v| v == want),
            "không tìm thấy `{want}` trong `{text}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 2. CCCD viết có dấu ngăn
// ---------------------------------------------------------------------------

#[test]
fn national_id_with_separators() {
    // Cách xuất file có thật: nhóm 3 số. Trước đây bị `looks_like_grouped_amount`
    // phủ quyết vì `[3,3,3,3]` trông như số tiền chia nghìn.
    for (text, want) in [
        (
            "CCCD 001 304 557 912 đã được cập nhật vào dữ liệu dân cư.",
            "001 304 557 912",
        ),
        (
            "Trường số căn cước trong tệp xuất ra là 036.188.472.905, định dạng chuỗi.",
            "036.188.472.905",
        ),
    ] {
        assert!(
            values_of(text, Entity::NationalId)
                .iter()
                .any(|v| v == want),
            "không tìm thấy `{want}` trong `{text}`"
        );
    }
}

#[test]
fn grouped_amounts_are_still_not_ids() {
    // Cổng phủ quyết phải còn nguyên tác dụng với số tiền thật: không có số 0
    // dẫn đầu, nên nó vẫn bị loại.
    for text in [
        "Tổng cộng 1.304.557.912 đồng cho cả hợp đồng.",
        "Doanh thu quý bốn đạt 123 456 789 012 đồng.",
    ] {
        assert!(
            values_of(text, Entity::NationalId).is_empty(),
            "số tiền bị nhận thành CCCD trong `{text}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 3. `sinh` đứng ngay trước ngày, không kèm `ngày`
// ---------------------------------------------------------------------------

#[test]
fn bare_sinh_before_date_is_a_birth_date() {
    for (text, want) in [
        (
            "Bệnh nhân Lữ Thị Bạch Hạnh, sinh 19/03/1957, nhập viện lúc nửa đêm.",
            "19/03/1957",
        ),
        (
            "Danh sách gồm Vi Thị Chuyền sinh 25/08/1979 và một người nữa.",
            "25/08/1979",
        ),
    ] {
        assert!(
            values_of(text, Entity::DateOfBirth)
                .iter()
                .any(|v| v == want),
            "không tìm thấy ngày sinh `{want}` trong `{text}`"
        );
    }
}

#[test]
fn sinh_inside_another_word_is_not_a_birth_date() {
    // `sinh` trống là từ khóa nguy hiểm: nó nằm trong `học sinh`, `sinh viên`,
    // `nơi sinh`, `phát sinh`, `sinh hoạt`. Không được nhận ngày ở những câu này.
    for text in [
        "Học sinh phải nộp đơn trước 10/12/2026 theo thông báo của trường.",
        "Sinh viên đăng ký môn học từ 05/01/2027 trên cổng thông tin.",
        "Nơi sinh ghi trong hồ sơ khác với giấy tờ lập ngày 20/07/2028.",
        "Chi phí phát sinh trong kỳ được chốt vào 31/12/2026.",
        "Lịch sinh hoạt chi bộ tháng này dời sang 15/08/2027.",
    ] {
        assert!(
            values_of(text, Entity::DateOfBirth).is_empty(),
            "ngày thường bị nhận thành ngày sinh trong `{text}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 4. Tên cơ sở kinh doanh bị đọc thành tên người
// ---------------------------------------------------------------------------

#[test]
fn shop_names_are_not_people() {
    // `tiem` đã có trong `address_cues.txt`, nhưng từ khóa khớp theo **hậu tố**
    // của đoạn ngay trước ứng viên, nên `Tiệm vàng X` không chạm được `tiem`:
    // `vàng` chen vào giữa. Cần cụm cụ thể, đúng lối file đó vẫn làm với
    // `nha sach`, `quan ca phe`.
    for text in [
        "Tiệm vàng Kim Hoàn Lệ Trâm nhận đổi trang sức cũ trong tháng Chạp.",
        "Hiệu vàng Bảo Tín Mỹ Hà mở cửa lại từ đầu tuần.",
        "Tiệm bánh Minh Châu Anh đổi địa điểm sang phố bên.",
        "Tiệm thuốc Hồng Phúc An bán đúng giá niêm yết.",
        "Quán cơm Tám Ngọ Lan đông khách vào buổi trưa.",
        "Nhà xe Hoàng Thị Mai Anh chạy tuyến liên tỉnh mỗi ngày.",
    ] {
        assert!(
            values_of(text, Entity::Person).is_empty(),
            "tên cơ sở bị nhận thành tên người trong `{text}`"
        );
    }
}

#[test]
fn people_near_shops_are_still_found() {
    // Lớp chặn không được ăn lan sang tên người thật đứng gần đó.
    for (text, want) in [
        (
            "Tiệm vàng Kim Hoàn do Nguyễn Văn Trác làm chủ từ năm ngoái.",
            "Nguyễn Văn Trác",
        ),
        (
            "Chủ tiệm là Phan Thị Tố Uyển, đã nộp đủ giấy tờ đăng ký.",
            "Phan Thị Tố Uyển",
        ),
    ] {
        assert!(
            values_of(text, Entity::Person).iter().any(|v| v == want),
            "mất tên người `{want}` trong `{text}`"
        );
    }
}

/// Nhãn của một thực thể **không thể nhận** dãy số này thì không được phủ quyết nó.
///
/// `PHONE_RIVALS` có lý của nó: một dãy 10 chữ số vừa là đầu số di động hợp lệ
/// vừa là MST doanh nghiệp hợp lệ, nên khi văn bản nói "công ty" thì giả thiết
/// điện thoại phải bị trừ. Nhưng hình phạt ấy từng áp cho **mọi** độ dài.
///
/// `028 3812 4477` là số cố định 11 chữ số. `company_tax` loại dãy 11 số ngay ở
/// dòng đầu, `looks_like_social_id` đòi đúng 10 số — không đối thủ nào trong
/// danh sách nhận nổi dãy này. Vậy mà `chi nhanh` vẫn boost `CompanyTaxId` 0,30
/// và dìm số điện thoại xuống dưới ngưỡng, nên cả câu không còn thực thể nào.
#[test]
fn an_impossible_rival_cannot_veto_a_phone() {
    let got = values_of(
        "Số cố định của chi nhánh: 028 3812 4477, máy nhánh 104.",
        Entity::Phone,
    );
    assert_eq!(got, vec!["028 3812 4477"]);
}

/// Hình phạt đối thủ vẫn phải giữ nguyên ở **đúng** ca nó sinh ra để xử lý.
///
/// Đây là mặt kia của `an_impossible_rival_cannot_veto_a_phone`: nới lỏng quá
/// tay thì `0342027564` cạnh chữ "công ty" quay lại thành số điện thoại.
#[test]
fn a_possible_rival_still_vetoes_a_phone() {
    assert!(
        values_of("Công ty TNHH ABC, mã số thuế 0342027564", Entity::Phone).is_empty(),
        "MST doanh nghiệp 10 số phải vẫn thắng giả thiết điện thoại"
    );
}

/// IPv6 phải được nhận; nó từng không có đường nào để được nhận.
///
/// IPv4 đi qua `DigitRun`, vốn chỉ gộp chữ số và dấu phân cách. IPv6 có dấu hai
/// chấm và chữ hex nên nó không bao giờ thành một dãy chữ số, và không ai viết
/// đường riêng cho nó.
#[test]
fn ipv6_is_recognised() {
    assert_eq!(
        values_of(
            "Bản ghi IPv6 cho phiên này là 2001:db8:0:1234::9f2a.",
            Entity::IpAddress
        ),
        vec!["2001:db8:0:1234::9f2a"],
        "dấu chấm cuối câu phải bị cắt khỏi địa chỉ"
    );
}

/// Và đoạn mã Rust dán vào văn bản thì **không** được coi là địa chỉ IPv6.
///
/// `std::net` chứa `d::`, mà `d::` parse thành `000d::` hợp lệ. Không có hàng
/// rào bốn chữ số hex thì mọi đường dẫn module đều bị che.
#[test]
fn a_rust_path_is_not_an_ipv6_address() {
    assert!(
        values_of(
            "use std::net::Ipv6Addr; std::collections::HashMap::new()",
            Entity::IpAddress
        )
        .is_empty()
    );
}

/// PII trong query string không được biến mất.
///
/// `Entity::Url` trùm cả URL và từng nuốt mọi thứ nằm trong, rồi chính nó bị
/// lọc ra vì URL không thuộc bộ mặc định — nên cả hai giá trị dưới đây ra rỗng,
/// dù engine nhận đúng cả hai khi tắt URL. Query string là một trong những
/// đường rò PII phổ biến nhất.
#[test]
fn pii_inside_a_query_string_survives_the_url_annotation() {
    let url = "https://crm.example.vn/khach-hang?sdt=0912345678&cccd=079123456789";
    assert_eq!(values_of(url, Entity::Phone), vec!["0912345678"]);
    assert_eq!(values_of(url, Entity::NationalId), vec!["079123456789"]);

    // Và phép che phải giữ nguyên khung URL, chỉ thay giá trị.
    assert_eq!(
        Engine::rules_only().redact_default(url).text,
        "https://crm.example.vn/khach-hang?sdt=<PHONE_1>&cccd=<NATIONAL_ID_1>"
    );
}

/// Mặt kia: một URL **không** chứa PII vẫn phải còn là một kết quả URL.
#[test]
fn a_clean_url_is_still_reported() {
    let engine = Engine::builder()
        .entities([Entity::Url])
        .build()
        .expect("bộ thực thể chỉ có URL phải dựng được");
    let found = engine.analyze("Xem tại https://example.vn/huong-dan/cai-dat nhé.");
    assert_eq!(
        found.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(),
        vec!["https://example.vn/huong-dan/cai-dat"]
    );
}

/// PII chấm **dưới** 0,70 nằm trong URL cũng phải sống sót.
///
/// Lần vá đầu chỉ bỏ `Entity::Url` khỏi vai trò container, nên nó vẫn tranh chỗ
/// theo điểm — mà điểm của nó cố định 0,70. `Person 0,67` thua đúng 0,03, rồi
/// URL bị lọc ra vì không thuộc bộ mặc định, nên cả URL ra rỗng. PHONE 1,00,
/// EMAIL 0,85 và NATIONAL_ID 0,95 đều trên 0,70 nên khuyết điểm ấy không lộ ra.
#[test]
fn pii_scoring_below_the_url_still_wins() {
    let engine = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine có giải percent-encoding phải dựng được");
    // Khóa truy vấn trung tính, cố ý: `ho_ten=` nay là từ khóa ngữ cảnh (xem
    // `PATTERNS` trong `context.rs`) và nó kéo tên lên 1,00 — trên 0,70 thì ca
    // này không còn kiểm được cái nó sinh ra để canh. `q=` giữ tên ở 0,67.
    let found = engine.analyze("https://api.example.vn/v2/kyc?q=Tran%20Thi%20Mai%20Khuyen");
    let names: Vec<&str> = found
        .iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| f.text.as_str())
        .collect();
    assert_eq!(names, vec!["Tran%20Thi%20Mai%20Khuyen"]);
    assert!(
        found.iter().any(|f| f.score < 0.70),
        "ca này chỉ có nghĩa khi PII thật sự chấm dưới điểm cố định của URL"
    );
}

/// Và khóa truy vấn **có nghĩa** thì phải được tính là từ khóa ngữ cảnh.
///
/// Cùng một URL, chỉ khác tên tham số: `ho_ten=` kéo tên lên 1,00 và
/// `ngay_sinh=` làm ngày tháng thành `DATE_OF_BIRTH`. Trước khi `PATTERNS` sinh
/// biến thể gạch dưới, cả hai nhãn này không khớp gì cả — văn xuôi viết `ho ten`
/// thì nhận, query string viết `ho_ten` thì không.
#[test]
fn snake_case_query_keys_count_as_context() {
    let engine = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine có giải percent-encoding phải dựng được");
    let found = engine.analyze(
        "https://api.example.vn/v2/kyc?ho_ten=Tran%20Thi%20Mai%20Khuyen&ngay_sinh=1985-03-15",
    );
    let mut got: Vec<(Entity, &str)> = found.iter().map(|f| (f.entity, f.text.as_str())).collect();
    got.sort_by_key(|(_, t)| *t);
    assert_eq!(
        got,
        vec![
            (Entity::DateOfBirth, "1985-03-15"),
            (Entity::Person, "Tran%20Thi%20Mai%20Khuyen"),
        ],
        "{found:?}"
    );
}

/// Tiêu đề cột của bảng gạch đứng làm ngữ cảnh cho giá trị ở cùng cột.
///
/// `LEFT_WINDOW` là 56 byte, nên chỉ hàng ngay dưới tiêu đề mới lọt cửa sổ. Từ
/// hàng thứ hai trở đi, `7912345678` và `0309887766` quay về thành `PHONE` —
/// vừa bị tính bỏ sót `SOCIAL_INSURANCE` vừa bị tính báo thừa `PHONE`, phạt hai
/// lần cho một lần đọc sai nhãn.
#[test]
fn a_column_header_labels_the_values_under_it() {
    let table = "| STT | Nhân viên | Ngày sinh | BHXH | GPLX |\n\
                 | 1 | Võ Thị Hồng Nhung | 15-3-1985 | 7912345678 | 260987654321 |\n\
                 | 2 | Đinh Nhâm | 1985-03-15 | 0122334455 | 790123456789 |\n\
                 | 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |\n";
    assert_eq!(
        values_of(table, Entity::SocialInsurance),
        vec!["7912345678", "0122334455", "0309887766"],
        "cả ba cột BHXH phải đọc ra bảo hiểm xã hội"
    );
    assert_eq!(
        values_of(table, Entity::DriverLicense),
        vec!["260987654321", "790123456789"]
    );
    assert!(
        values_of(table, Entity::Phone).is_empty(),
        "không giá trị nào trong cột BHXH được đọc thành số điện thoại"
    );
}

/// Tiêu đề chỉ có tác dụng trong **cùng một cột**.
///
/// Nếu không so cột mà chỉ cần "có chữ BHXH ở đâu đó phía trên" thì mọi số trong
/// bảng đều thành bảo hiểm xã hội.
///
/// Các ô phải đủ rộng để đẩy `BHXH` ra ngoài `LEFT_WINDOW` (56 byte). Bảng hẹp
/// thì `0987654321` ở cột "Ghi chú" **cũng** ra `SOCIAL_INSURANCE` — nhưng qua
/// cửa sổ byte sẵn có, không qua tiêu đề cột, nên ca hẹp không nói được gì về
/// tính năng này. Ghi lại ở `a_keyword_in_another_cell_still_leaks` để khỏi
/// nhầm là lỗi mới.
#[test]
fn a_column_header_does_not_leak_sideways() {
    let table = "| Nhân viên của phòng tổ chức cán bộ | BHXH | Ghi chú thêm của bộ phận |\n\
                 | Đinh Nhâm công tác tại phòng A | 0122334455 | 0987654321 |\n";
    assert_eq!(
        values_of(table, Entity::SocialInsurance),
        vec!["0122334455"]
    );
}

/// Từ khóa ở ô này **không** cộng điểm cho giá trị ở ô khác.
///
/// `BHXH` cách `0987654321` chừng 40 byte, dưới `LEFT_WINDOW`, nên trước đây số
/// ở cột "Ghi chú" cũng được cộng điểm bảo hiểm xã hội. Trong một bảng có hàng
/// tiêu đề, các ô là những trường độc lập, nên cửa sổ byte bị bó vào trong chính
/// ô chứa dãy số.
///
/// Đây là ca HẸP, cố ý: ô đủ hẹp để `BHXH` lọt cửa sổ. Ca rộng
/// (`a_column_header_does_not_leak_sideways`) không kiểm được điều này, vì ở đó
/// từ khóa nằm ngoài tầm với sẵn rồi.
#[test]
fn a_keyword_in_another_cell_does_not_leak() {
    let table = "| Nhân viên | BHXH | Ghi chú |\n\
                 | Đinh Nhâm | 0122334455 | 0987654321 |\n";
    assert_eq!(
        values_of(table, Entity::SocialInsurance),
        vec!["0122334455"]
    );
}

/// Bảng khoá–giá trị **không** bị bó, vì nhãn của nó nằm ở ô bên cạnh.
///
/// Đây là lý do việc bó phải gác sau điều kiện "tìm thấy hàng tiêu đề", chứ
/// không áp cho mọi hàng gạch đứng: bó hết thì chữa được rò xuyên ô và phá đúng
/// cái bảng này, nơi `Số BHXH` ở ô trước là nhãn thật của giá trị.
#[test]
fn a_key_value_row_still_reads_the_label_beside_it() {
    assert_eq!(
        values_of("| Số BHXH | 0309887766 |\n", Entity::SocialInsurance),
        vec!["0309887766"]
    );
}

// ---------------------------------------------------------------------------
// 6. Một span địa chỉ tham lam nuốt mất ba nhãn
// ---------------------------------------------------------------------------

/// Một dòng biểu mẫu đủ bốn trường phải ra bốn thực thể, không phải một.
///
/// Trước đây cả dòng này ra **đúng một** `ADDRESS` trải từ chữ đầu đến chữ cuối:
/// nới trái lấy mọi token viết hoa nên nó trèo qua cả họ tên, còn nới phải thì
/// không chặn dãy số dài nào cả. Hậu quả không phải một span xấu mà là ba nhãn
/// biến mất — `PERSON`, `PHONE`, `PERSONAL_TAX_ID` — và cái nuốt chúng mang nhãn
/// sai. Đây là nguồn lỗi đắt nhất trong bộ viết tay: ba bỏ sót từ một mẫu.
#[test]
fn an_address_span_does_not_eat_its_neighbours() {
    let line =
        "Nguyễn Hoàng Nghĩa, 25/7 Tân Thịnh, P.12, Q.Bình Thạnh, TP.HCM, 0987654321, 8123456789";
    assert_eq!(values_of(line, Entity::Person), vec!["Nguyễn Hoàng Nghĩa"]);
    assert_eq!(values_of(line, Entity::Phone), vec!["0987654321"]);
    let addr = values_of(line, Entity::Address);
    assert_eq!(addr.len(), 1, "{addr:?}");
    assert!(addr[0].starts_with("25/7"), "{addr:?}");
    assert!(addr[0].ends_with("TP.HCM"), "{addr:?}");
}

// ---------------------------------------------------------------------------
// 7. Ngày sinh trong bảng không đọc tiêu đề cột
// ---------------------------------------------------------------------------

/// Cột `Ngày sinh` của một bảng gạch đứng phải đặt nhãn cho cả cột.
///
/// `BHXH` và `GPLX` ở cùng hàng ấy đã đọc được tiêu đề cột từ trước, còn ngày
/// sinh thì không: nó là recognizer số duy nhất gọi thẳng `Context::boost` thay
/// vì đi qua helper có tra bảng. Hậu quả là bốn bỏ sót trong một bảng bốn hàng,
/// trong khi hai cột bên cạnh cùng bảng ấy đều nhận đúng.
#[test]
fn a_birth_date_column_header_labels_the_whole_column() {
    let table = "| STT | Nhân viên | Ngày sinh | BHXH | GPLX |\n\
                 | 1 | Võ Thị Hồng Nhung | 15-3-1985 | 7912345678 | 260987654321 |\n\
                 | 2 | Đinh Nhâm | 1985-03-15 | 0122334455 | 790123456789 |\n\
                 | 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |\n\
                 | 4 | Nay Phôn | 02/09/2001 | | 820112233445 |\n";
    let got = values_of(table, Entity::DateOfBirth);
    for want in ["15-3-1985", "1985-03-15", "15.03.1985", "02/09/2001"] {
        assert!(got.iter().any(|v| v == want), "thiếu `{want}`: {got:?}");
    }
}

/// Một cột ngày tháng **không** tên là ngày sinh thì vẫn không phải ngày sinh.
///
/// Cổng từ khóa là thứ duy nhất tách ngày sinh khỏi mọi ngày khác; đọc tiêu đề
/// cột không được phép nới cổng ấy ra thành "mọi ngày trong bảng".
#[test]
fn a_date_column_without_a_birth_header_stays_unlabelled() {
    let table = "| Mã đơn | Khách | Ngày giao |\n\
                 | DH-01 | Nguyễn Văn Á | 15/03/1985 |\n\
                 | DH-02 | Trần Văn Bê | 02/09/2001 |\n";
    assert!(
        values_of(table, Entity::DateOfBirth).is_empty(),
        "{:?}",
        values_of(table, Entity::DateOfBirth)
    );
}

// ---------------------------------------------------------------------------
// 8. Sổ tiết kiệm cũng mang một số tài khoản
// ---------------------------------------------------------------------------

/// "Sổ tiết kiệm số …" là một nhãn tài khoản đầy đủ, mà bảng từ khóa bỏ sót.
#[test]
fn a_savings_passbook_number_is_a_bank_account() {
    for text in [
        "Sổ tiết kiệm số 0481000112233 đã đáo hạn hôm qua.",
        "Sổ tiết kiệm 0481000112233 mở tại phòng giao dịch gần nhà.",
    ] {
        assert_eq!(
            values_of(text, Entity::BankAccount),
            vec!["0481000112233"],
            "trong `{text}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 9. Mã vùng viết trong ngoặc cắt đứt số điện thoại
// ---------------------------------------------------------------------------

/// `(028) 3812 4477` là cách viết số cố định phổ biến nhất ở Việt Nam.
///
/// `)` không phải dấu ngăn, nên dãy dừng ở `028` và phần còn lại thành một dãy
/// tám số: cả hai đều không phải số điện thoại, và nhãn biến mất. Span phải phủ
/// cả cặp ngoặc, vì che mà bỏ lại `(028)` thì mã vùng vẫn đọc được.
#[test]
fn a_parenthesised_area_code_belongs_to_the_number() {
    for (text, want) in [
        (
            "Số fax cũ (028) 3812 4478 đã ngừng sử dụng từ năm ngoái.",
            "(028) 3812 4478",
        ),
        (
            "Trong chữ ký email có (+84) 912 345 678 kèm một địa chỉ Zalo.",
            "(+84) 912 345 678",
        ),
    ] {
        assert_eq!(values_of(text, Entity::Phone), vec![want], "trong `{text}`");
    }
}

/// `)` chỉ nối khi chính dãy ấy mở bằng `(`.
///
/// Biến `)` thành dấu ngăn thông thường thì mọi dấu đóng trong văn bản nối hai
/// con số không liên quan với nhau.
#[test]
fn a_closing_bracket_alone_joins_nothing() {
    for text in [
        "Phiên bản ứng dụng 10.4.2 (build 20261105) đã lên cửa hàng.",
        "Xem mục 3 (trang 28) 3812 4477 là số cũ của phòng kế toán",
    ] {
        assert!(
            !values_of(text, Entity::Phone)
                .iter()
                .any(|v| v.contains(')')),
            "nối nhầm qua dấu đóng trong `{text}`: {:?}",
            values_of(text, Entity::Phone)
        );
    }
}

// ---------------------------------------------------------------------------
// 10. Thẻ American Express dài 15 số, không phải 16
// ---------------------------------------------------------------------------

/// Cổng độ dài `16..=19` bỏ sót cả một mạng thẻ, và `is_imei` thì nhặt lấy.
///
/// Một dãy 15 số qua được Luhn khớp cả hai giả thiết, nên cùng một dãy vừa là
/// một bỏ sót `BANK_CARD` vừa là một báo thừa `DEVICE_ID`.
#[test]
fn a_fifteen_digit_amex_number_is_a_card() {
    let text = "Thẻ mười lăm số 378282246310005 cũng cần được nhận diện.";
    assert_eq!(values_of(text, Entity::BankCard), vec!["378282246310005"]);
    assert!(values_of(text, Entity::DeviceId).is_empty());
}

/// Không có nhãn thẻ thì dãy ấy vẫn thuộc về `DEVICE_ID`.
///
/// Danh mục Reporting Body Identifier (GSMA TS.06 phụ lục A) chỉ cấp cho đối
/// tác, nên không kiểm được 34/37 có phải đầu IMEI hợp lệ không. Không kiểm
/// được thì để ngữ cảnh quyết, và khi không có ngữ cảnh thì giữ nguyên nhãn cũ.
#[test]
fn a_bare_fifteen_digit_run_stays_a_device_id() {
    let text = "Thiết bị ghi nhận 378282246310005 trong nhật ký hệ thống.";
    assert_eq!(values_of(text, Entity::DeviceId), vec!["378282246310005"]);
    assert!(values_of(text, Entity::BankCard).is_empty());
}

// ---------------------------------------------------------------------------
// 11. Thẻ BHYT in cách nhóm, đúng như in trên thẻ thật
// ---------------------------------------------------------------------------

/// `HC4 79 0123456789` là cách in chính thức trên tấm thẻ.
///
/// Ba nhóm ấy đúng là ba phần của mã, nhưng lượt tách từ cắt theo dấu cách nên
/// không token nào dài 15 ký tự — cổng độ dài cũ bỏ qua cả cách in của chính
/// cái thẻ mà nó đi nhận.
#[test]
fn a_health_card_printed_in_groups_is_still_a_health_card() {
    let text = "Trên thẻ BHYT, mã được in cách nhóm: HC4 79 0123456789.";
    assert_eq!(
        values_of(text, Entity::HealthInsurance),
        vec!["HC4 79 0123456789"]
    );
}

/// Gộp nhóm không được cắt giữa một dãy dài hơn.
#[test]
fn a_longer_digit_run_is_not_a_grouped_health_card() {
    for text in [
        "Mã lô HC4 79 01234567890 trong bảng tồn kho",
        "Mã lô HC4 790 123456789 trong bảng tồn kho",
    ] {
        assert!(
            values_of(text, Entity::HealthInsurance).is_empty(),
            "trong `{text}`: {:?}",
            values_of(text, Entity::HealthInsurance)
        );
    }
}

// ---------------------------------------------------------------------------
// 12. Email viết tránh bot vẫn là một địa chỉ đọc được
// ---------------------------------------------------------------------------

/// `(at)` và `(dot)` tồn tại để người đọc được mà máy thì không.
///
/// Với một bộ che PII thì vế đầu mới là vế quan trọng. `emails` neo vào `@` —
/// đúng thứ cách viết này cố ý bỏ đi — nên nhãn biến mất hoàn toàn.
#[test]
fn an_anti_bot_email_is_still_an_email() {
    for (text, want, norm) in [
        (
            "Địa chỉ thư ghi dạng viết tránh bot: thuyen.dao (at) example (dot) net.",
            "thuyen.dao (at) example (dot) net",
            "thuyen.dao@example.net",
        ),
        (
            "Liên hệ mai.khuyen84 [at] example [dot] com nhé",
            "mai.khuyen84 [at] example [dot] com",
            "mai.khuyen84@example.com",
        ),
        // Chỉ thay mỗi `@`, giữ nguyên dấu chấm thật.
        (
            "Thư gửi về ten (at) example.net trước thứ sáu",
            "ten (at) example.net",
            "ten@example.net",
        ),
    ] {
        let got: Vec<_> = Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| f.entity == Entity::Email)
            .collect();
        assert_eq!(got.len(), 1, "trong `{text}`: {got:?}");
        assert_eq!(got[0].text, want);
        assert_eq!(got[0].normalized.as_deref(), Some(norm));
    }
}

/// `at` trong ngoặc mà hai bên không dựng nổi một địa chỉ thì không phải email.
///
/// Cặp ngoặc là điều kiện cần, không phải điều kiện đủ: chuỗi dựng lại còn phải
/// khớp trọn vẹn `EMAIL`, nên tên miền thiếu dấu chấm là trượt.
#[test]
fn a_bracketed_at_that_builds_no_address_is_not_an_email() {
    for text in [
        "Giá 50 (at) 3 nghìn một cái",
        "Hẹn gặp ở quán (at) tầng 3 toà nhà",
        "Ghi chú (at) phần cuối biểu mẫu",
    ] {
        assert!(
            values_of(text, Entity::Email).is_empty(),
            "trong `{text}`: {:?}",
            values_of(text, Entity::Email)
        );
    }
}

// ---------------------------------------------------------------------------
// 13. Hai thực thể bị dán liền thành một dãy số
// ---------------------------------------------------------------------------

/// Nối hai cột khi xuất file thì hai nhãn mất trắng, không phải sai biên.
///
/// Dấu phân cách — thứ duy nhất chứng minh được ranh giới — chính là thứ bị xóa,
/// nên bằng chứng phải đến từ chỗ khác: cả hai nửa cùng qua phép kiểm cấu trúc
/// của riêng nó, và chỉ tách được đúng một cách.
#[test]
fn two_entities_glued_into_one_run_are_split() {
    let text = "0791234567890912345678 bị dán liền nhau khi nối hai cột trong Excel";
    assert_eq!(values_of(text, Entity::NationalId), vec!["079123456789"]);
    assert_eq!(values_of(text, Entity::Phone), vec!["0912345678"]);
}

/// Dãy không tách được thành hai nửa hợp cấu trúc thì để nguyên.
#[test]
fn a_long_run_without_a_valid_split_stays_whole() {
    for text in [
        "Số tham chiếu 012233445501223344550 của đơn",
        "Mã lô 123456789012345678901234 trong kho",
        "Mã vận đơn 00000000000000000000 đã giao",
        // 23 số: mọi cách tách đều để lại một nửa sai độ dài hoặc sai cấu trúc.
        "Chuỗi 07912345678909123456781 trong tệp xuất",
    ] {
        let got: Vec<_> = Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| matches!(f.entity, Entity::NationalId | Entity::Phone))
            .map(|f| f.text)
            .collect();
        assert!(got.is_empty(), "trong `{text}`: {got:?}");
    }
}

/// Dãy có dấu ngăn bên trong **không** đi qua luật này.
///
/// Ở đó chính dấu ngăn là ranh giới và `digit_runs` đã xử lý; điểm cũng phải là
/// điểm đầy đủ, không bị trừ, vì không có gì phải suy luận.
#[test]
fn a_separated_pair_is_not_treated_as_glued() {
    let text = "079123456789 0912345678 viết cách nhau";
    let got: Vec<_> = Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| matches!(f.entity, Entity::NationalId | Entity::Phone))
        .collect();
    assert_eq!(got.len(), 2, "{got:?}");
    for f in &got {
        assert!(
            f.score > 0.50,
            "điểm bị trừ như dãy dán liền: {:?} {:.2}",
            f.entity,
            f.score
        );
    }
}

/// Tách được **hai cách** thì không tách cách nào.
///
/// `0371075146080325250640` cắt ở vị trí 10 cho `0371075146` (đầu số di động có
/// trong quy hoạch) cộng `080325250640` (CCCD hợp cấu trúc), còn cắt ở vị trí 12
/// cho `037107514608` (cũng là CCCD hợp cấu trúc) cộng `0325250640` (cũng là đầu
/// số có trong quy hoạch). Hai cách có bằng chứng ngang nhau, tức không cách nào
/// có bằng chứng — và nhầm chỗ cắt thì hai span đều sai.
#[test]
fn an_ambiguous_split_yields_nothing() {
    let text = "Chuỗi 0371075146080325250640 trong tệp xuất";
    let got: Vec<_> = Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| matches!(f.entity, Entity::NationalId | Entity::Phone))
        .map(|f| f.text)
        .collect();
    assert!(got.is_empty(), "{got:?}");
}

/// Chỉ đầu số **có trong quy hoạch kho số** mới được dự phần.
///
/// `019064082520553845346` tách được nếu cho dạng 11 số kiểu cũ (01xx) dự phần:
/// `01906408252` + `0553845346`. Dạng ấy nhận gần như mọi dãy 11 số mở đầu bằng
/// `01`, nên cho nó vào thì luật này mất đúng cái tính chất khiến nó an toàn.
#[test]
fn only_a_prefix_in_the_numbering_plan_may_take_part() {
    for text in [
        "Chuỗi 019064082520553845346 trong tệp xuất",
        "Chuỗi 00118803767801415252130 trong tệp xuất",
        "Chuỗi 051838231402892821466 trong tệp xuất",
    ] {
        let got: Vec<_> = Engine::rules_only()
            .analyze(text)
            .into_iter()
            .filter(|f| matches!(f.entity, Entity::NationalId | Entity::Phone))
            .map(|f| f.text)
            .collect();
        assert!(got.is_empty(), "trong `{text}`: {got:?}");
    }
}
