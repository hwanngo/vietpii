package io.github.hwanngo.vietpii;

import java.util.List;

/**
 * Cấu hình một {@link Engine}. Dựng bằng {@link #builder()}.
 *
 * {@snippet :
 * EngineOptions opts = EngineOptions.builder()
 *         .entities(List.of("PHONE", "EMAIL"))
 *         .allowList(List.of("19001234"))
 *         .threshold(0.5f)
 *         .build();
 * }
 */
public final class EngineOptions {

    private final List<String> entities;
    private final List<String> allowList;
    private final Float threshold;

    private EngineOptions(List<String> entities, List<String> allowList, Float threshold) {
        this.entities = entities;
        this.allowList = allowList;
        this.threshold = threshold;
    }

    /** Cấu hình mặc định: bộ thực thể mặc định, ngưỡng mặc định, không allow-list. */
    public static EngineOptions defaults() {
        return new EngineOptions(List.of(), List.of(), null);
    }

    /** Builder mới. */
    public static Builder builder() {
        return new Builder();
    }

    /** Những loại thực thể được bật; rỗng nghĩa là bộ mặc định. */
    public List<String> entities() {
        return entities;
    }

    /** Những giá trị không bao giờ che. */
    public List<String> allowList() {
        return allowList;
    }

    /** Ngưỡng điểm, hoặc {@code null} nếu dùng mặc định. */
    public Float threshold() {
        return threshold;
    }

    /** Builder cho {@link EngineOptions}. */
    public static final class Builder {
        private List<String> entities = List.of();
        private List<String> allowList = List.of();
        private Float threshold;

        private Builder() {}

        /**
         * Giới hạn những loại thực thể được bật, theo nhãn
         * ({@code "PHONE"}, {@code "EMAIL"}...). Xem {@link Vietpii#entities()}
         * để biết danh sách hợp lệ.
         */
        public Builder entities(List<String> labels) {
            this.entities = List.copyOf(labels);
            return this;
        }

        /** Những giá trị không bao giờ che: hotline, email hỗ trợ. */
        public Builder allowList(List<String> values) {
            this.allowList = List.copyOf(values);
            return this;
        }

        /**
         * Ngưỡng điểm trong [0, 1]. Thấp thì che nhiều hơn, bỏ sót ít hơn.
         *
         * <p>Là {@link Float} chứ không phải {@code float} ở trong, vì 0.0 là
         * một ngưỡng hợp lệ và phải phân biệt được với "chưa đặt".
         */
        public Builder threshold(float t) {
            this.threshold = t;
            return this;
        }

        /** Dựng cấu hình. */
        public EngineOptions build() {
            return new EngineOptions(entities, allowList, threshold);
        }
    }
}
