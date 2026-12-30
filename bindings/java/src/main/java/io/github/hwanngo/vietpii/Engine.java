package io.github.hwanngo.vietpii;

import io.github.hwanngo.vietpii.internal.Layouts;
import io.github.hwanngo.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.ValueLayout;
import java.util.ArrayList;
import java.util.List;

/**
 * Bộ phát hiện và che PII tiếng Việt.
 *
 * {@snippet :
 * try (Engine engine = Engine.create()) {
 *     for (Finding f : engine.analyze("Chị Lê Thị Hoà, gọi 0912345678")) {
 *         System.out.println(f.entity() + " " + f.start() + ".." + f.end());
 *     }
 * }
 * }
 *
 * <h2>Vòng đời</h2>
 *
 * <p>Engine giữ bộ nhớ do Rust cấp, nên là {@link AutoCloseable}: dùng
 * try-with-resources, hoặc gọi {@link #close()}. Dựng engine không rẻ (phải
 * biên dịch regex) nên hãy dựng một lần và dùng lại.
 *
 * <h2>Đồng thời</h2>
 *
 * <p>Một engine dùng được từ nhiều thread cùng lúc: nó chỉ đọc. {@link #close()}
 * thì không — đừng đóng song song với lần dùng cuối.
 */
public final class Engine implements AutoCloseable {

    private final Arena arena;
    private final MemorySegment handle;
    private volatile boolean closed;

    private Engine(Arena arena, MemorySegment handle) {
        this.arena = arena;
        this.handle = handle;
    }

    /** Dựng engine mặc định: chỉ dùng luật, không đọc file nào, không cần model. */
    public static Engine create() {
        return create(EngineOptions.defaults());
    }

    /** Dựng engine theo {@code options}. */
    public static Engine create(EngineOptions options) {
        // Arena riêng cho engine: nó sống tới khi close, nên không dùng được
        // arena tạm của lệnh gọi.
        Arena arena = Arena.ofShared();
        try (Arena tmp = Arena.ofConfined()) {
            MemorySegment out = tmp.allocate(ValueLayout.ADDRESS);
            int status;
            if (options.entities().isEmpty()
                    && options.allowList().isEmpty()
                    && options.threshold() == null) {
                status = (int) Native.ENGINE_NEW_DEFAULT.invokeExact(out);
            } else {
                status = (int) Native.ENGINE_NEW.invokeExact(nativeOptions(tmp, options), out);
            }
            Errors.check(status);
            return new Engine(arena, out.get(ValueLayout.ADDRESS, 0));
        } catch (RuntimeException | Error e) {
            arena.close();
            throw e;
        } catch (Throwable t) {
            arena.close();
            throw new IllegalStateException("lỗi khi gọi tầng native", t);
        }
    }

    private static MemorySegment nativeOptions(Arena arena, EngineOptions options)
            throws Throwable {
        MemorySegment seg =
                (MemorySegment) Native.ENGINE_OPTIONS_DEFAULT.invokeExact((SegmentAllocator) arena);
        if (!options.entities().isEmpty()) {
            seg.set(ValueLayout.ADDRESS, Layouts.offset(Layouts.ENGINE_OPTIONS, "entities"),
                    cStrings(arena, options.entities()));
            seg.set(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.ENGINE_OPTIONS, "entities_len"),
                    options.entities().size());
        }
        if (!options.allowList().isEmpty()) {
            seg.set(ValueLayout.ADDRESS, Layouts.offset(Layouts.ENGINE_OPTIONS, "allow_list"),
                    cStrings(arena, options.allowList()));
            seg.set(ValueLayout.JAVA_LONG, Layouts.offset(Layouts.ENGINE_OPTIONS, "allow_list_len"),
                    options.allowList().size());
        }
        if (options.threshold() != null) {
            // Tầng C hiểu số âm là "dùng mặc định", nên phải chặn ở đây.
            if (options.threshold() < 0) {
                throw new VietpiiException(
                        4, "BAD_THRESHOLD", "threshold must be in [0, 1]: " + options.threshold());
            }
            seg.set(ValueLayout.JAVA_FLOAT, Layouts.offset(Layouts.ENGINE_OPTIONS, "threshold"),
                    options.threshold());
        }
        return seg;
    }

    /** Mảng chuỗi C kết thúc NUL — dạng mà phần cấu hình của ABI nhận. */
    private static MemorySegment cStrings(Arena arena, List<String> values) {
        MemorySegment arr = arena.allocate(ValueLayout.ADDRESS, values.size());
        for (int i = 0; i < values.size(); i++) {
            arr.setAtIndex(ValueLayout.ADDRESS, i, arena.allocateFrom(values.get(i)));
        }
        return arr;
    }

    /** Nhãn các loại thực thể engine này đang bật, đã sắp xếp. */
    public List<String> entities() {
        checkOpen();
        try {
            long n = (long) Native.ENGINE_ENTITY_LEN.invokeExact(handle);
            List<String> out = new ArrayList<>((int) n);
            try (Arena tmp = Arena.ofConfined()) {
                for (long i = 0; i < n; i++) {
                    MemorySegment str = (MemorySegment)
                            Native.ENGINE_ENTITY_AT.invokeExact((SegmentAllocator) tmp, handle, i);
                    String label = Native.string(str);
                    if (label != null) {
                        out.add(label);
                    }
                }
            }
            return List.copyOf(out);
        } catch (Throwable t) {
            throw Errors.wrap(t);
        }
    }

    /**
     * Tìm mọi thực thể PII trong {@code text}.
     *
     * <p>Offset trong kết quả: {@link Finding#start()}/{@link Finding#end()} là
     * đơn vị mã UTF-16, dùng trực tiếp với {@link String#substring}.
     *
     * @throws VietpiiException nếu tầng native báo lỗi
     */
    public List<Finding> analyze(String text) {
        checkOpen();
        try (Arena tmp = Arena.ofConfined()) {
            Native.Utf8 in = Native.utf8(tmp, text);
            MemorySegment out = tmp.allocate(ValueLayout.ADDRESS);
            Errors.check((int) Native.ENGINE_ANALYZE.invokeExact(handle, in.ptr(), in.len(), out));
            MemorySegment findings = out.get(ValueLayout.ADDRESS, 0);
            try {
                return readFindings(findings);
            } finally {
                Native.FINDINGS_FREE.invokeExact(findings);
            }
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw Errors.wrap(t);
        }
    }

    @SuppressWarnings("restricted") // reinterpret: số phần tử do vietpii_findings_len báo
    private static List<Finding> readFindings(MemorySegment findings) throws Throwable {
        long n = (long) Native.FINDINGS_LEN.invokeExact(findings);
        if (n == 0) {
            return List.of();
        }
        MemorySegment data = (MemorySegment) Native.FINDINGS_DATA.invokeExact(findings);
        // Một lệnh gọi lấy cả mảng: đi qua biên FFI cho từng kết quả sẽ tốn hơn
        // cả việc phát hiện.
        MemorySegment array = data.reinterpret(Layouts.FINDING.byteSize() * n);

        List<Finding> out = new ArrayList<>((int) n);
        try (Arena tmp = Arena.ofConfined()) {
            for (long i = 0; i < n; i++) {
                MemorySegment it = array.asSlice(i * Layouts.FINDING.byteSize(),
                        Layouts.FINDING.byteSize());
                long noteCount = it.get(ValueLayout.JAVA_LONG, OFF_NOTE_COUNT);
                List<String> notes = new ArrayList<>((int) noteCount);
                for (long j = 0; j < noteCount; j++) {
                    MemorySegment note = (MemorySegment) Native.FINDINGS_NOTE.invokeExact(
                            (SegmentAllocator) tmp, findings, i, j);
                    String s = Native.string(note);
                    if (s != null) {
                        notes.add(s);
                    }
                }
                out.add(new Finding(
                        Native.string(it, OFF_ENTITY),
                        (int) it.get(ValueLayout.JAVA_LONG, OFF_UTF16_START),
                        (int) it.get(ValueLayout.JAVA_LONG, OFF_UTF16_END),
                        it.get(ValueLayout.JAVA_LONG, OFF_START),
                        it.get(ValueLayout.JAVA_LONG, OFF_END),
                        it.get(ValueLayout.JAVA_FLOAT, OFF_SCORE),
                        Native.string(it, OFF_TEXT),
                        Native.string(it, OFF_NORMALIZED),
                        Native.string(it, OFF_RECOGNIZER),
                        List.copyOf(notes)));
            }
        }
        return List.copyOf(out);
    }

    private static long off(String field) {
        return Layouts.offset(Layouts.FINDING, field);
    }

    // Offset tính MỘT lần, không phải mỗi kết quả. `Layouts.offset` gọi
    // `byteOffset(PathElement.groupElement(name))`, tức dò layout theo tên và
    // cấp phát một PathElement cho mỗi lần gọi. Vòng đọc dưới đây gọi nó 10 lần
    // cho mỗi kết quả; trên 27 460 kết quả là 274 600 lượt dò, và phép đo cho
    // thấy đó là phần lớn chi phí của binding này.
    private static final long OFF_NOTE_COUNT = off("note_count");
    private static final long OFF_ENTITY = off("entity");
    private static final long OFF_UTF16_START = off("utf16_start");
    private static final long OFF_UTF16_END = off("utf16_end");
    private static final long OFF_START = off("start");
    private static final long OFF_END = off("end");
    private static final long OFF_SCORE = off("score");
    private static final long OFF_TEXT = off("text");
    private static final long OFF_NORMALIZED = off("normalized");
    private static final long OFF_RECOGNIZER = off("recognizer");

    /**
     * Che mọi PII trong {@code text} theo {@code operator}.
     *
     * <p>Kết quả là {@link AutoCloseable}: nó giữ handle native để
     * {@link Redaction#restore} và {@link Redaction#restoreIn} dùng.
     *
     * @throws VietpiiException nếu tầng native báo lỗi
     */
    public Redaction redact(String text, Operator operator) {
        checkOpen();
        Arena arena = Arena.ofShared();
        try (Arena tmp = Arena.ofConfined()) {
            Native.Utf8 in = Native.utf8(tmp, text);
            MemorySegment op = operator.toNative(tmp);
            MemorySegment out = tmp.allocate(ValueLayout.ADDRESS);
            Errors.check((int)
                    Native.ENGINE_REDACT.invokeExact(handle, in.ptr(), in.len(), op, out));
            return Redaction.of(arena, out.get(ValueLayout.ADDRESS, 0));
        } catch (RuntimeException | Error e) {
            arena.close();
            throw e;
        } catch (Throwable t) {
            arena.close();
            throw Errors.wrap(t);
        }
    }

    /** Che với {@link Operator#pseudonymize} không khóa — mặc định hợp lý nhất. */
    public Redaction redact(String text) {
        return redact(text, Operator.pseudonymize(null));
    }

    private void checkOpen() {
        if (closed) {
            throw new IllegalStateException("Engine đã close");
        }
    }

    /**
     * Giải phóng engine. Gọi nhiều lần là vô hại.
     *
     * <p>Kết quả của {@link #analyze} đã được copy sang bộ nhớ Java, và
     * {@link Redaction} không phụ thuộc vào engine: cả hai vẫn dùng được sau
     * khi engine đã close.
     */
    @Override
    public synchronized void close() {
        if (closed) {
            return;
        }
        closed = true;
        try {
            Native.ENGINE_FREE.invokeExact(handle);
        } catch (Throwable t) {
            throw Errors.wrap(t);
        } finally {
            arena.close();
        }
    }
}
