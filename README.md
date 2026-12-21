# BopoSwitch

在英文模式下不小心打出注音（畫面出現 `su3cl3` 這種亂碼）時，自動把微軟注音切回中文，刪掉亂碼並重打成中文。

不取代輸入法：你繼續用微軟注音，BopoSwitch 只在背景看按鍵。

![su3cl3 自動變成你好](docs/demo.gif)

目前版本：**0.5.1**

## 下載

到 [Releases](https://github.com/toyakyo/BopoSwitch/releases/latest) 下載 zip，解壓縮後直接執行 `BopoSwitch.exe`，不需另外安裝任何元件（Windows 10／11 x64）。目前沒有程式碼簽章，Windows SmartScreen 可能顯示警告。

## 資源占用

- 單一執行檔約 330 KB（含圖示與版本資訊），Rust 編譯，不需要 .NET 或其他執行環境。
- 兩條執行緒：主執行緒（托盤、hook）與修正用的工作執行緒；平常沒有輪詢，只有每 10 秒一次的看門狗計時器。
- 按鍵緩衝最多 64 鍵，只在記憶體中。

## 怎麼判斷

注音每個字都以聲調鍵結尾（空白＝一聲、6、3、4、7）。BopoSwitch 用聲調鍵把按鍵切成音節，檢查每段是不是合法注音音節。符合以下條件才修正：

1. 結尾至少 2 個連續合法音節、至少 5 個按鍵
2. 至少一個字是二、三、四聲或輕聲（英文單字裡幾乎不會在字母中間出現 3/4/6/7）
3. 不在例外字清單（`mp3`、`x86` 這類剛好也是合法注音的縮寫）
4. 輸入法目前確實是英文模式（查得到才動手，查不到就不動）

修正流程：暫存你新打的鍵 → 刪掉亂碼 → 切成中文並確認 → 重打 → 放回暫存的鍵。切換失敗就把原本的字打回去。

## 使用

1. 執行 `BopoSwitch.exe`，右下角托盤會出現圖示。
2. 右鍵選單：暫停／啟用、開啟設定檔、重新載入設定、開機時啟動、結束。
3. 熱鍵：
   - `Ctrl+Alt+Shift+I`：暫停／啟用
   - `Ctrl+Alt+Z`：修正後 5 秒內復原，並把那串字記成例外（只到程式結束或重新載入設定為止）

設定檔在 `%APPDATA%\BopoSwitch\config.ini`，第一次執行會自動建立，每個項目都有中文說明。

預設不處理的程式：終端機、VS Code / Visual Studio / JetBrains、遠端桌面與虛擬機、密碼管理器。另外全螢幕程式與以系統管理員身分執行的程式也會略過。

## 建置

```
cargo test                                           # 偵測核心單元測試（任何平台）
cargo build --release                                # 在 Windows 上
cargo build --release --target x86_64-pc-windows-gnu # 在 Linux 交叉編譯（需 mingw-w64）
python3 tools/make_icon.py res                       # 改圖示後重新產生 res/*.ico（需 Pillow）
```

## 已知限制

- 只支援標準注音（大千）鍵盤配置。
- 只處理「英文模式打出注音」這個方向；反方向在之後的版本。
- 瀏覽器的密碼欄位靠「輸入法在密碼欄被停用、讀不到中文模式」來避開，尚未用 UI Automation 判斷。
- 防毒軟體可能把全域鍵盤監聽當成可疑行為。

遇到問題歡迎到 [Issues](https://github.com/toyakyo/BopoSwitch/issues) 回報。

## 授權

Copyright 2026 Toya Kyo (Go-OnSoft)

以 [Apache License 2.0](LICENSE) 授權。
