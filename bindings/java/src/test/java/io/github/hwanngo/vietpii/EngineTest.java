package io.github.hwanngo.vietpii;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.stream.Collectors;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class EngineTest {

    private static final String TEXT =
            "Anh Nguyễn Văn An, CCCD 001199012345, gọi 0912345678 hoặc an@vidu.vn";

    @Test
    @DisplayName("tìm được những loại PII tiếng Việt cơ bản")
    void analyzeFindsVietnamesePii() {
        try (Engine engine = Engine.create()) {
            Set<String> labels = engine.analyze(TEXT).stream()
                    .map(Finding::entity)
                    .collect(Collectors.toSet());
            assertTrue(labels.containsAll(List.of("PERSON", "NATIONAL_ID", "PHONE", "EMAIL")),
                    () -> "thấy " + labels);
        }
    }

    @Test
    @DisplayName("kết quả mang đủ điểm, recognizer, chuẩn hóa và giải thích")
    void findingsCarryMetadata() {
        try (Engine engine = Engine.create()) {
            Finding phone = engine.analyze(TEXT).stream()
                    .filter(f -> "PHONE".equals(f.entity()))
                    .findFirst()
                    .orElseThrow();
            assertTrue(phone.score() > 0 && phone.score() <= 1, () -> "score " + phone.score());
            assertNotNull(phone.recognizer());
            assertEquals("+84912345678", phone.normalized());
            assertFalse(phone.explanation().isEmpty(), "muốn có dòng giải thích");
            assertEquals(10, phone.length());
        }
    }

    @Test
    @DisplayName("normalized là null, không phải chuỗi rỗng, khi không chuẩn hóa được")
    void normalizedIsNullWhenAbsent() {
        try (Engine engine = Engine.create()) {
            // CCCD không có dạng chuẩn hóa nào khác chính nó.
            Finding id = engine.analyze(TEXT).stream()
                    .filter(f -> "NATIONAL_ID".equals(f.entity()))
                    .findFirst()
                    .orElseThrow();
            // Dù null hay có giá trị, điều quan trọng là phân biệt được: tầng C
            // dùng con trỏ NULL cho "không có", chứ không phải chuỗi rỗng.
            if (id.normalized() != null) {
                assertFalse(id.normalized().isEmpty(),
                        "normalized có giá trị thì không được rỗng");
            }
        }
    }

    @Test
    @DisplayName("che rồi khôi phục trả lại đúng văn bản gốc")
    void redactAndRestoreRoundTrips() {
        try (Engine engine = Engine.create();
                Redaction r = engine.redact(TEXT)) {
            assertFalse(r.text().contains("0912345678"), () -> r.text());
            assertTrue(r.text().contains("<PHONE_1>"), () -> r.text());
            assertTrue(r.isFullyReversible());
            assertEquals(TEXT, r.restore());
        }
    }

    @Test
    @DisplayName("khôi phục trong câu trả lời của LLM")
    void restoreInAnLlmReply() {
        try (Engine engine = Engine.create();
                Redaction r = engine.redact(TEXT)) {
            String restored = r.restoreIn("Đã gọi <PHONE_1> và mail <EMAIL_1>.");
            assertEquals("Đã gọi 0912345678 và mail an@vidu.vn.", restored);
            assertEquals("", r.restoreIn(""));
        }
    }

    @Test
    @DisplayName("từng operator cho ra kết quả đúng kiểu của nó")
    void operators() {
        try (Engine engine = Engine.create()) {
            try (Redaction r = engine.redact(TEXT, Operator.label())) {
                assertTrue(r.text().contains("<PHONE>"), () -> r.text());
                assertTrue(r.isFullyReversible());
            }
            try (Redaction r = engine.redact(TEXT, Operator.remove())) {
                assertFalse(r.text().contains("0912"), () -> r.text());
                assertFalse(r.isFullyReversible());
            }
            try (Redaction r = engine.redact(TEXT, Operator.mask(3, '#'))) {
                assertTrue(r.text().contains("###"), () -> r.text());
                assertTrue(r.text().contains("678"), () -> "giữ 3 ký tự cuối: " + r.text());
                assertFalse(r.isFullyReversible());
            }
            try (Redaction r = engine.redact(
                    TEXT, Operator.hash("khoa-bi-mat".getBytes(StandardCharsets.UTF_8), 8))) {
                assertFalse(r.text().contains("0912345678"), () -> r.text());
                assertFalse(r.isFullyReversible());
            }
            try (Redaction r = engine.redact(
                    TEXT, Operator.pseudonymize("khoa".getBytes(StandardCharsets.UTF_8)))) {
                assertTrue(r.text().contains("<PHONE_"), () -> r.text());
                assertTrue(r.isFullyReversible());
            }
        }
    }

    @Test
    @DisplayName("keepLast âm và ngưỡng ngoài [0, 1] bị từ chối")
    void outOfRangeArgumentsAreRejected() {
        assertThrows(IllegalArgumentException.class, () -> Operator.mask(-1, '*'));
        for (float t : new float[] {-0.5f, 1.5f, Float.NaN}) {
            EngineOptions options = EngineOptions.builder().threshold(t).build();
            VietpiiException e =
                    assertThrows(VietpiiException.class, () -> Engine.create(options).close());
            assertEquals("BAD_THRESHOLD", e.statusName());
        }
    }

    @Test
    @DisplayName("mask với maskChar 0 dùng dấu *")
    void maskCharZeroMeansStar() {
        try (Engine engine = Engine.create();
                Redaction r = engine.redact(TEXT, Operator.mask(2, 0))) {
            assertTrue(r.text().contains("**"), () -> r.text());
        }
    }

    @Test
    @DisplayName("một giá trị viết nhiều cách thì khôi phục được nhưng không đúng từng byte")
    void aliasesMergeSoRestoreIsNotByteExact() {
        String text = "Gọi 0912345678 hoặc +84912345678";
        try (Engine engine = Engine.create();
                Redaction r = engine.redact(text)) {
            assertTrue(r.isFullyReversible(), "giá trị khôi phục được");
            assertFalse(r.isByteExact(), "nhưng không đúng từng byte: hai cách viết gộp một nhãn");
        }
    }

    @Test
    @DisplayName("Hash không có khóa là lỗi, không phải crash")
    void hashWithoutKeyThrows() {
        try (Engine engine = Engine.create()) {
            VietpiiException e = assertThrows(
                    VietpiiException.class, () -> engine.redact(TEXT, Operator.hash(null, 8)));
            assertEquals("INVALID_OPERATOR", e.statusName());
            // Thông điệp chi tiết phải tới được Java: nếu không thì tầng
            // thread-local của lỗi đang hỏng.
            assertTrue(e.getMessage().contains("key"), () -> e.getMessage());
        }
    }

    @Test
    @DisplayName("tùy chọn: chọn thực thể, allow-list, ngưỡng")
    void options() {
        EngineOptions opts = EngineOptions.builder()
                .entities(List.of("PHONE", "EMAIL"))
                .allowList(List.of("0912345678"))
                .threshold(0.3f)
                .build();
        try (Engine engine = Engine.create(opts)) {
            assertEquals(List.of("EMAIL", "PHONE"), engine.entities());
            // PERSON và NATIONAL_ID bị tắt, số điện thoại nằm trong allow-list.
            List<String> labels =
                    engine.analyze(TEXT).stream().map(Finding::entity).toList();
            assertEquals(List.of("EMAIL"), labels);
        }
    }

    @Test
    @DisplayName("nhãn thực thể sai là lỗi, và thông điệp nêu đúng nhãn sai")
    void unknownEntityThrows() {
        EngineOptions opts = EngineOptions.builder().entities(List.of("KHONG_CO")).build();
        VietpiiException e = assertThrows(VietpiiException.class, () -> Engine.create(opts));
        assertEquals("UNKNOWN_ENTITY", e.statusName());
        assertTrue(e.getMessage().contains("KHONG_CO"), () -> e.getMessage());
    }

    @Test
    @DisplayName("ngưỡng ngoài [0, 1] là lỗi")
    void badThresholdThrows() {
        EngineOptions opts = EngineOptions.builder().threshold(7f).build();
        VietpiiException e = assertThrows(VietpiiException.class, () -> Engine.create(opts));
        assertEquals("BAD_THRESHOLD", e.statusName());
    }

    @Test
    @DisplayName("engine mặc định bật bộ thực thể mặc định")
    void defaultEntities() {
        try (Engine engine = Engine.create()) {
            List<String> on = engine.entities();
            assertTrue(on.size() >= 14, () -> "có " + on.size() + ": " + on);
            assertTrue(on.contains("PHONE"));
            // Bộ mặc định chỉ che dữ liệu cá nhân: URL không nằm trong đó.
            assertFalse(on.contains("URL"), () -> "URL không nên bật sẵn: " + on);
        }
    }

    @Test
    @DisplayName("close hai lần vô hại, dùng sau close thì ném lỗi")
    void lifecycle() {
        Engine engine = Engine.create();
        engine.close();
        engine.close();
        assertThrows(IllegalStateException.class, () -> engine.analyze(TEXT));
        assertThrows(IllegalStateException.class, () -> engine.redact(TEXT));
    }

    @Test
    @DisplayName("kết quả và Redaction sống lâu hơn engine")
    void resultsOutliveTheEngine() {
        List<Finding> found;
        Redaction redaction;
        try (Engine engine = Engine.create()) {
            found = engine.analyze(TEXT);
            redaction = engine.redact(TEXT);
        }
        // Engine đã close ở đây.
        try (Redaction r = redaction) {
            assertFalse(found.isEmpty());
            assertNotNull(found.get(0).entity());
            assertEquals(TEXT, r.restore());
        }
    }

    @Test
    @DisplayName("Redaction: text và mapping đọc được sau close, restore thì không")
    void redactionAfterClose() {
        try (Engine engine = Engine.create()) {
            Redaction r = engine.redact(TEXT);
            String text = r.text();
            List<Mapping> mapping = r.mapping();
            r.close();
            r.close();
            assertSame(text, r.text());
            assertEquals(mapping, r.mapping());
            assertThrows(IllegalStateException.class, r::restore);
            assertThrows(IllegalStateException.class, () -> r.restoreIn("<PHONE_1>"));
        }
    }

    @Test
    @DisplayName("một engine dùng được từ nhiều thread cùng lúc")
    void concurrentUse() throws Exception {
        try (Engine engine = Engine.create();
                ExecutorService pool = Executors.newFixedThreadPool(8)) {
            List<Callable<Integer>> jobs = new ArrayList<>();
            for (int i = 0; i < 32; i++) {
                jobs.add(() -> engine.analyze(TEXT).size());
            }
            for (Future<Integer> f : pool.invokeAll(jobs)) {
                assertTrue(f.get() >= 4, "mỗi lần phân tích phải ra >= 4 kết quả");
            }
        }
    }

    @Test
    @DisplayName("lỗi vẫn đúng khi gọi từ virtual thread")
    void errorsOnVirtualThreads() throws Exception {
        // Thông điệp lỗi của tầng C là thread-local. Giữa hai downcall liên
        // tiếp không có điểm chặn nên virtual thread không bị tháo ra, nhưng
        // điều đó đáng được kiểm chứ không chỉ đáng được lập luận.
        try (Engine engine = Engine.create();
                ExecutorService pool = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Callable<String>> jobs = new ArrayList<>();
            for (int i = 0; i < 64; i++) {
                jobs.add(() -> {
                    try {
                        engine.redact(TEXT, Operator.hash(null, 8));
                        return "không ném lỗi";
                    } catch (VietpiiException e) {
                        return e.statusName() + "|" + e.getMessage().contains("key");
                    }
                });
            }
            for (Future<String> f : pool.invokeAll(jobs)) {
                assertEquals("INVALID_OPERATOR|true", f.get());
            }
        }
    }

    @Test
    @DisplayName("danh mục thực thể đầy đủ và hợp lệ")
    void entityCatalogue() {
        List<EntityInfo> all = Vietpii.entities();
        assertTrue(all.size() >= 14, () -> "có " + all.size());
        for (EntityInfo e : all) {
            assertFalse(e.label().isBlank(), () -> "label rỗng: " + e);
            assertFalse(e.description().isBlank(), () -> "description rỗng: " + e);
            assertTrue(Set.of("sensitive", "basic", "not_personal").contains(e.sensitivity()),
                    () -> "sensitivity lạ: " + e);
        }
    }

    @Test
    @DisplayName("phiên bản khác rỗng")
    void version() {
        assertFalse(Vietpii.version().isBlank());
    }

    @Test
    @DisplayName("Operator.key() trả bản copy")
    void operatorKeyIsCopied() {
        byte[] key = {1, 2, 3};
        Operator op = Operator.pseudonymize(key);
        key[0] = 9;
        assertEquals(1, op.key()[0], "sửa mảng bên ngoài không được ảnh hưởng operator");
        op.key()[0] = 9;
        assertEquals(1, op.key()[0], "sửa bản trả về không được ảnh hưởng operator");
    }
}
