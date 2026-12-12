package io.github.hwanngo.vietpii;

/**
 * Lỗi từ tầng native của vietpii.
 *
 * <p>Mang theo mã trạng thái của C ABI và tên hằng của nó, nên bắt được theo
 * loại lỗi mà không phải so khớp chuỗi:
 *
 * {@snippet :
 * try {
 *     engine.redact(text, Operator.hash(null, 8));
 * } catch (VietpiiException e) {
 *     if ("INVALID_OPERATOR".equals(e.statusName())) { ... }
 * }
 * }
 */
public class VietpiiException extends RuntimeException {

    private static final long serialVersionUID = 1L;

    private final int status;
    private final String statusName;

    VietpiiException(int status, String statusName, String message) {
        super(statusName + (message == null || message.isEmpty() ? "" : ": " + message));
        this.status = status;
        this.statusName = statusName;
    }

    /** Mã trạng thái thô của C ABI. 0 là thành công nên không bao giờ xuất hiện ở đây. */
    public int status() {
        return status;
    }

    /** Tên hằng của mã, ví dụ {@code "UNKNOWN_ENTITY"} hoặc {@code "INVALID_OPERATOR"}. */
    public String statusName() {
        return statusName;
    }
}
