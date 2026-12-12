package io.github.hwanngo.vietpii.internal;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_FLOAT;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

import java.lang.foreign.MemoryLayout;
import java.lang.foreign.StructLayout;

/**
 * Layout của các struct trong C ABI, viết tay cho Panama.
 *
 * <p>Đây là chỗ dễ sai nhất của binding này: một trường thiếu padding thì mọi
 * trường sau nó đọc lệch, và giá trị lệch vẫn trông như dữ liệu thật. Vì vậy
 * {@code AbiLayoutTest} đối chiếu từng kích thước và vị trí ở đây với
 * {@code vietpii_abi_info()} của chính thư viện native đang nạp — nếu lệch thì
 * test đổ, không phải người dùng gặp dữ liệu rác.
 *
 * <p>{@code size_t} được map thành {@link java.lang.foreign.ValueLayout#JAVA_LONG}:
 * đúng trên mọi nền tảng 64-bit mà binding này nhắm tới. Trên nền tảng 32-bit
 * thì sai, và {@code AbiLayoutTest} sẽ phát hiện ngay.
 */
public final class Layouts {

    private Layouts() {}

    /** {@code VietpiiStr { const uint8_t *ptr; size_t len; }} */
    public static final StructLayout STR = MemoryLayout.structLayout(
            ADDRESS.withName("ptr"), JAVA_LONG.withName("len"));

    /** {@code VietpiiOwnedStr { uint8_t *ptr; size_t len; size_t cap; }} */
    public static final StructLayout OWNED_STR = MemoryLayout.structLayout(
            ADDRESS.withName("ptr"), JAVA_LONG.withName("len"), JAVA_LONG.withName("cap"));

    /** {@code VietpiiFinding} */
    public static final StructLayout FINDING = MemoryLayout.structLayout(
            STR.withName("entity"),
            STR.withName("recognizer"),
            STR.withName("text"),
            STR.withName("normalized"),
            JAVA_LONG.withName("start"),
            JAVA_LONG.withName("end"),
            JAVA_LONG.withName("utf16_start"),
            JAVA_LONG.withName("utf16_end"),
            JAVA_LONG.withName("note_count"),
            JAVA_FLOAT.withName("score"),
            // `score` là float cuối struct; C đệm thêm 4 byte cho align 8.
            MemoryLayout.paddingLayout(4));

    /** {@code VietpiiMapping} */
    public static final StructLayout MAPPING = MemoryLayout.structLayout(
            STR.withName("placeholder"),
            STR.withName("original"),
            STR.withName("entity"),
            JAVA_LONG.withName("start"),
            JAVA_LONG.withName("end"),
            JAVA_LONG.withName("utf16_start"),
            JAVA_LONG.withName("utf16_end"),
            JAVA_BYTE.withName("restorable"),
            MemoryLayout.paddingLayout(7));

    /** {@code VietpiiEngineOptions} */
    public static final StructLayout ENGINE_OPTIONS = MemoryLayout.structLayout(
            ADDRESS.withName("entities"),
            JAVA_LONG.withName("entities_len"),
            ADDRESS.withName("allow_list"),
            JAVA_LONG.withName("allow_list_len"),
            JAVA_FLOAT.withName("threshold"),
            MemoryLayout.paddingLayout(4));

    /** {@code VietpiiOperator} */
    public static final StructLayout OPERATOR = MemoryLayout.structLayout(
            JAVA_INT.withName("kind"),
            MemoryLayout.paddingLayout(4),
            JAVA_LONG.withName("keep_last"),
            JAVA_INT.withName("mask_char"),
            MemoryLayout.paddingLayout(4),
            ADDRESS.withName("key"),
            JAVA_LONG.withName("key_len"),
            JAVA_LONG.withName("hash_len"));

    /** {@code VietpiiEntityInfo} */
    public static final StructLayout ENTITY_INFO = MemoryLayout.structLayout(
            STR.withName("label"),
            STR.withName("description"),
            STR.withName("sensitivity"),
            JAVA_BYTE.withName("in_default_set"),
            MemoryLayout.paddingLayout(7));

    /** {@code VietpiiAbiInfo} — 13 trường {@code size_t} liên tiếp. */
    public static final StructLayout ABI_INFO = MemoryLayout.structLayout(
            JAVA_LONG.withName("size_str"),
            JAVA_LONG.withName("size_owned_str"),
            JAVA_LONG.withName("size_finding"),
            JAVA_LONG.withName("size_mapping"),
            JAVA_LONG.withName("size_engine_options"),
            JAVA_LONG.withName("size_operator"),
            JAVA_LONG.withName("size_entity_info"),
            JAVA_LONG.withName("offset_finding_utf16_start"),
            JAVA_LONG.withName("offset_finding_score"),
            JAVA_LONG.withName("offset_mapping_restorable"),
            JAVA_LONG.withName("offset_engine_options_threshold"),
            JAVA_LONG.withName("offset_operator_key"),
            JAVA_LONG.withName("offset_entity_info_in_default_set"));

    /** Vị trí (byte) của một trường trong một struct, theo tên. */
    public static long offset(StructLayout layout, String field) {
        return layout.byteOffset(MemoryLayout.PathElement.groupElement(field));
    }
}
