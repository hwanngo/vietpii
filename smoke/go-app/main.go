package main

import (
	"fmt"

	vietpii "github.com/hwanngo/vietpii/bindings/go"
)

func main() {
	fmt.Println("--- module Go lấy bằng go get ---")
	e, err := vietpii.New()
	if err != nil {
		panic(err)
	}
	defer e.Close()

	text := "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901"
	found, err := e.Analyze(text)
	if err != nil {
		panic(err)
	}
	for _, f := range found {
		// Go và Rust đều đếm byte, nên offset dùng thẳng được.
		fmt.Printf("%-12s %.2f %q\n", f.Entity, f.Score, text[f.Start:f.End])
	}
}
