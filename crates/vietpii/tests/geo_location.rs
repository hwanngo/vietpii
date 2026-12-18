//! Toạ độ vị trí.
//!
//! Điều 4 NĐ 356/2025/NĐ-CP xếp *"vị trí của cá nhân được xác định qua dịch vụ
//! định vị"* vào dữ liệu cá nhân **nhạy cảm**. Chỗ nó rò rỉ nhiều nhất là đúng
//! loại dữ liệu thư viện này nhắm tới — log ứng dụng di động, payload JSON, bản
//! ghi chuyến xe:
//!
//! ```text
//! {"driver_id":1182,"lat":10.762622,"lon":106.660172,"t":"2026-12-18T08:14:02"}
//! ```
//!
//! Bằng chứng chính là **khoảng giá trị**, không phải từ khóa: vĩ độ và kinh độ
//! của Việt Nam nằm trong hai khoảng rời nhau, nên một cặp rơi đúng vào chúng
//! theo một trong hai thứ tự là chuyện khó xảy ra tình cờ. Ngoài khung Việt Nam
//! thì khoảng giá trị rộng đến mức vô nghĩa, nên ở đó phải có từ khóa.

use vietpii::{Engine, Operator, entity::Entity};

fn geo(text: &str) -> Vec<(f32, String)> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::GeoLocation)
        .map(|f| (f.score, f.text.clone()))
        .collect()
}

fn best(text: &str) -> f32 {
    geo(text).into_iter().map(|(s, _)| s).fold(0.0, f32::max)
}

#[test]
fn a_coordinate_pair_inside_vietnam_needs_no_keyword() {
    // Sài Gòn. Không một chữ nào nói đây là toạ độ; chỉ khoảng giá trị nói.
    let found = geo("Ghi nhận 10.762622, 106.660172 lúc 8h");
    assert_eq!(found.len(), 2, "một cặp phải cho hai kết quả: {found:?}");
    assert!(found.iter().all(|(s, _)| *s >= 0.55), "{found:?}");
    assert_eq!(found[0].1, "10.762622");
    assert_eq!(found[1].1, "106.660172");
}

#[test]
fn a_keyword_lifts_it_further() {
    assert!(best("vị trí 10.762622, 106.660172") > best("Ghi nhận 10.762622, 106.660172"));
    assert!(best("toạ độ GPS: 21.028511,105.804817") >= 0.90);
}

#[test]
fn the_geojson_order_works_too() {
    // GeoJSON viết [kinh độ, vĩ độ] — ngược với hầu hết API. Hai khoảng giá trị
    // rời nhau nên không phải đoán thứ tự.
    assert!(best(r#"{"coordinates":[106.660172,10.762622]}"#) >= 0.55);
}

#[test]
fn json_keys_between_the_numbers_do_not_break_the_pair() {
    assert!(best(r#"{"lat":10.762622,"lon":106.660172}"#) >= 0.55);
    assert!(best("latitude: 16.047079, longitude: 108.206230") >= 0.55);
    assert!(best("geo:10.762622,106.660172") >= 0.55);
}

#[test]
fn redacting_keeps_the_key_that_names_the_second_number() {
    // Một span phủ cả cặp sẽ nuốt mất khóa `"lon"`, và bản đã che không còn nói
    // được rằng ở đó từng có một kinh độ.
    let out = Engine::rules_only().redact(
        r#"{"lat":10.762622,"lon":106.660172}"#,
        &Operator::Pseudonymize { key: None },
    );
    assert_eq!(
        out.text,
        r#"{"lat":<GEO_LOCATION_1>,"lon":<GEO_LOCATION_2>}"#
    );
    assert_eq!(out.restore(), r#"{"lat":10.762622,"lon":106.660172}"#);
}

#[test]
fn a_foreign_coordinate_needs_a_keyword() {
    // Người Việt đi nước ngoài thì toạ độ của họ vẫn là dữ liệu vị trí của họ,
    // nên bỏ hẳn là sai. Nhưng `|vĩ độ| <= 90` rộng đến mức gần như mọi cặp số
    // thập phân đều lọt, nên tự nó không thể là bằng chứng.
    assert_eq!(geo("tỷ giá 48.8566, 2.3522 hôm nay").len(), 0);
    assert!(best("vị trí 48.8566, 2.3522") >= 0.40, "Paris, có từ khóa");
    assert!(
        best("toạ độ -33.8688, 151.2093") >= 0.40,
        "Sydney, nam bán cầu"
    );
}

#[test]
fn vietnamese_thousand_separators_are_not_coordinates() {
    // Dấu chấm trong tiếng Việt là dấu phần nghìn. `10.762.622` là mười triệu,
    // và nhóm đủ ba chữ số đã bị loại vì dãy có ba nhóm chứ không phải hai.
    assert_eq!(geo("doanh thu 10.762.622, 106.660.172 đồng").len(), 0);
    // Đúng ba chữ số sau dấu chấm thì thật sự nhập nhằng, nên phải có từ khóa.
    assert_eq!(geo("số liệu 10.762, 106.660").len(), 0);
    assert!(best("toạ độ 10.762, 106.660") >= 0.40);
}

#[test]
fn a_log_writes_the_pair_with_keys_and_no_comma() {
    // Cách log viết nhiều nhất. Bản đầu của cổng dấu ngăn đòi đúng một dấu
    // phẩy, và riêng dạng này làm recall trên bộ sinh dừng ở 0,663.
    assert!(best("2026-12-18 driver=1182 lat=10.762622 lon=106.660172 speed=31") >= 0.55);
    assert!(best("lat=21.028511 lng=105.804817") >= 0.55);
}

#[test]
fn a_bare_space_is_not_enough_to_pair_two_numbers() {
    // Không dấu phẩy, không tên khóa: hai ô cạnh nhau trong một bảng trông y hệt.
    assert_eq!(geo("10.762622 106.660172").len(), 0);
}

#[test]
fn a_version_number_glued_to_a_name_is_not_a_place() {
    assert_eq!(geo("nâng từ v1.2345, 6.7890 lên bản mới").len(), 0);
}

#[test]
fn an_ip_address_stays_an_ip_address() {
    let findings = Engine::rules_only().analyze("ipv4 192.168.1.1");
    assert!(findings.iter().any(|f| f.entity == Entity::IpAddress));
    assert!(findings.iter().all(|f| f.entity != Entity::GeoLocation));
}

#[test]
fn a_lone_number_invents_nothing() {
    assert_eq!(geo("nhiệt độ 36.5 độ").len(), 0);
    assert_eq!(geo("vị trí 10.762622").len(), 0);
}

#[test]
fn da_lat_is_not_a_coordinate_keyword() {
    // `lat` và `lon` cố tình không nằm trong bảng từ khóa: đã bỏ dấu thì `Lạt`
    // của Đà Lạt chính là `lat`, và biên từ không cứu được vì đó là cả từ.
    assert_eq!(geo("Đà Lạt 48.8566, 2.3522").len(), 0);
}
