module github.com/hwanngo/vietpii/bindings/go

// 1.24 vì `runtime.AddCleanup`: engine và kết quả giữ bộ nhớ do Rust cấp, nên
// cần một lưới an toàn khi người dùng quên gọi Close.
go 1.24
