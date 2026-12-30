package io.github.hwanngo.vietpii;

import io.github.hwanngo.vietpii.internal.Layouts;
import io.github.hwanngo.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;

/**
 * Cách thay thế giá trị khi che.
 *
 * <p>Dùng các hàm dựng: {@link #label()}, {@link #remove()}, {@link #mask},
 * {@link #hash}, {@link #pseudonymize}.
 *
 * @param kind loại operator, khớp {@code VietpiiOperatorKind} của C ABI
 * @param keepLast {@code MASK}: giữ lại bao nhiêu ký tự cuối
 * @param maskChar {@code MASK}: ký tự che; 0 nghĩa là {@code '*'}
 * @param key {@code HASH}, {@code PSEUDONYMIZE}: khóa, hoặc {@code null}
 * @param hashLength {@code HASH}: độ dài chuỗi hex; 0 nghĩa là 8
 */
public record Operator(Kind kind, int keepLast, int maskChar, byte[] key, int hashLength) {

    /**
     * @throws IllegalArgumentException nếu {@code keepLast} âm: tầng C đọc nó thành một số
     *     khổng lồ, tức là giữ lại tất cả
     */
    public Operator {
        if (keepLast < 0) {
            throw new IllegalArgumentException("keepLast must not be negative: " + keepLast);
        }
    }

    /** Loại operator. Giá trị số khớp {@code VietpiiOperatorKind} của C ABI. */
    public enum Kind {
        /** Thay bằng nhãn loại, ví dụ {@code <PHONE>}. Khôi phục được. */
        LABEL(0),
        /** Bỏ hẳn đoạn văn bản. Không khôi phục được. */
        REMOVE(1),
        /** Che bằng ký tự, giữ lại {@code keepLast} ký tự cuối. Không khôi phục được. */
        MASK(2),
        /** Thay bằng HMAC rút gọn. Cần khóa. Không khôi phục được. */
        HASH(3),
        /** Thay bằng bí danh nhất quán, ví dụ {@code <PHONE_1>}. Khôi phục được. */
        PSEUDONYMIZE(4);

        private final int value;

        Kind(int value) {
            this.value = value;
        }

        /** Giá trị số trong C ABI. */
        public int value() {
            return value;
        }
    }

    /** Thay mỗi giá trị bằng nhãn loại, ví dụ {@code <PHONE>}. */
    public static Operator label() {
        return new Operator(Kind.LABEL, 0, 0, null, 0);
    }

    /** Bỏ hẳn đoạn văn bản. */
    public static Operator remove() {
        return new Operator(Kind.REMOVE, 0, 0, null, 0);
    }

    /**
     * Che bằng {@code maskChar} và giữ lại {@code keepLast} ký tự cuối.
     *
     * @param keepLast số ký tự cuối giữ nguyên
     * @param maskChar ký tự che, dạng code point; truyền 0 để dùng {@code '*'}
     */
    public static Operator mask(int keepLast, int maskChar) {
        return new Operator(Kind.MASK, keepLast, maskChar, null, 0);
    }

    /**
     * Thay bằng HMAC rút gọn của giá trị.
     *
     * @param key khóa HMAC; bắt buộc
     * @param hexLength độ dài chuỗi hex trong nhãn; 0 nghĩa là 8
     */
    public static Operator hash(byte[] key, int hexLength) {
        return new Operator(Kind.HASH, 0, 0, key == null ? null : key.clone(), hexLength);
    }

    /**
     * Thay bằng bí danh nhất quán, ví dụ {@code <PHONE_1>}: cùng một giá trị
     * luôn nhận cùng một nhãn, nên một LLM vẫn phân biệt được hai người khác
     * nhau, và {@link Redaction#restoreIn} đưa giá trị thật trở lại.
     *
     * @param key khóa, hoặc {@code null} để chỉ đánh số theo thứ tự gặp
     */
    public static Operator pseudonymize(byte[] key) {
        return new Operator(Kind.PSEUDONYMIZE, 0, 0, key == null ? null : key.clone(), 0);
    }

    /** Khóa, đã copy — record component là mảng nên trả bản copy để không bị sửa ngoài. */
    @Override
    public byte[] key() {
        return key == null ? null : key.clone();
    }

    /** Ghi struct {@code VietpiiOperator} vào bộ nhớ native của {@code arena}. */
    MemorySegment toNative(Arena arena) throws Throwable {
        MemorySegment seg = (MemorySegment) Native.OPERATOR_DEFAULT.invokeExact((java.lang.foreign.SegmentAllocator) arena);
        seg.set(ValueLayout.JAVA_INT, Layouts.offset(Layouts.OPERATOR, "kind"), kind.value());
        seg.set(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.OPERATOR, "keep_last"), keepLast);
        seg.set(ValueLayout.JAVA_INT, Layouts.offset(Layouts.OPERATOR, "mask_char"), maskChar);
        seg.set(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.OPERATOR, "hash_len"), hashLength);
        if (key != null && key.length > 0) {
            MemorySegment k = arena.allocate(key.length);
            MemorySegment.copy(key, 0, k, ValueLayout.JAVA_BYTE, 0, key.length);
            seg.set(ValueLayout.ADDRESS, Layouts.offset(Layouts.OPERATOR, "key"), k);
            seg.set(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.OPERATOR, "key_len"), key.length);
        }
        return seg;
    }
}
