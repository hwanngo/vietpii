package io.github.hwanngo.vietpii;

import static org.junit.jupiter.api.Assertions.assertAll;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/**
 * Offset UTF-16 là chỗ dễ sai nhất của binding Java, nên nó có hẳn một lớp
 * test riêng.
 *
 * <p>Mọi test ở đây dùng văn bản tiếng Việt <b>có dấu</b>. Với chuỗi ASCII thì
 * offset byte và offset UTF-16 trùng nhau, nên một tầng chuyển đổi hỏng hoàn
 * toàn vẫn cho test xanh — đó chính là cái bẫy mà lớp này tránh.
 */
class OffsetTest {

    /** Có dấu ở nhiều chỗ, nên byte và UTF-16 lệch nhau ngay từ ký tự thứ 5. */
    private static final String TEXT =
            "Anh Nguyễn Văn An, CCCD 001199012345, gọi 0912345678 hoặc an@vidu.vn";

    private static Engine engine;

    @BeforeAll
    static void setUp() {
        engine = Engine.create();
    }

    @AfterAll
    static void tearDown() {
        if (engine != null) {
            engine.close();
        }
    }

    @Test
    @DisplayName("văn bản mẫu thật sự có byte và UTF-16 lệch nhau")
    void sampleTextIsActuallyMultiByte() {
        int utf8Length = TEXT.getBytes(StandardCharsets.UTF_8).length;
        assertNotEquals(TEXT.length(), utf8Length,
                "văn bản mẫu phải có dấu, nếu không mọi test offset ở đây đều vô nghĩa");
        assertEquals(68, TEXT.length(), "số đơn vị mã UTF-16");
        assertEquals(75, utf8Length, "số byte UTF-8");
    }

    @Test
    @DisplayName("start/end dùng được trực tiếp với String.substring")
    void offsetsWorkWithSubstring() {
        List<Finding> found = engine.analyze(TEXT);
        assertTrue(found.size() >= 4, () -> "muốn >= 4 kết quả, có " + found);
        assertAll(found.stream().map(f -> () -> assertEquals(
                f.text(),
                TEXT.substring(f.start(), f.end()),
                () -> "substring(" + f.start() + ", " + f.end() + ") cho " + f.entity())));
    }

    @Test
    @DisplayName("utf8Start/utf8End dùng được trên mảng byte UTF-8")
    void utf8OffsetsWorkOnBytes() {
        byte[] bytes = TEXT.getBytes(StandardCharsets.UTF_8);
        for (Finding f : engine.analyze(TEXT)) {
            String slice = new String(
                    bytes,
                    (int) f.utf8Start(),
                    (int) (f.utf8End() - f.utf8Start()),
                    StandardCharsets.UTF_8);
            assertEquals(f.text(), slice, () -> "offset byte cho " + f.entity());
        }
    }

    @Test
    @DisplayName("hai hệ offset khác nhau, và đó là lý do phải có cả hai")
    void theTwoOffsetSystemsDiffer() {
        Finding phone = findPhone();
        // Viết tay: Java đặt "0912" ở chỉ số 42, còn Rust đếm byte thì ở 47.
        assertEquals(42, TEXT.indexOf("0912"), "văn bản mẫu đã đổi");
        assertEquals(42, phone.start(), "start phải là offset UTF-16");
        assertEquals(47, phone.utf8Start(), "utf8Start phải là offset byte");
        assertNotEquals(phone.start(), phone.utf8Start(),
                "nếu hai cái bằng nhau thì một trong hai đang sai");
    }

    @Test
    @DisplayName("một thực thể ngay sau nhiều ký tự có dấu vẫn cắt đúng")
    void offsetsAfterManyDiacritics() {
        // Dồn dấu vào trước giá trị cần tìm: mỗi chữ có dấu đẩy offset byte đi
        // xa hơn offset UTF-16 thêm một bậc, nên lỗi tích lũy sẽ lộ ra ở đây.
        String text = "Đường Đặng Đức Siêu, phường Thuận Hoà, Huế — điện thoại 0912345678";
        List<Finding> found = engine.analyze(text);
        Finding phone = found.stream()
                .filter(f -> "PHONE".equals(f.entity()))
                .findFirst()
                .orElseThrow(() -> new AssertionError("không thấy PHONE trong " + found));
        assertEquals("0912345678", text.substring(phone.start(), phone.end()));
        assertEquals(text.indexOf("0912345678"), phone.start());
        assertTrue(phone.utf8Start() > phone.start(),
                "offset byte phải lớn hơn offset UTF-16 sau nhiều dấu");
    }

    @Test
    @DisplayName("ký tự ngoài BMP đếm hai đơn vị UTF-16")
    void astralCharactersCountAsSurrogatePairs() {
        // Một emoji là 1 code point, 4 byte UTF-8, nhưng 2 đơn vị mã UTF-16.
        // Nếu tầng chuyển đổi đếm code point thay vì đơn vị mã thì test này đổ.
        String text = "🙂🙂 gọi 0912345678";
        int at = text.indexOf("0912345678");
        // Phần đứng trước số điện thoại là "🙂🙂 gọi ": 7 code point, nhưng 9
        // đơn vị mã UTF-16, vì mỗi emoji là một cặp surrogate. Nếu tầng chuyển
        // đổi đếm code point thì nó sẽ trả 7 và substring cắt lệch hai ký tự.
        assertEquals(9, at, "chỉ số UTF-16 của số điện thoại");
        assertEquals(7, text.codePointCount(0, at), "số code point đứng trước");

        Finding phone = engine.analyze(text).stream()
                .filter(f -> "PHONE".equals(f.entity()))
                .findFirst()
                .orElseThrow();
        assertEquals(at, phone.start(), "start phải đếm đơn vị mã UTF-16, không phải code point");
        assertEquals("0912345678", text.substring(phone.start(), phone.end()));
    }

    @Test
    @DisplayName("ánh xạ khi che cũng có offset trên văn bản gốc, cả hai hệ")
    void mappingOffsetsAreOnTheOriginalText() {
        try (Redaction r = engine.redact(TEXT, Operator.label())) {
            byte[] bytes = TEXT.getBytes(StandardCharsets.UTF_8);
            assertTrue(!r.mapping().isEmpty());
            for (Mapping m : r.mapping()) {
                assertEquals(m.original(), TEXT.substring(m.start(), m.end()),
                        () -> "UTF-16 cho " + m.entity());
                assertEquals(
                        m.original(),
                        new String(bytes, (int) m.utf8Start(),
                                (int) (m.utf8End() - m.utf8Start()), StandardCharsets.UTF_8),
                        () -> "byte cho " + m.entity());
            }
        }
    }

    @Test
    @DisplayName("văn bản rỗng không ném lỗi và không ra kết quả")
    void emptyText() {
        assertEquals(List.of(), engine.analyze(""));
    }

    @Test
    @DisplayName("mọi kết quả trên một văn bản có dấu đều cắt đúng, cả hai hệ")
    void everyFindingSlicesCorrectlyInBothSystems() {
        String text = "Ông Trần Đại Nghĩa, CMND 123456789, xe 51F-123.45, "
                + "IP 192.168.1.1, thẻ 9704 1234 5678 9012";
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        List<Finding> found = engine.analyze(text);
        assertTrue(found.size() >= 3, () -> "muốn >= 3 kết quả, có " + found);
        for (Finding f : found) {
            assertEquals(f.text(), text.substring(f.start(), f.end()), f::entity);
            assertEquals(
                    f.text(),
                    new String(bytes, (int) f.utf8Start(),
                            (int) (f.utf8End() - f.utf8Start()), StandardCharsets.UTF_8),
                    f::entity);
        }
    }

    private Finding findPhone() {
        return engine.analyze(TEXT).stream()
                .filter(f -> "PHONE".equals(f.entity()))
                .findFirst()
                .orElseThrow(() -> new AssertionError("không thấy PHONE"));
    }
}
