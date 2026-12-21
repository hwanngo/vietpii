//! CSV và TSV: nhãn của mọi giá trị nằm ở dòng tiêu đề.
//!
//! Mọi giá trị ở đây đều bịa. Chúng chỉ đúng **dạng**.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, text[f.start..f.end].to_string()))
        .collect()
}

/// Hàng thứ ba mươi phải đọc được y như hàng đầu.
#[test]
fn the_header_labels_every_row_of_its_column() {
    for sep in [",", ";", "\t"] {
        let header = [
            "ma_don",
            "ngay_sinh",
            "so_tai_khoan",
            "so_bhxh",
            "gplx",
            "ngay_tao",
        ];
        let row = [
            "100000000001",
            "15/03/1985",
            "19036886612013",
            "0309887766",
            "790123456789",
            "02/09/2026",
        ];
        let mut text = header.join(sep);
        for _ in 0..30 {
            text.push('\n');
            text.push_str(&row.join(sep));
        }
        let want = [
            (Entity::DateOfBirth, "15/03/1985".to_string()),
            (Entity::BankAccount, "19036886612013".to_string()),
            (Entity::SocialInsurance, "0309887766".to_string()),
            (Entity::DriverLicense, "790123456789".to_string()),
        ];
        let got = found(&text);
        assert_eq!(got.len(), 30 * want.len(), "{sep:?}");
        for r in got.chunks(want.len()) {
            assert_eq!(r, want, "{sep:?}");
        }
    }
}

#[test]
fn quoted_cells_and_crlf_do_not_shift_the_columns() {
    let text = "Họ tên,Địa chỉ,Ngày sinh\r\n\
                \"Hồ Văn Thuyền\",\"số 9 Vĩnh Thạnh, Dĩ An, Bình Dương\",\"15/03/1985\"\r\n";
    assert!(found(text).contains(&(Entity::DateOfBirth, "15/03/1985".into())));
}

/// Một câu có dấu phẩy không phải dòng tiêu đề, và một ô ghi chú viết cả câu
/// không phải giá trị của cột.
#[test]
fn prose_with_commas_is_not_a_table() {
    for text in [
        "Mang theo bằng lái, sổ tiết kiệm\nHạn chót 12/11/1998, cổng 790123456789",
        "Số tài khoản, ngày sinh, ghi chú\nchưa có, chưa có, mã phiếu 19036886612013 đã huỷ",
        "Ngày sinh, số tài khoản\n\nLô 15/03/1985, kệ 19036886612013",
    ] {
        let got = found(text);
        assert!(
            !got.iter().any(|(e, _)| *e == Entity::DateOfBirth),
            "{text}: {got:?}"
        );
    }
}

/// Bảng hết ở dòng đầu tiên lệch số ô.
#[test]
fn a_table_ends_where_the_columns_stop_matching() {
    let text = "ma,ngay_sinh,gplx\nA,15/03/1985,790123456789\nhết bảng\nB,02/09/1990,790123456789";
    let dob: Vec<_> = found(text)
        .into_iter()
        .filter(|(e, _)| *e == Entity::DateOfBirth)
        .collect();
    assert_eq!(dob, [(Entity::DateOfBirth, "15/03/1985".into())]);
}

/// Một cột nhạy cảm duy nhất, tên cột kiểu lập trình: mọi hàng đều phải được che.
#[test]
fn one_labelled_column_is_enough_when_the_header_is_field_names() {
    for (field, value, entity) in [
        ("ngaySinh", "1984-03-12", Entity::DateOfBirth),
        ("dob", "12/03/1984", Entity::DateOfBirth),
        ("accountNo", "19034477120013", Entity::BankAccount),
        ("passport_no", "C9087741", Entity::Passport),
    ] {
        for sep in [",", ";", "\t"] {
            let mut text = ["id", field, "status"].join(sep);
            for i in 0..30 {
                text += &format!("\n{}", [&i.to_string(), value, "ok"].join(sep));
            }
            let found = Engine::default().analyze(&text);
            assert_eq!(
                found.iter().filter(|f| f.entity == entity).count(),
                30,
                "{field} {sep:?}"
            );
        }
    }
    let log = "created_at,status\n1984-03-12,ok\n1984-03-13,ok";
    assert!(Engine::default().analyze(log).is_empty());
}

/// Bảng SQL, HTML, và bảng in ra từ psql, mysql: tên cột áp cho mọi hàng.
#[test]
fn column_names_reach_every_row_in_other_table_shapes() {
    let row = |open: &str, sep: &str, close: &str| {
        format!("{open}7{sep}1984-03-12{sep}19034477120013{close}")
    };
    let sql_rows = vec![row("(", "', '", "')").replace("(7'", "('7'"); 20].join(",\n");
    let html_rows = vec![row("<tr><td>", "</td><td>", "</td></tr>"); 20].join("\n");
    let plain_rows = vec![row(" ", " | ", ""); 20].join("\n");
    let boxed_rows = vec![row("| ", " | ", " |"); 20].join("\n");
    for text in [
        format!("INSERT INTO kh (id, ngay_sinh, so_tk) VALUES\n{sql_rows};"),
        format!("insert into `kh` (`id`, `ngay_sinh`, `so_tk`)\nvalues {sql_rows};"),
        format!("<table><tr><th>ID</th><th>Ngày sinh</th><th>Số TK</th></tr>\n{html_rows}</table>"),
        format!(" id | ngay_sinh | so_tk\n----+-----------+------\n{plain_rows}\n(20 rows)"),
        format!("+--+--+--+\n| id | ngay_sinh | so_tk |\n+--+--+--+\n{boxed_rows}\n+--+--+--+"),
    ] {
        let f = found(&text);
        for e in [Entity::DateOfBirth, Entity::BankAccount] {
            assert_eq!(
                f.iter().filter(|x| x.0 == e).count(),
                20,
                "{e:?} {text:.60}"
            );
        }
    }
}
