package io.github.hwanngo.vietpii;

import io.github.hwanngo.vietpii.internal.Native;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;

/** Chuyển mã trạng thái của C ABI thành ngoại lệ Java. */
final class Errors {

    private Errors() {}

    private static final int OK = 0;

    /**
     * Ném {@link VietpiiException} nếu {@code status} không phải OK.
     *
     * <p>Thông điệp chi tiết nằm trong thread-local của tầng native, nên phải
     * đọc ngay sau lệnh gọi đã thất bại và trước mọi lệnh gọi khác. Giữa hai
     * downcall liên tiếp không có điểm chặn nào, nên một virtual thread không
     * thể bị tháo khỏi carrier thread ở giữa — điều kiện đó được tôn trọng kể
     * cả khi code gọi chạy trên virtual thread.
     */
    static void check(int status) {
        if (status == OK) {
            return;
        }
        String name = "STATUS_" + status;
        String message = "";
        try (Arena tmp = Arena.ofConfined()) {
            MemorySegment n = (MemorySegment)
                    Native.STATUS_NAME.invokeExact((SegmentAllocator) tmp, status);
            String got = Native.string(n);
            if (got != null && !got.isEmpty()) {
                name = got;
            }
            MemorySegment m =
                    (MemorySegment) Native.LAST_ERROR.invokeExact((SegmentAllocator) tmp);
            String msg = Native.string(m);
            if (msg != null) {
                message = msg;
            }
        } catch (Throwable ignored) {
            // Không che mất lỗi gốc chỉ vì không lấy được thông điệp của nó:
            // mã trạng thái đã đủ để bên gọi phân biệt loại lỗi.
        }
        throw new VietpiiException(status, name, message);
    }

    /** Bọc một Throwable từ MethodHandle thành ngoại lệ Java hợp lý. */
    static RuntimeException wrap(Throwable t) {
        if (t instanceof RuntimeException e) {
            return e;
        }
        if (t instanceof Error e) {
            throw e;
        }
        return new IllegalStateException("lỗi khi gọi tầng native vietpii", t);
    }
}
