package io.github.hwanngo.vietpii;

import java.util.List;

/**
 * Ví dụ chạy được: phát hiện và che PII trong một đoạn tiếng Việt có dấu, rồi
 * in offset để thấy chúng cắt đúng chỗ.
 *
 * <pre>
 * cd bindings/java &amp;&amp; ./build.sh &amp;&amp; mvn -q test-compile exec:java
 * </pre>
 *
 * <p>Nằm trong {@code src/test/java} để không vào jar phát hành.
 */
public final class BasicExample {

    private BasicExample() {}

    private static final String TEXT = "Chị Lê Thị Hoà, CCCD 001199012345, gọi 0912345678 "
            + "hoặc mail hoa@vidu.vn. Địa chỉ: 25 Nguyễn Huệ, Quận 1, TP.HCM.";

    /**
     * Chạy ví dụ.
     *
     * @param args không dùng
     */
    public static void main(String[] args) {
        try (Engine engine = Engine.create()) {
            System.out.printf(
                    "vietpii %s, %d loại thực thể đang bật%n%n",
                    Vietpii.version(), engine.entities().size());

            List<Finding> found = engine.analyze(TEXT);
            System.out.println("phát hiện được:");
            for (Finding f : found) {
                // start/end là đơn vị mã UTF-16, nên substring cắt đúng ngay cả
                // khi phía trước có nhiều chữ có dấu. Khẳng định lại tại đây,
                // vì đó là điều đáng tin nhất của binding này.
                if (!TEXT.substring(f.start(), f.end()).equals(f.text())) {
                    throw new AssertionError("offset UTF-16 sai: " + f);
                }
                System.out.printf(
                        "  %-13s utf16 %3d–%-3d  byte %3d–%-3d  %.2f  %s%s%n",
                        f.entity(),
                        f.start(),
                        f.end(),
                        f.utf8Start(),
                        f.utf8End(),
                        f.score(),
                        '"' + f.text() + '"',
                        f.normalized() == null ? "" : " → " + f.normalized());
            }

            try (Redaction r = engine.redact(TEXT, Operator.pseudonymize(null))) {
                System.out.printf("%nđã che:%n  %s%n", r.text());
                System.out.printf(
                        "khôi phục được hết: %s, đúng từng byte: %s%n",
                        r.isFullyReversible(), r.isByteExact());

                // Nửa sau của luồng dùng với LLM: model trả lời bằng nhãn, ta
                // đưa giá trị thật trở lại ở phía mình.
                String reply = "Đã liên hệ <PERSON_1> qua <PHONE_1>, chưa gửi mail <EMAIL_1>.";
                System.out.printf(
                        "%ncâu trả lời của model:%n  %s%nsau khi khôi phục:%n  %s%n",
                        reply, r.restoreIn(reply));
                System.out.printf(
                        "%nkhôi phục đúng văn bản gốc: %s%n", r.restore().equals(TEXT));
            }
        }
    }
}
