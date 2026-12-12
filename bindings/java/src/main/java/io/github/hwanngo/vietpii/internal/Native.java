package io.github.hwanngo.vietpii.internal;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.nio.charset.StandardCharsets;

/**
 * Cầu nối Panama tới C ABI của vietpii: handle cho từng hàm, cộng vài hàm tiện
 * ích để đọc chuỗi và dựng lỗi.
 *
 * <p>Không dùng JNI, nên trong kho này không có một dòng C trung gian nào.
 * Thư viện được nạp một lần, vào một {@link Arena#global()}: nó sống suốt đời
 * JVM, đúng như hành vi của {@code System.loadLibrary}.
 */
public final class Native {

    private Native() {}

    private static final Linker LINKER = Linker.nativeLinker();
    private static final SymbolLookup LOOKUP = NativeLibrary.load(Arena.global());

    @SuppressWarnings("restricted") // downcallHandle: cả tầng này tồn tại để làm việc đó
    private static MethodHandle handle(String name, FunctionDescriptor fd) {
        return LINKER.downcallHandle(
                LOOKUP.find(name)
                        .orElseThrow(() -> new UnsatisfiedLinkError(
                                "thư viện native thiếu ký hiệu " + name
                                        + "; có thể là bản cũ hơn binding Java này")),
                fd);
    }

    // Trả về struct theo giá trị: Panama thêm một tham số SegmentAllocator ở
    // đầu để nhận chỗ chứa kết quả.
    /** {@code VietpiiStr vietpii_version(void)} */
    public static final MethodHandle VERSION =
            handle("vietpii_version", FunctionDescriptor.of(Layouts.STR));

    /** {@code VietpiiAbiInfo vietpii_abi_info(void)} */
    public static final MethodHandle ABI_INFO =
            handle("vietpii_abi_info", FunctionDescriptor.of(Layouts.ABI_INFO));

    /** {@code VietpiiStr vietpii_last_error(void)} */
    public static final MethodHandle LAST_ERROR =
            handle("vietpii_last_error", FunctionDescriptor.of(Layouts.STR));

    /** {@code VietpiiStr vietpii_status_name(VietpiiStatus)} */
    public static final MethodHandle STATUS_NAME =
            handle("vietpii_status_name", FunctionDescriptor.of(Layouts.STR, JAVA_INT));

    /** {@code VietpiiEngineOptions vietpii_engine_options_default(void)} */
    public static final MethodHandle ENGINE_OPTIONS_DEFAULT =
            handle("vietpii_engine_options_default", FunctionDescriptor.of(Layouts.ENGINE_OPTIONS));

    /** {@code VietpiiOperator vietpii_operator_default(void)} */
    public static final MethodHandle OPERATOR_DEFAULT =
            handle("vietpii_operator_default", FunctionDescriptor.of(Layouts.OPERATOR));

    /** {@code VietpiiStatus vietpii_engine_new_default(VietpiiEngine **)} */
    public static final MethodHandle ENGINE_NEW_DEFAULT =
            handle("vietpii_engine_new_default", FunctionDescriptor.of(JAVA_INT, ADDRESS));

    /** {@code VietpiiStatus vietpii_engine_new(const VietpiiEngineOptions *, VietpiiEngine **)} */
    public static final MethodHandle ENGINE_NEW =
            handle("vietpii_engine_new", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS));

    /** {@code void vietpii_engine_free(VietpiiEngine *)} */
    public static final MethodHandle ENGINE_FREE =
            handle("vietpii_engine_free", FunctionDescriptor.ofVoid(ADDRESS));

    /** {@code size_t vietpii_engine_entity_len(const VietpiiEngine *)} */
    public static final MethodHandle ENGINE_ENTITY_LEN =
            handle("vietpii_engine_entity_len", FunctionDescriptor.of(JAVA_LONG, ADDRESS));

    /** {@code VietpiiStr vietpii_engine_entity_at(const VietpiiEngine *, size_t)} */
    public static final MethodHandle ENGINE_ENTITY_AT = handle(
            "vietpii_engine_entity_at", FunctionDescriptor.of(Layouts.STR, ADDRESS, JAVA_LONG));

    /** {@code VietpiiStatus vietpii_engine_analyze(engine, text, len, out)} */
    public static final MethodHandle ENGINE_ANALYZE = handle(
            "vietpii_engine_analyze",
            FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, JAVA_LONG, ADDRESS));

    /** {@code VietpiiStatus vietpii_engine_redact(engine, text, len, op, out)} */
    public static final MethodHandle ENGINE_REDACT = handle(
            "vietpii_engine_redact",
            FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, JAVA_LONG, ADDRESS, ADDRESS));

    /** {@code size_t vietpii_findings_len(const VietpiiFindings *)} */
    public static final MethodHandle FINDINGS_LEN =
            handle("vietpii_findings_len", FunctionDescriptor.of(JAVA_LONG, ADDRESS));

    /** {@code const VietpiiFinding *vietpii_findings_data(const VietpiiFindings *)} */
    public static final MethodHandle FINDINGS_DATA =
            handle("vietpii_findings_data", FunctionDescriptor.of(ADDRESS, ADDRESS));

    /** {@code VietpiiStr vietpii_findings_note(h, index, note)} */
    public static final MethodHandle FINDINGS_NOTE = handle(
            "vietpii_findings_note",
            FunctionDescriptor.of(Layouts.STR, ADDRESS, JAVA_LONG, JAVA_LONG));

    /** {@code void vietpii_findings_free(VietpiiFindings *)} */
    public static final MethodHandle FINDINGS_FREE =
            handle("vietpii_findings_free", FunctionDescriptor.ofVoid(ADDRESS));

    /** {@code VietpiiStr vietpii_redaction_text(const VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_TEXT =
            handle("vietpii_redaction_text", FunctionDescriptor.of(Layouts.STR, ADDRESS));

    /** {@code size_t vietpii_redaction_mapping_len(const VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_MAPPING_LEN =
            handle("vietpii_redaction_mapping_len", FunctionDescriptor.of(JAVA_LONG, ADDRESS));

    /** {@code const VietpiiMapping *vietpii_redaction_mapping_data(const VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_MAPPING_DATA =
            handle("vietpii_redaction_mapping_data", FunctionDescriptor.of(ADDRESS, ADDRESS));

    /** {@code uint8_t vietpii_redaction_is_fully_reversible(const VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_IS_FULLY_REVERSIBLE = handle(
            "vietpii_redaction_is_fully_reversible", FunctionDescriptor.of(JAVA_BYTE, ADDRESS));

    /** {@code uint8_t vietpii_redaction_is_byte_exact(const VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_IS_BYTE_EXACT =
            handle("vietpii_redaction_is_byte_exact", FunctionDescriptor.of(JAVA_BYTE, ADDRESS));

    /** {@code VietpiiStatus vietpii_redaction_restore_in(h, text, len, out)} */
    public static final MethodHandle REDACTION_RESTORE_IN = handle(
            "vietpii_redaction_restore_in",
            FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS, JAVA_LONG, ADDRESS));

    /** {@code void vietpii_redaction_free(VietpiiRedaction *)} */
    public static final MethodHandle REDACTION_FREE =
            handle("vietpii_redaction_free", FunctionDescriptor.ofVoid(ADDRESS));

    /** {@code void vietpii_owned_str_free(VietpiiOwnedStr *)} */
    public static final MethodHandle OWNED_STR_FREE =
            handle("vietpii_owned_str_free", FunctionDescriptor.ofVoid(ADDRESS));

    /** {@code size_t vietpii_entity_len(void)} */
    public static final MethodHandle ENTITY_LEN =
            handle("vietpii_entity_len", FunctionDescriptor.of(JAVA_LONG));

    /** {@code VietpiiStatus vietpii_entity_at(size_t, VietpiiEntityInfo *)} */
    public static final MethodHandle ENTITY_AT =
            handle("vietpii_entity_at", FunctionDescriptor.of(JAVA_INT, JAVA_LONG, ADDRESS));

    private static final long STR_PTR = Layouts.offset(Layouts.STR, "ptr");
    private static final long STR_LEN = Layouts.offset(Layouts.STR, "len");

    /**
     * Đọc một {@code VietpiiStr} thành {@link String}, hoặc {@code null} nếu
     * con trỏ là NULL ("không có giá trị").
     *
     * <p>Luôn copy: byte bên kia thuộc về một handle của Rust và mất hiệu lực
     * khi handle được giải phóng.
     *
     * @param str segment phủ đúng một {@code VietpiiStr}
     */
    @SuppressWarnings("restricted") // reinterpret: độ dài do chính tầng C báo
    public static String string(MemorySegment str) {
        MemorySegment ptr = str.get(ADDRESS, STR_PTR);
        if (ptr.equals(MemorySegment.NULL)) {
            return null;
        }
        long len = str.get(JAVA_LONG, STR_LEN);
        if (len == 0) {
            return "";
        }
        byte[] bytes = ptr.reinterpret(len).toArray(JAVA_BYTE);
        return new String(bytes, StandardCharsets.UTF_8);
    }

    /** Như {@link #string}, cho một {@code VietpiiStr} lồng bên trong struct khác. */
    public static String string(MemorySegment owner, long fieldOffset) {
        return string(owner.asSlice(fieldOffset, Layouts.STR.byteSize()));
    }

    /**
     * Một chuỗi đã mã hóa UTF-8 trong bộ nhớ native: con trỏ và số byte.
     *
     * <p>C ABI nhận con trỏ + độ dài chứ không phải chuỗi kết thúc NUL, nên cả
     * hai luôn đi cùng nhau. {@code ptr} là {@link MemorySegment#NULL} khi
     * chuỗi rỗng, và tầng C hiểu đúng ý đó.
     */
    public record Utf8(MemorySegment ptr, long len) {}

    /** Copy một {@link String} thành byte UTF-8 trong {@code arena}. */
    public static Utf8 utf8(Arena arena, String s) {
        byte[] bytes = s.getBytes(StandardCharsets.UTF_8);
        if (bytes.length == 0) {
            return new Utf8(MemorySegment.NULL, 0);
        }
        MemorySegment seg = arena.allocate(bytes.length);
        MemorySegment.copy(bytes, 0, seg, JAVA_BYTE, 0, bytes.length);
        return new Utf8(seg, bytes.length);
    }
}
