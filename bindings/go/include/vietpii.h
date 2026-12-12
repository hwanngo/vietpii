/* vietpii — C ABI.
 *
 * SINH TỰ ĐỘNG bởi cbindgen từ crates/vietpii-ffi. Đừng sửa tay.
 * Sinh lại:
 *   cbindgen --config crates/vietpii-ffi/cbindgen.toml \
 *            --crate vietpii-ffi --output crates/vietpii-ffi/include/vietpii.h
 *
 * Giấy phép: MIT HOẶC Apache-2.0.
 */

#ifndef VIETPII_H
#define VIETPII_H



#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

/**
 * Cách thay thế giá trị khi che.
 */
enum VietpiiOperatorKind
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : int32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
    /**
     * Thay bằng nhãn loại, ví dụ `<PHONE>`.
     */
    VIETPII_OPERATOR_KIND_LABEL = 0,
    /**
     * Bỏ hẳn đoạn văn bản.
     */
    VIETPII_OPERATOR_KIND_REMOVE = 1,
    /**
     * Che bằng ký tự, giữ lại `keep_last` ký tự cuối.
     */
    VIETPII_OPERATOR_KIND_MASK = 2,
    /**
     * Thay bằng HMAC rút gọn — cần `key`.
     */
    VIETPII_OPERATOR_KIND_HASH = 3,
    /**
     * Thay bằng bí danh nhất quán, ví dụ `<PHONE_1>`.
     */
    VIETPII_OPERATOR_KIND_PSEUDONYMIZE = 4,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum VietpiiOperatorKind VietpiiOperatorKind;
#else
typedef int32_t VietpiiOperatorKind;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * Mã lỗi trả về từ mọi hàm có thể thất bại.
 *
 * `0` là thành công; mọi giá trị khác là lỗi. Gọi
 * `vietpii_last_error()` để lấy thông điệp chi tiết.
 */
enum VietpiiStatus
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : int32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
    /**
     * Thành công.
     */
    VIETPII_STATUS_OK = 0,
    /**
     * Một con trỏ bắt buộc là NULL.
     */
    VIETPII_STATUS_NULL_POINTER = 1,
    /**
     * Chuỗi vào không phải UTF-8 hợp lệ.
     */
    VIETPII_STATUS_INVALID_UTF8 = 2,
    /**
     * Tên thực thể không có trong thư viện.
     */
    VIETPII_STATUS_UNKNOWN_ENTITY = 3,
    /**
     * Ngưỡng điểm ngoài khoảng [0.0, 1.0].
     */
    VIETPII_STATUS_BAD_THRESHOLD = 4,
    /**
     * Danh sách thực thể rỗng.
     */
    VIETPII_STATUS_NO_ENTITIES = 5,
    /**
     * Cấu hình operator không hợp lệ.
     */
    VIETPII_STATUS_INVALID_OPERATOR = 6,
    /**
     * Chỉ số ngoài phạm vi.
     */
    VIETPII_STATUS_OUT_OF_RANGE = 7,
    /**
     * Rust panic — đã bắt lại ở biên, không lan sang bên gọi.
     */
    VIETPII_STATUS_PANIC = 8,
    /**
     * Lỗi khác từ lõi.
     */
    VIETPII_STATUS_INTERNAL = 9,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum VietpiiStatus VietpiiStatus;
#else
typedef int32_t VietpiiStatus;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * Engine phát hiện PII. Con trỏ mờ: bên gọi không bao giờ đọc vào bên trong.
 *
 * Dựng bằng `vietpii_engine_new_default()` hoặc `vietpii_engine_new()`, hủy
 * bằng `vietpii_engine_free()`. Một handle dùng được **song song từ nhiều
 * luồng** (chỉ gọi hàm `analyze`/`redact`, không có hàm nào sửa engine).
 */
typedef struct VietpiiEngine VietpiiEngine;

/**
 * Handle giữ kết quả của một lần `analyze`. Giải phóng bằng
 * `vietpii_findings_free()`.
 */
typedef struct VietpiiFindings VietpiiFindings;

/**
 * Handle giữ kết quả một lần `redact`. Giải phóng bằng
 * `vietpii_redaction_free()`.
 */
typedef struct VietpiiRedaction VietpiiRedaction;

/**
 * Chuỗi UTF-8 **do vietpii sở hữu**, chỉ cho đọc.
 *
 * Hiệu lực gắn với handle đã sinh ra nó (xem từng hàm). Không bao giờ
 * `free()` con trỏ này. `ptr == NULL` nghĩa là "không có giá trị" (ví dụ
 * `normalized` của một kết quả không chuẩn hóa được), khác với chuỗi rỗng.
 */
typedef struct {
    /**
     * Byte đầu tiên, hoặc NULL nếu không có giá trị.
     */
    const uint8_t *ptr;
    /**
     * Số byte UTF-8. Không tính ký tự kết thúc — không có ký tự kết thúc.
     */
    size_t len;
} VietpiiStr;

/**
 * Kích thước (byte) và vị trí trường của các struct trong ABI.
 *
 * Bản thân struct này chỉ gồm các `size_t` liên tiếp, nên bên gọi đọc được nó
 * mà không cần biết layout nào trước.
 */
typedef struct {
    /**
     * `sizeof(VietpiiStr)`.
     */
    size_t size_str;
    /**
     * `sizeof(VietpiiOwnedStr)`.
     */
    size_t size_owned_str;
    /**
     * `sizeof(VietpiiFinding)`.
     */
    size_t size_finding;
    /**
     * `sizeof(VietpiiMapping)`.
     */
    size_t size_mapping;
    /**
     * `sizeof(VietpiiEngineOptions)`.
     */
    size_t size_engine_options;
    /**
     * `sizeof(VietpiiOperator)`.
     */
    size_t size_operator;
    /**
     * `sizeof(VietpiiEntityInfo)`.
     */
    size_t size_entity_info;
    /**
     * `offsetof(VietpiiFinding, utf16_start)`.
     */
    size_t offset_finding_utf16_start;
    /**
     * `offsetof(VietpiiFinding, score)` — trường cuối, sau phần padding.
     */
    size_t offset_finding_score;
    /**
     * `offsetof(VietpiiMapping, restorable)`.
     */
    size_t offset_mapping_restorable;
    /**
     * `offsetof(VietpiiEngineOptions, threshold)`.
     */
    size_t offset_engine_options_threshold;
    /**
     * `offsetof(VietpiiOperator, key)`.
     */
    size_t offset_operator_key;
    /**
     * `offsetof(VietpiiEntityInfo, in_default_set)`.
     */
    size_t offset_entity_info_in_default_set;
} VietpiiAbiInfo;

/**
 * Tùy chọn khi dựng engine. Mọi trường đều có thể bỏ trống.
 */
typedef struct {
    /**
     * Mảng nhãn thực thể (chuỗi C kết thúc NUL), ví dụ `{"PHONE", "EMAIL"}`.
     * NULL hoặc `entities_len == 0` nghĩa là dùng bộ mặc định.
     */
    const char *const *entities;
    /**
     * Số phần tử của `entities`.
     */
    size_t entities_len;
    /**
     * Mảng giá trị không bao giờ che (hotline, email hỗ trợ).
     */
    const char *const *allow_list;
    /**
     * Số phần tử của `allow_list`.
     */
    size_t allow_list_len;
    /**
     * Ngưỡng điểm trong [0.0, 1.0]. Giá trị **âm** nghĩa là dùng mặc định.
     */
    float threshold;
} VietpiiEngineOptions;

/**
 * Cấu hình operator. Trường nào không thuộc `kind` thì bị bỏ qua.
 */
typedef struct {
    /**
     * Loại operator.
     */
    VietpiiOperatorKind kind;
    /**
     * `Mask`: giữ lại bao nhiêu ký tự cuối.
     */
    size_t keep_last;
    /**
     * `Mask`: ký tự che, dạng Unicode scalar value. `0` nghĩa là `*`.
     */
    uint32_t mask_char;
    /**
     * `Hash`, `Pseudonymize`: khóa. NULL = không có khóa (`Hash` sẽ lỗi).
     */
    const uint8_t *key;
    /**
     * Số byte của `key`.
     */
    size_t key_len;
    /**
     * `Hash`: độ dài chuỗi hex trong nhãn. `0` nghĩa là 8.
     */
    size_t hash_len;
} VietpiiOperator;

/**
 * Mô tả một loại thực thể. Mọi chuỗi là tĩnh, hiệu lực suốt đời tiến trình.
 */
typedef struct {
    /**
     * Nhãn ổn định, ví dụ `NATIONAL_ID`.
     */
    VietpiiStr label;
    /**
     * Mô tả tiếng Việt.
     */
    VietpiiStr description;
    /**
     * `sensitive`, `basic` hoặc `not_personal`.
     */
    VietpiiStr sensitivity;
    /**
     * 1 nếu nằm trong bộ bật sẵn.
     */
    uint8_t in_default_set;
} VietpiiEntityInfo;

/**
 * Một thực thể PII đã phát hiện.
 *
 * Mọi `VietpiiStr` trong struct này trỏ vào bộ nhớ của handle
 * `VietpiiFindings` đã sinh ra nó, và **mất hiệu lực khi handle được giải
 * phóng**. Hãy copy sang chuỗi của ngôn ngữ bạn trước khi gọi
 * `vietpii_findings_free()`.
 */
typedef struct {
    /**
     * Nhãn ổn định, ví dụ `NATIONAL_ID`.
     */
    VietpiiStr entity;
    /**
     * Recognizer nào tìm ra.
     */
    VietpiiStr recognizer;
    /**
     * Đoạn văn bản gốc đã khớp.
     */
    VietpiiStr text;
    /**
     * Dạng chuẩn hóa, hoặc `ptr == NULL` nếu không có.
     */
    VietpiiStr normalized;
    /**
     * Byte UTF-8 bắt đầu, trên văn bản gốc.
     */
    size_t start;
    /**
     * Byte UTF-8 kết thúc (exclusive).
     */
    size_t end;
    /**
     * Đơn vị mã UTF-16 bắt đầu — dùng cái này với `String` của Java.
     */
    size_t utf16_start;
    /**
     * Đơn vị mã UTF-16 kết thúc (exclusive).
     */
    size_t utf16_end;
    /**
     * Số dòng giải thích; đọc bằng `vietpii_findings_note()`.
     */
    size_t note_count;
    /**
     * Độ tin cậy trong [0.0, 1.0].
     */
    float score;
} VietpiiFinding;

/**
 * Một giá trị đã bị thay thế, cùng vị trí của nó trong văn bản **gốc**.
 *
 * Mọi `VietpiiStr` trỏ vào bộ nhớ của handle `VietpiiRedaction` và mất
 * hiệu lực khi handle được giải phóng.
 */
typedef struct {
    /**
     * Chuỗi đã chèn vào văn bản đã che, ví dụ `<PHONE_1>`.
     */
    VietpiiStr placeholder;
    /**
     * Giá trị gốc.
     */
    VietpiiStr original;
    /**
     * Nhãn thực thể.
     */
    VietpiiStr entity;
    /**
     * Byte UTF-8 bắt đầu, trên văn bản **gốc**.
     */
    size_t start;
    /**
     * Byte UTF-8 kết thúc (exclusive), trên văn bản gốc.
     */
    size_t end;
    /**
     * Đơn vị mã UTF-16 bắt đầu, trên văn bản gốc.
     */
    size_t utf16_start;
    /**
     * Đơn vị mã UTF-16 kết thúc (exclusive), trên văn bản gốc.
     */
    size_t utf16_end;
    /**
     * 1 nếu khôi phục lại được từ nhãn này.
     */
    uint8_t restorable;
} VietpiiMapping;

/**
 * Chuỗi UTF-8 **do bên gọi sở hữu**, phải trả lại bằng
 * `vietpii_owned_str_free()`.
 *
 * Dùng cho những chuỗi sinh ra tại chỗ và không gắn với handle nào. Giữ cả
 * `cap` để Rust giải phóng đúng khối đã cấp; đừng sửa ba trường này, và đừng
 * gọi `free()` của C lên `ptr` — bộ cấp phát của Rust có thể không phải malloc.
 */
typedef struct {
    /**
     * Byte đầu tiên, hoặc NULL nếu rỗng/thất bại.
     */
    uint8_t *ptr;
    /**
     * Số byte UTF-8.
     */
    size_t len;
    /**
     * Dung lượng khối đã cấp. Chỉ `vietpii_owned_str_free` dùng tới.
     */
    size_t cap;
} VietpiiOwnedStr;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/**
 * Phiên bản thư viện, ví dụ `0.1.0`. Chuỗi tĩnh.
 */
VietpiiStr vietpii_version(void);

/**
 * Kích thước và vị trí trường của các struct trong ABI, theo đúng bản dựng
 * này.
 */
VietpiiAbiInfo vietpii_abi_info(void);

/**
 * Tùy chọn mặc định: bộ thực thể mặc định, ngưỡng mặc định, không allow-list.
 */
VietpiiEngineOptions vietpii_engine_options_default(void);

/**
 * Operator mặc định: bí danh nhất quán, không khóa.
 */
VietpiiOperator vietpii_operator_default(void);

/**
 * Dựng engine mặc định: chỉ-luật, bộ thực thể mặc định, không đọc file nào.
 *
 * # Safety
 *
 * `out` phải trỏ tới một con trỏ ghi được.
 */
VietpiiStatus vietpii_engine_new_default(VietpiiEngine **out);

/**
 * Dựng engine theo `options`.
 *
 * Khi trả về lỗi, `*out` không bị ghi. Dùng
 * `vietpii_last_error()` để biết chi tiết.
 *
 * # Safety
 *
 * `options` phải trỏ tới một `VietpiiEngineOptions` hợp lệ, với các mảng con
 * trỏ bên trong đọc được đúng độ dài đã khai; `out` ghi được.
 */
VietpiiStatus vietpii_engine_new(const VietpiiEngineOptions *options, VietpiiEngine **out);

/**
 * Số thực thể engine này đang bật.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
size_t vietpii_engine_entity_len(const VietpiiEngine *h);

/**
 * Nhãn thực thể thứ `index` (đã sắp theo thứ tự chữ cái).
 *
 * Chuỗi là tĩnh: hiệu lực suốt đời tiến trình, kể cả sau khi engine bị hủy.
 * `ptr == NULL` nếu chỉ số ngoài phạm vi.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
VietpiiStr vietpii_engine_entity_at(const VietpiiEngine *h, size_t index);

/**
 * Phát hiện PII trong `text[0..text_len]`.
 *
 * Kết quả ghi vào `*out` dưới dạng handle; đọc bằng
 * `vietpii_findings_data()` và giải phóng bằng
 * `vietpii_findings_free()`.
 *
 * # Safety
 *
 * `h` là handle còn hiệu lực; `text[0..text_len]` đọc được và là UTF-8;
 * `out` ghi được.
 */
VietpiiStatus vietpii_engine_analyze(const VietpiiEngine *h,
                                     const uint8_t *text,
                                     size_t text_len,
                                     VietpiiFindings **out);

/**
 * Che PII trong `text[0..text_len]` theo `op`.
 *
 * `op == NULL` nghĩa là `vietpii_operator_default()`.
 *
 * # Safety
 *
 * `h` là handle còn hiệu lực; `text[0..text_len]` đọc được và là UTF-8; `op`
 * là NULL hoặc trỏ tới một `VietpiiOperator` hợp lệ; `out` ghi được.
 */
VietpiiStatus vietpii_engine_redact(const VietpiiEngine *h,
                                    const uint8_t *text,
                                    size_t text_len,
                                    const VietpiiOperator *op,
                                    VietpiiRedaction **out);

/**
 * Hủy engine. Gọi đúng một lần; `NULL` thì không làm gì.
 *
 * Handle của `analyze`/`redact` **không** phụ thuộc vào engine: hủy engine
 * trước khi đọc chúng vẫn an toàn.
 *
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa hủy.
 */
void vietpii_engine_free(VietpiiEngine *h);

/**
 * Số loại thực thể thư viện biết.
 */
size_t vietpii_entity_len(void);

/**
 * Mô tả loại thực thể thứ `index`.
 *
 * # Safety
 *
 * `out` phải trỏ tới một `VietpiiEntityInfo` ghi được.
 */
VietpiiStatus vietpii_entity_at(size_t index, VietpiiEntityInfo *out);

/**
 * Thông điệp lỗi gần nhất trên luồng đang gọi.
 *
 * Chuỗi có hiệu lực cho tới lần gọi hàm `vietpii_*` tiếp theo **trên cùng
 * luồng**; hãy copy nếu cần giữ lại. Trả về chuỗi rỗng khi chưa có lỗi.
 */
VietpiiStr vietpii_last_error(void);

/**
 * Tên hằng của một mã lỗi, để ghi log. Luôn trả về chuỗi tĩnh khác rỗng.
 */
VietpiiStr vietpii_status_name(VietpiiStatus status);

/**
 * Số kết quả. `NULL` trả về 0.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
size_t vietpii_findings_len(const VietpiiFindings *h);

/**
 * Con trỏ tới mảng kết quả, dài `vietpii_findings_len()` phần tử.
 *
 * Mảng và mọi chuỗi bên trong có hiệu lực cho tới khi gọi
 * `vietpii_findings_free()`. Trả về NULL nếu `h` là NULL hoặc không có kết quả.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
const VietpiiFinding *vietpii_findings_data(const VietpiiFindings *h);

/**
 * Dòng giải thích thứ `note` của kết quả thứ `index`.
 *
 * Trả về `ptr == NULL` nếu chỉ số ngoài phạm vi.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
VietpiiStr vietpii_findings_note(const VietpiiFindings *h, size_t index, size_t note);

/**
 * Giải phóng handle. Gọi đúng một lần; `NULL` thì không làm gì.
 *
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
void vietpii_findings_free(VietpiiFindings *h);

/**
 * Văn bản đã che. Hiệu lực tới khi gọi `vietpii_redaction_free()`.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
VietpiiStr vietpii_redaction_text(const VietpiiRedaction *h);

/**
 * Số mục trong bảng ánh xạ.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
size_t vietpii_redaction_mapping_len(const VietpiiRedaction *h);

/**
 * Con trỏ tới mảng ánh xạ, dài `vietpii_redaction_mapping_len()` phần tử.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
const VietpiiMapping *vietpii_redaction_mapping_data(const VietpiiRedaction *h);

/**
 * 1 nếu mọi giá trị đều khôi phục lại được.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
uint8_t vietpii_redaction_is_fully_reversible(const VietpiiRedaction *h);

/**
 * 1 nếu khôi phục sẽ ra đúng văn bản gốc từng byte.
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
uint8_t vietpii_redaction_is_byte_exact(const VietpiiRedaction *h);

/**
 * Khôi phục nhãn trong `text` về giá trị gốc, dùng bảng ánh xạ của `h`.
 *
 * Truyền `text_len == 0` để khôi phục chính văn bản đã che. Kết quả ghi vào
 * `out` và phải trả lại bằng
 * `vietpii_owned_str_free()`.
 *
 * # Safety
 *
 * `h` là handle còn hiệu lực; `text[0..text_len]` đọc được; `out` trỏ tới một
 * `VietpiiOwnedStr` ghi được.
 */
VietpiiStatus vietpii_redaction_restore_in(const VietpiiRedaction *h,
                                           const uint8_t *text,
                                           size_t text_len,
                                           VietpiiOwnedStr *out);

/**
 * Giải phóng handle. Gọi đúng một lần; `NULL` thì không làm gì.
 *
 * # Safety
 *
 * `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
 */
void vietpii_redaction_free(VietpiiRedaction *h);

/**
 * Trả lại một `VietpiiOwnedStr`. Gọi đúng một lần; `NULL` thì không làm gì.
 *
 * # Safety
 *
 * `s` phải là NULL hoặc trỏ tới một `VietpiiOwnedStr` do vietpii trả về và
 * chưa được giải phóng, với ba trường còn nguyên như lúc nhận.
 */
void vietpii_owned_str_free(VietpiiOwnedStr *s);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* VIETPII_H */
