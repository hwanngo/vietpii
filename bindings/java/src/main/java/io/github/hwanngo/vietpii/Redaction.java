package io.github.hwanngo.vietpii;

import io.github.hwanngo.vietpii.internal.Layouts;
import io.github.hwanngo.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.ArrayList;
import java.util.List;

/**
 * Kết quả của {@link Engine#redact}.
 *
 * <p>{@link #text()} và {@link #mapping()} đã được copy sang bộ nhớ Java, nên
 * đọc được cả sau {@link #close()}. {@link #restore()} và {@link #restoreIn}
 * cần handle native nên phải gọi trước khi close.
 *
 * {@snippet :
 * try (Engine engine = Engine.create();
 *      Redaction r = engine.redact(text)) {
 *     String forModel = r.text();                 // <PERSON_1>, <PHONE_1>...
 *     String reply = callLlm(forModel);
 *     String withRealValues = r.restoreIn(reply); // giá trị thật trở lại
 * }
 * }
 */
public final class Redaction implements AutoCloseable {

    private final Arena arena;
    private final MemorySegment handle;
    private final String text;
    private final List<Mapping> mapping;
    private final boolean fullyReversible;
    private final boolean byteExact;
    private volatile boolean closed;

    private Redaction(
            Arena arena,
            MemorySegment handle,
            String text,
            List<Mapping> mapping,
            boolean fullyReversible,
            boolean byteExact) {
        this.arena = arena;
        this.handle = handle;
        this.text = text;
        this.mapping = mapping;
        this.fullyReversible = fullyReversible;
        this.byteExact = byteExact;
    }

    @SuppressWarnings("restricted") // reinterpret: số phần tử do vietpii_redaction_mapping_len báo
    static Redaction of(Arena arena, MemorySegment handle) throws Throwable {
        String text = Native.string((MemorySegment) Native.REDACTION_TEXT.invokeExact(
                (java.lang.foreign.SegmentAllocator) arena, handle));
        boolean reversible =
                (byte) Native.REDACTION_IS_FULLY_REVERSIBLE.invokeExact(handle) == 1;
        boolean exact = (byte) Native.REDACTION_IS_BYTE_EXACT.invokeExact(handle) == 1;

        long n = (long) Native.REDACTION_MAPPING_LEN.invokeExact(handle);
        List<Mapping> rows = new ArrayList<>((int) n);
        if (n > 0) {
            MemorySegment data =
                    (MemorySegment) Native.REDACTION_MAPPING_DATA.invokeExact(handle);
            long size = Layouts.MAPPING.byteSize();
            MemorySegment array = data.reinterpret(size * n);
            for (long i = 0; i < n; i++) {
                MemorySegment it = array.asSlice(i * size, size);
                rows.add(new Mapping(
                        Native.string(it, OFF_PLACEHOLDER),
                        Native.string(it, OFF_ORIGINAL),
                        Native.string(it, OFF_ENTITY),
                        (int) it.get(ValueLayout.JAVA_LONG, OFF_UTF16_START),
                        (int) it.get(ValueLayout.JAVA_LONG, OFF_UTF16_END),
                        it.get(ValueLayout.JAVA_LONG, OFF_START),
                        it.get(ValueLayout.JAVA_LONG, OFF_END),
                        it.get(ValueLayout.JAVA_BYTE, OFF_RESTORABLE) == 1));
            }
        }
        return new Redaction(arena, handle, text, List.copyOf(rows), reversible, exact);
    }

    // Tính một lần: xem ghi chú trong Engine.java về chi phí dò layout theo tên.
    private static final long OFF_PLACEHOLDER = off("placeholder");
    private static final long OFF_ORIGINAL = off("original");
    private static final long OFF_ENTITY = off("entity");
    private static final long OFF_UTF16_START = off("utf16_start");
    private static final long OFF_UTF16_END = off("utf16_end");
    private static final long OFF_START = off("start");
    private static final long OFF_END = off("end");
    private static final long OFF_RESTORABLE = off("restorable");

    private static long off(String field) {
        return Layouts.offset(Layouts.MAPPING, field);
    }

    /** Văn bản đã che. */
    public String text() {
        return text;
    }

    /** Bảng ánh xạ, theo thứ tự xuất hiện trong văn bản gốc. */
    public List<Mapping> mapping() {
        return mapping;
    }

    /** Mọi giá trị đều khôi phục lại được. */
    public boolean isFullyReversible() {
        return fullyReversible;
    }

    /**
     * Khôi phục sẽ ra đúng văn bản gốc từng byte.
     *
     * <p>Khác {@link #isFullyReversible()} khi một giá trị xuất hiện dưới nhiều
     * cách viết ({@code "0912345678"} và {@code "+84 912 345 678"}): bí danh gộp
     * chúng lại, nên khôi phục đúng về <i>giá trị</i> nhưng không đúng từng byte.
     */
    public boolean isByteExact() {
        return byteExact;
    }

    /** Đưa văn bản đã che về giá trị gốc. */
    public String restore() {
        return restoreNative("");
    }

    /**
     * Đưa giá trị gốc trở lại trong một văn bản khác.
     *
     * <p>Đây là nửa sau của luồng dùng với LLM: che trước khi gửi, rồi gọi hàm
     * này trên câu trả lời của model, nơi các nhãn như {@code <PHONE_1>} còn
     * nguyên. Nhãn không khôi phục được ({@code MASK}, {@code HASH}) giữ nguyên.
     */
    public String restoreIn(String text) {
        if (text.isEmpty()) {
            // Tầng C hiểu độ dài 0 là "khôi phục chính văn bản đã che"; ở Java
            // thì khôi phục trong chuỗi rỗng phải ra chuỗi rỗng.
            return "";
        }
        return restoreNative(text);
    }

    @SuppressWarnings("restricted") // reinterpret: độ dài nằm trong VietpiiOwnedStr.len
    private String restoreNative(String in) {
        if (closed) {
            throw new IllegalStateException("Redaction đã close");
        }
        try (Arena tmp = Arena.ofConfined()) {
            Native.Utf8 arg = Native.utf8(tmp, in);
            MemorySegment out = tmp.allocate(Layouts.OWNED_STR);
            Errors.check((int) Native.REDACTION_RESTORE_IN.invokeExact(
                    handle, arg.ptr(), arg.len(), out));
            try {
                MemorySegment ptr =
                        out.get(ValueLayout.ADDRESS, Layouts.offset(Layouts.OWNED_STR, "ptr"));
                if (ptr.equals(MemorySegment.NULL)) {
                    return "";
                }
                long len =
                        out.get(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.OWNED_STR, "len"));
                byte[] bytes = ptr.reinterpret(len).toArray(ValueLayout.JAVA_BYTE);
                return new String(bytes, java.nio.charset.StandardCharsets.UTF_8);
            } finally {
                // Chuỗi do Rust cấp: phải trả về bằng hàm của Rust, không phải
                // free() của C.
                Native.OWNED_STR_FREE.invokeExact(out);
            }
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw Errors.wrap(t);
        }
    }

    /** Giải phóng handle native. Gọi nhiều lần là vô hại. */
    @Override
    public synchronized void close() {
        if (closed) {
            return;
        }
        closed = true;
        try {
            Native.REDACTION_FREE.invokeExact(handle);
        } catch (Throwable t) {
            throw Errors.wrap(t);
        } finally {
            arena.close();
        }
    }
}
