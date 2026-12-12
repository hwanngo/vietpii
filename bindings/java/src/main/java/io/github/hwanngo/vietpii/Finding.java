package io.github.hwanngo.vietpii;

import java.util.List;

/**
 * Một thực thể PII đã phát hiện.
 *
 * <h2>Offset</h2>
 *
 * <p>{@link #start()} và {@link #end()} đếm theo <b>đơn vị mã UTF-16</b>, đúng
 * hệ mà {@link String} của Java dùng. Nên:
 *
 * {@snippet :
 * text.substring(f.start(), f.end()).equals(f.text())   // luôn đúng
 * }
 *
 * <p>{@link #utf8Start()} và {@link #utf8End()} là offset byte UTF-8, giống
 * Rust và Go. Dùng chúng <b>chỉ khi</b> bạn làm việc trên
 * {@code text.getBytes(UTF_8)} — ví dụ để gửi offset sang một service viết bằng
 * Rust.
 *
 * <p>Với tiếng Việt hai con số này luôn khác nhau: "Nguyễn" là 6 đơn vị UTF-16
 * nhưng 8 byte UTF-8. Dùng lẫn chúng sẽ cắt sai chỗ, và chuỗi cắt sai vẫn trông
 * như một chuỗi hợp lệ — nên lỗi đi rất xa trước khi có ai nhận ra.
 *
 * @param entity nhãn ổn định, ví dụ {@code "NATIONAL_ID"}
 * @param start vị trí bắt đầu, đơn vị mã UTF-16
 * @param end vị trí kết thúc (exclusive), đơn vị mã UTF-16
 * @param utf8Start vị trí bắt đầu, byte UTF-8
 * @param utf8End vị trí kết thúc (exclusive), byte UTF-8
 * @param score độ tin cậy trong [0, 1]
 * @param text đoạn văn bản gốc đã khớp
 * @param normalized dạng chuẩn hóa (số điện thoại về E.164...), hoặc
 *     {@code null} nếu recognizer không chuẩn hóa được
 * @param recognizer tên recognizer đã tìm ra
 * @param explanation vì sao điểm như vậy: kết quả kiểm tra, từ khóa ngữ cảnh
 */
public record Finding(
        String entity,
        int start,
        int end,
        long utf8Start,
        long utf8End,
        float score,
        String text,
        String normalized,
        String recognizer,
        List<String> explanation) {

    /** Số đơn vị mã UTF-16 của đoạn đã khớp. */
    public int length() {
        return end - start;
    }
}
