package io.github.hwanngo.vietpii;

/**
 * Mô tả một loại thực thể thư viện biết.
 *
 * @param label nhãn ổn định, ví dụ {@code "NATIONAL_ID"}
 * @param description mô tả tiếng Việt
 * @param sensitivity {@code "sensitive"}, {@code "basic"} hoặc {@code "not_personal"}
 * @param inDefaultSet có nằm trong bộ bật sẵn hay không
 */
public record EntityInfo(
        String label, String description, String sensitivity, boolean inDefaultSet) {}
