package io.github.hwanngo.vietpii.internal;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.lang.foreign.Arena;
import java.lang.foreign.SymbolLookup;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Locale;

/**
 * Tìm và nạp thư viện native {@code vietpii_ffi}.
 *
 * <p>Thứ tự thử, dừng ở cái đầu tiên thành công:
 *
 * <ol>
 *   <li>Thuộc tính hệ thống {@code -Dvietpii.library.path=/duong/dan/lib...} —
 *       đường dẫn tới chính file thư viện. Dùng khi bạn tự dựng.
 *   <li>Tài nguyên trong classpath: {@code /vietpii/native/<os>-<arch>/<tên>}.
 *       Đây là cách artifact phát hành hoạt động: thư viện cho các nền tảng phổ
 *       biến được nhúng sẵn trong jar, giải nén ra file tạm rồi nạp.
 *   <li>{@code java.library.path} — để bạn đặt thư viện vào đường dẫn hệ thống.
 * </ol>
 *
 * <p>Nếu cả ba đều không ra, ngoại lệ nêu đúng ba cách trên, vì "không nạp được
 * thư viện native" mà không nói cách sửa là loại lỗi tốn nhất thời gian.
 */
public final class NativeLibrary {

    /** Thuộc tính hệ thống chỉ thẳng tới file thư viện. */
    public static final String PATH_PROPERTY = "vietpii.library.path";

    private static final String BASE_NAME = "vietpii_ffi";

    private NativeLibrary() {}

    /** Nạp thư viện và trả về bảng tra ký hiệu, gắn vòng đời với {@code arena}. */
    @SuppressWarnings("restricted") // libraryLookup: nạp thư viện là mục đích của lớp này
    public static SymbolLookup load(Arena arena) {
        String explicit = System.getProperty(PATH_PROPERTY);
        if (explicit != null && !explicit.isBlank()) {
            Path p = Path.of(explicit);
            if (!Files.isRegularFile(p)) {
                throw new UnsatisfiedLinkError(
                        "-D" + PATH_PROPERTY + "=" + explicit + " không trỏ tới một file");
            }
            return SymbolLookup.libraryLookup(p, arena);
        }

        String resource = "/vietpii/native/" + platform() + "/" + fileName();
        try (InputStream in = NativeLibrary.class.getResourceAsStream(resource)) {
            if (in != null) {
                Path lib = extract(in);
                SymbolLookup lookup = SymbolLookup.libraryLookup(lib, arena);
                discard(lib);
                return lookup;
            }
        } catch (IOException e) {
            throw new UncheckedIOException("không giải nén được " + resource, e);
        }

        try {
            System.loadLibrary(BASE_NAME);
            return SymbolLookup.loaderLookup();
        } catch (UnsatisfiedLinkError e) {
            UnsatisfiedLinkError err = new UnsatisfiedLinkError(
                    """
                    không tìm thấy thư viện native vietpii cho %s.

                    Chọn một trong ba cách:
                      1. tự dựng rồi chỉ đường:  bindings/java/build.sh
                         rồi chạy với -D%s=<đường dẫn tới %s>
                      2. dùng artifact có nhúng thư viện cho nền tảng này
                      3. đặt %s vào java.library.path
                    """
                            .formatted(platform(), PATH_PROPERTY, fileName(), fileName()));
            err.initCause(e);
            throw err;
        }
    }

    /** Tên nền tảng dùng trong đường dẫn tài nguyên, ví dụ {@code darwin-arm64}. */
    public static String platform() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
        String osName = os.contains("mac") || os.contains("darwin")
                ? "darwin"
                : os.contains("win") ? "windows" : os.contains("linux") ? "linux" : os;
        String archName = switch (arch) {
            case "aarch64", "arm64" -> "arm64";
            case "x86_64", "amd64" -> "x64";
            default -> arch;
        };
        return osName + "-" + archName;
    }

    /** Tên file thư viện theo quy ước của hệ điều hành. */
    public static String fileName() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        if (os.contains("mac") || os.contains("darwin")) {
            return "lib" + BASE_NAME + ".dylib";
        }
        if (os.contains("win")) {
            return BASE_NAME + ".dll";
        }
        return "lib" + BASE_NAME + ".so";
    }

    /**
     * Giải nén thư viện ra file tạm.
     *
     * <p>{@link #discard} xóa nó ngay sau khi nạp.
     */
    private static Path extract(InputStream in) throws IOException {
        Path dir = Files.createTempDirectory("vietpii-native-");
        Path out = dir.resolve(fileName());
        Files.copy(in, out, StandardCopyOption.REPLACE_EXISTING);
        return out;
    }

    /**
     * Xóa bản giải nén đã nạp xong; nếu không, mỗi lần chạy để lại vài MB.
     *
     * <p>Trên Windows không xóa được file đang được nạp, nên ở đó nó nằm lại trong thư mục
     * tạm của hệ điều hành.
     */
    private static void discard(Path lib) {
        try {
            Files.deleteIfExists(lib);
            Files.deleteIfExists(lib.getParent());
        } catch (IOException ignored) {
            // Thư viện đã nạp được; không dọn được file tạm thì không đáng làm hỏng gì.
        }
    }
}
