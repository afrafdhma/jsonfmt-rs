# jsonfmt-rs

Perapi (pretty-printer), pemadat (minify), dan validator JSON berbasis Rust murni tanpa dependensi eksternal.

## Fitur
- Membaca input dari **file** maupun **stdin**.
- Menampilkan **posisi error yang jelas** (baris dan kolom).
- Mode **pretty-print** (indentasi 2 spasi) dan mode **minify** (`--minify`).

## Cara Instal
Pastikan Rust (Cargo) sudah terpasang.

```bash
cd 21-jsonfmt-rs
cargo build --release
```

## Contoh Pakai
```bash
cargo run -- data.json
echo '{"a": 1, "b": 2}' | cargo run -- --minify
```

Menjalankan unit test:
```bash
cargo test
```
