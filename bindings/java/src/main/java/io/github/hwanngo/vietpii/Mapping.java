package io.github.hwanngo.vietpii;

/**
 * Một giá trị đã bị thay thế trong một lần {@link Engine#redact}.
 *
 * <p>Offset nằm trên văn bản <b>gốc</b>, không phải văn bản đã che — văn bản đã
 * che có độ dài khác. Như {@link Finding}, {@code start}/{@code end} là đơn vị
 * mã UTF-16 và {@code utf8Start}/{@code utf8End} là byte UTF-8.
 *
 * @param placeholder chuỗi đã chèn vào, ví dụ {@code "<PHONE_1>"}
 * @param original giá trị gốc
 * @param entity nhãn thực thể
 * @param start vị trí bắt đầu trên văn bản gốc, đơn vị mã UTF-16
 * @param end vị trí kết thúc (exclusive) trên văn bản gốc, đơn vị mã UTF-16
 * @param utf8Start vị trí bắt đầu trên văn bản gốc, byte UTF-8
 * @param utf8End vị trí kết thúc (exclusive) trên văn bản gốc, byte UTF-8
 * @param restorable có khôi phục lại được từ nhãn này không
 */
public record Mapping(
        String placeholder,
        String original,
        String entity,
        int start,
        int end,
        long utf8Start,
        long utf8End,
        boolean restorable) {}
