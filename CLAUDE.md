# BopoSwitch 開發規則

- 優先：占用系統資源要小（記憶體、CPU、執行檔大小）。不加執行環境、不加非必要相依套件。
- 版本：從 0.1.0 開始，**有任何功能修改都要升版次**，同步更新 `Cargo.toml` 的 version 與 `CHANGELOG.md`。修正錯誤升第三碼，新增或改變功能升第二碼。
- 隱私：按鍵只放在記憶體的緩衝，不寫入磁碟、不寫 log、不連網。
- 平台無關的邏輯放在 `src/zhuyin.rs`、`src/detector.rs`、`src/config.rs`，要有單元測試；Windows 專屬的放在 `src/win/`。
- 規格文件：Claude Doc「中英自動切換小工具 開發規格」。
- 檢查：`cargo test`；Windows 執行檔：`cargo build --release --target x86_64-pc-windows-gnu`（Linux 上需 mingw-w64）。
- 資源：圖示、版本資訊、manifest 由 `build.rs` 編進 exe（`res/`）。圖示用 `tools/make_icon.py` 產生，不要手改 .ico。
