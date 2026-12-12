/**
 * Phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt.
 *
 * <p>Binding Java trên C ABI của thư viện Rust {@code vietpii}, dùng Foreign
 * Function &amp; Memory API (Panama, JEP 454) thay cho JNI — nên không có một
 * dòng C trung gian nào.
 *
 * <h2>Bắt đầu</h2>
 *
 * {@snippet :
 * try (Engine engine = Engine.create()) {
 *     List<Finding> found = engine.analyze("Chị Lê Thị Hoà, gọi 0912345678");
 *     try (Redaction r = engine.redact("Chị Lê Thị Hoà, gọi 0912345678")) {
 *         System.out.println(r.text());   // Chị <PERSON_1>, gọi <PHONE_1>
 *     }
 * }
 * }
 *
 * <h2>Offset là UTF-16</h2>
 *
 * <p>{@link io.github.hwanngo.vietpii.Finding#start()} và
 * {@link io.github.hwanngo.vietpii.Finding#end()} đếm theo đơn vị mã UTF-16, đúng
 * hệ của {@link java.lang.String}, nên dùng trực tiếp với
 * {@link java.lang.String#substring}. Offset byte UTF-8 (hệ của Rust và Go) nằm
 * ở {@code utf8Start}/{@code utf8End}. Với tiếng Việt hai con số luôn khác
 * nhau; xem {@link io.github.hwanngo.vietpii.Finding}.
 *
 * <h2>Thư viện native</h2>
 *
 * <p>Cần {@code libvietpii_ffi} cho nền tảng đang chạy, và JVM phải được chạy
 * với {@code --enable-native-access=ALL-UNNAMED}. Xem
 * {@link io.github.hwanngo.vietpii.internal.NativeLibrary} về thứ tự tìm thư viện,
 * và README của binding về cách dựng.
 */
package io.github.hwanngo.vietpii;
