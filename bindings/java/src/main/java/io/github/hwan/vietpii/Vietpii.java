package io.github.hwan.vietpii;

import io.github.hwan.vietpii.internal.Layouts;
import io.github.hwan.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.ValueLayout;
import java.util.ArrayList;
import java.util.List;

/**
 * Điểm vào tĩnh: phiên bản thư viện và danh mục loại thực thể.
 *
 * <p>Để phát hiện và che, dùng {@link Engine}.
 */
public final class Vietpii {

    private Vietpii() {}

    /** Phiên bản thư viện native, ví dụ {@code "0.1.0"}. */
    public static String version() {
        try (Arena tmp = Arena.ofConfined()) {
            MemorySegment s = (MemorySegment) Native.VERSION.invokeExact((SegmentAllocator) tmp);
            String v = Native.string(s);
            return v == null ? "" : v;
        } catch (Throwable t) {
            throw Errors.wrap(t);
        }
    }

    /**
     * Danh mục mọi loại thực thể thư viện biết.
     *
     * <p>Dùng để kiểm tra nhãn trước khi đưa vào
     * {@link EngineOptions.Builder#entities}, và để sinh tài liệu mà không phải
     * chép tay danh sách.
     */
    public static List<EntityInfo> entities() {
        try (Arena tmp = Arena.ofConfined()) {
            long n = (long) Native.ENTITY_LEN.invokeExact();
            MemorySegment info = tmp.allocate(Layouts.ENTITY_INFO);
            List<EntityInfo> out = new ArrayList<>((int) n);
            for (long i = 0; i < n; i++) {
                Errors.check((int) Native.ENTITY_AT.invokeExact(i, info));
                out.add(new EntityInfo(
                        Native.string(info, off("label")),
                        Native.string(info, off("description")),
                        Native.string(info, off("sensitivity")),
                        info.get(ValueLayout.JAVA_BYTE, off("in_default_set")) == 1));
            }
            return List.copyOf(out);
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw Errors.wrap(t);
        }
    }

    private static long off(String field) {
        return Layouts.offset(Layouts.ENTITY_INFO, field);
    }
}
