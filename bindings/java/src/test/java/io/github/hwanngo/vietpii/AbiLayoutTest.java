package io.github.hwanngo.vietpii;

import static org.junit.jupiter.api.Assertions.assertEquals;

import io.github.hwanngo.vietpii.internal.Layouts;
import io.github.hwanngo.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.StructLayout;
import java.lang.foreign.ValueLayout;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/**
 * Đối chiếu {@link Layouts} — viết tay — với layout thật của thư viện native
 * đang nạp.
 *
 * <p>Vì sao test này tồn tại: binding Go lấy layout từ header qua cgo nên không
 * thể lệch, còn Panama buộc phải khai layout bằng tay. Một
 * {@code paddingLayout} thiếu sẽ làm mọi trường sau nó đọc lệch, và giá trị
 * lệch vẫn trông như dữ liệu thật — ví dụ một offset 8 byte sai lệch thành một
 * số nguyên trông hợp lý. Nên tầng C tự báo kích thước và vị trí trường của
 * chính nó qua {@code vietpii_abi_info()}, và test này so từng con số.
 *
 * <p>Test này cũng là cái bắt được trường hợp chạy trên nền tảng 32-bit, nơi
 * {@code size_t} không còn là 8 byte.
 */
class AbiLayoutTest {

    @Test
    @DisplayName("layout viết tay khớp với layout thật của thư viện native")
    void layoutsMatchTheNativeLibrary() throws Throwable {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment info =
                    (MemorySegment) Native.ABI_INFO.invokeExact((SegmentAllocator) arena);

            assertEquals(abi(info, "size_str"), Layouts.STR.byteSize(), "sizeof(VietpiiStr)");
            assertEquals(abi(info, "size_owned_str"), Layouts.OWNED_STR.byteSize(),
                    "sizeof(VietpiiOwnedStr)");
            assertEquals(abi(info, "size_finding"), Layouts.FINDING.byteSize(),
                    "sizeof(VietpiiFinding)");
            assertEquals(abi(info, "size_mapping"), Layouts.MAPPING.byteSize(),
                    "sizeof(VietpiiMapping)");
            assertEquals(abi(info, "size_engine_options"), Layouts.ENGINE_OPTIONS.byteSize(),
                    "sizeof(VietpiiEngineOptions)");
            assertEquals(abi(info, "size_operator"), Layouts.OPERATOR.byteSize(),
                    "sizeof(VietpiiOperator)");
            assertEquals(abi(info, "size_entity_info"), Layouts.ENTITY_INFO.byteSize(),
                    "sizeof(VietpiiEntityInfo)");

            assertEquals(abi(info, "offset_finding_utf16_start"),
                    Layouts.offset(Layouts.FINDING, "utf16_start"),
                    "offsetof(VietpiiFinding, utf16_start)");
            assertEquals(abi(info, "offset_finding_score"),
                    Layouts.offset(Layouts.FINDING, "score"),
                    "offsetof(VietpiiFinding, score)");
            assertEquals(abi(info, "offset_mapping_restorable"),
                    Layouts.offset(Layouts.MAPPING, "restorable"),
                    "offsetof(VietpiiMapping, restorable)");
            assertEquals(abi(info, "offset_engine_options_threshold"),
                    Layouts.offset(Layouts.ENGINE_OPTIONS, "threshold"),
                    "offsetof(VietpiiEngineOptions, threshold)");
            assertEquals(abi(info, "offset_operator_key"),
                    Layouts.offset(Layouts.OPERATOR, "key"),
                    "offsetof(VietpiiOperator, key)");
            assertEquals(abi(info, "offset_entity_info_in_default_set"),
                    Layouts.offset(Layouts.ENTITY_INFO, "in_default_set"),
                    "offsetof(VietpiiEntityInfo, in_default_set)");
        }
    }

    @Test
    @DisplayName("mã operator của Java khớp VietpiiOperatorKind của C")
    void operatorKindValuesMatchTheAbi() {
        // Những số này nằm trong header và trong enum của Rust. Nếu Java lệch
        // thì không có lỗi nào xuất hiện — chỉ là che bằng cách khác với ý
        // người dùng, kiểu lỗi âm thầm nhất ở đây.
        assertEquals(0, Operator.Kind.LABEL.value());
        assertEquals(1, Operator.Kind.REMOVE.value());
        assertEquals(2, Operator.Kind.MASK.value());
        assertEquals(3, Operator.Kind.HASH.value());
        assertEquals(4, Operator.Kind.PSEUDONYMIZE.value());
    }

    private static long abi(MemorySegment info, String field) {
        return info.get(ValueLayout.JAVA_LONG, offset(Layouts.ABI_INFO, field));
    }

    private static long offset(StructLayout layout, String field) {
        return Layouts.offset(layout, field);
    }
}
