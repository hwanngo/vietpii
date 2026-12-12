// Ví dụ chạy được: phát hiện và che PII trong một đoạn tiếng Việt có dấu, rồi
// in ra offset để thấy chúng cắt đúng chỗ.
//
//	cd bindings/go && ./build.sh && go run ./examples/basic
package main

import (
	"fmt"
	"log"
	"strings"

	vietpii "github.com/hwanngo/vietpii/bindings/go"
)

const text = "Chị Lê Thị Hoà, CCCD 001199012345, gọi 0912345678 " +
	"hoặc mail hoa@vidu.vn. Địa chỉ: 25 Nguyễn Huệ, Quận 1, TP.HCM."

func main() {
	engine, err := vietpii.New()
	if err != nil {
		log.Fatal(err)
	}
	defer engine.Close()

	fmt.Printf("vietpii %s, %d loại thực thể đang bật\n\n",
		vietpii.Version(), len(engine.Entities()))

	found, err := engine.Analyze(text)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println("phát hiện được:")
	for _, f := range found {
		// Offset là byte, hệt như Rust — cắt trực tiếp được trên chuỗi Go.
		// Khẳng định lại ngay ở đây, vì đó là điều đáng tin nhất của binding này.
		if text[f.Start:f.End] != f.Text {
			log.Fatalf("offset sai: text[%d:%d] != %q", f.Start, f.End, f.Text)
		}
		extra := ""
		if f.Normalized != "" {
			extra = " → " + f.Normalized
		}
		fmt.Printf("  %-13s byte %3d–%-3d  %.2f  %q%s\n",
			f.Entity, f.Start, f.End, f.Score, f.Text, extra)
	}

	redaction, err := engine.Redact(text, vietpii.Pseudonymize(nil))
	if err != nil {
		log.Fatal(err)
	}
	defer redaction.Close()

	fmt.Printf("\nđã che:\n  %s\n", redaction.Text)
	fmt.Printf("khôi phục được hết: %v, đúng từng byte: %v\n",
		redaction.FullyReversible, redaction.ByteExact)

	// Nửa sau của luồng dùng với LLM: model trả lời bằng nhãn, ta đưa giá trị
	// thật trở lại ở phía mình.
	reply := "Đã liên hệ <PERSON_1> qua <PHONE_1>, chưa gửi mail <EMAIL_1>."
	restored, err := redaction.RestoreIn(reply)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Printf("\ncâu trả lời của model:\n  %s\nsau khi khôi phục:\n  %s\n", reply, restored)

	back, err := redaction.Restore()
	if err != nil {
		log.Fatal(err)
	}
	fmt.Printf("\nkhôi phục đúng văn bản gốc: %v\n", back == text)
	fmt.Println(strings.Repeat("─", 60))
}
